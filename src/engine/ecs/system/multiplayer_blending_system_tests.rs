//! Blends and probes through whole frames (`Universe::update`), so
//! registration, the transform write path and frame order are the real ones.
use crate::engine::Universe;
use crate::engine::ecs::component::{
    MotionBlendComponent, MotionCorrection, MotionProbeComponent, TransformComponent,
};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::{TransformSpace, TransformTrs};
use crate::utils::math::quat_from_axis_angle;

const DT: f32 = 1.0 / 60.0;
/// 20 Hz sends at 60 fps.
const SEND_FRAMES: usize = 3;

const SCENE: &str = r#"
XR.off()
T { name = "anchor" }
T {
    name = "remote"
    MotionBlend.over(0.075).snap(2.0).settle(0.15) { name = "blend" }
}
T {
    name = "carrier"
    T {
        name = "hand"
        MotionBlend.over(0.075).space("local") { name = "hand_blend" }
    }
}
T {
    name = "probed"
    MotionProbe.space("world") { name = "probe" }
}
"#;

fn load(source: &str) -> Universe {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(source, "examples/_motion-blend-test.mms")
        .unwrap();
    frame(&mut scene);
    scene
}

fn frame(scene: &mut Universe) {
    scene.update(DT, &Default::default());
}

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("no component named {name}"))
}

fn x(scene: &Universe, name: &str) -> f32 {
    TransformSystem::world_position(&scene.world, named(scene, name)).unwrap()[0]
}

fn blend<'a>(scene: &'a mut Universe, name: &str) -> &'a mut MotionBlendComponent {
    let id = named(scene, name);
    scene
        .world
        .get_component_by_id_as_mut::<MotionBlendComponent>(id)
        .unwrap()
}

fn at(translation: [f32; 3]) -> MotionCorrection {
    MotionCorrection {
        translation,
        rotation_quat_xyzw: [0.0, 0.0, 0.0, 1.0],
        linear: None,
        acceleration: None,
        angular: None,
    }
}

/// A host object along x: correction p, v, a every SEND_FRAMES frames.
fn moving(x: f32, v: f32, a: f32) -> MotionCorrection {
    MotionCorrection {
        linear: Some([v, 0.0, 0.0]),
        acceleration: Some([a, 0.0, 0.0]),
        angular: Some([0.0; 3]),
        ..at([x, 0.0, 0.0])
    }
}

/// Move a transform the ordinary way (as a script or another system would).
fn set_world(scene: &mut Universe, name: &str, translation: [f32; 3], rotation: [f32; 4]) {
    let id = named(scene, name);
    scene.command_queue.push_intent_now(
        id,
        IntentValue::SetTransformTrs {
            component_id: id,
            space: TransformSpace::World,
            value: TransformTrs::new(translation, rotation, [1.0; 3]),
        },
    );
}

/// Runs `frames` frames of a host path sampled at SEND_FRAMES; returns
/// (truth after each frame, shown after each frame).
fn follow_path(
    scene: &mut Universe,
    frames: usize,
    path: impl Fn(f32) -> (f32, f32, f32),
) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(frames);
    for k in 0..frames {
        let t = k as f32 * DT;
        if k % SEND_FRAMES == 0 {
            let (x, v, a) = path(t);
            blend(scene, "blend").pending = Some(moving(x, v, a));
        }
        frame(scene);
        out.push((path(t + DT).0, x(scene, "remote")));
    }
    out
}

#[test]
fn world_blending_keeps_authored_scale_during_sustained_yaw() {
    let mut scene = load(SCENE);
    let remote = named(&scene, "remote");
    let pose = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<TransformComponent>(remote)
            .unwrap()
            .trs()
    };
    for frame_index in 0..4800 {
        if frame_index == 2400 {
            assert_eq!(pose(&scene).scale, [1.0; 3]);
            scene.command_queue.push_intent_now(
                remote,
                IntentValue::SetTransformTrs {
                    component_id: remote,
                    space: TransformSpace::Local,
                    value: TransformTrs {
                        scale: [1.25; 3],
                        ..pose(&scene)
                    },
                },
            );
        }
        if frame_index % SEND_FRAMES == 0 {
            let yaw = frame_index as f32 * 0.018;
            blend(&mut scene, "blend").pending = Some(MotionCorrection {
                rotation_quat_xyzw: crate::utils::math::quat_from_axis_angle([0.0, 1.0, 0.0], yaw),
                angular: Some([0.0, 0.018 / DT, 0.0]),
                ..at([4.5, 0.0, 0.7])
            });
        }
        frame(&mut scene);
    }
    assert_eq!(pose(&scene).scale, [1.25; 3]);
}

#[test]
fn world_snap_preserves_scale_under_a_nonuniform_parent() {
    let mut scene = load(
        r#"
        XR.off()
        T.scale(2.0, 1.0, 3.0) {
            T {
                name = "remote"
                MotionBlend.over(0.075) { name = "blend" }
            }
        }
        "#,
    );
    let remote = named(&scene, "remote");
    let before = TransformSystem::world_scale(&scene.world, remote).unwrap();
    let rotation =
        crate::utils::math::quat_from_axis_angle([0.0, 1.0, 0.0], std::f32::consts::FRAC_PI_2);
    blend(&mut scene, "blend").pending_snap = Some(([4.5, 0.0, 0.7], rotation));
    frame(&mut scene);
    let after = TransformSystem::world_trs(&scene.world, remote).unwrap();
    assert!(after.rotation_quat_xyzw[1].abs() > 0.7, "{after:?}");
    assert!(
        after
            .scale
            .into_iter()
            .zip(before)
            .all(|(actual, expected)| (actual - expected).abs() < 1e-5),
        "{after:?}"
    );
}

#[test]
fn desktop_client_replay_at_80_and_100_ms_one_way_delay() {
    const FRAME: f32 = 0.01;
    const SEND: usize = 5;
    for delay in [0, 8, 10] {
        let mut scene = load(SCENE);
        let mut raw = 0.0;
        let mut previous = (0.0, 0.0);
        let mut raw_peak = 0.0_f32;
        let mut blended_peak = 0.0_f32;
        let mut raw_error = 0.0;
        let mut blended_error = 0.0;
        for tick in 0_usize..400 {
            if let Some(sent) = tick.checked_sub(delay).filter(|sent| sent % SEND == 0) {
                raw = sent.min(250) as f32 * FRAME * 2.0;
                let velocity = if sent < 250 { 2.0 } else { 0.0 };
                blend(&mut scene, "blend").pending = Some(moving(raw, velocity, 0.0));
            }
            scene.update(FRAME, &Default::default());
            let shown = x(&scene, "remote");
            if (80..220).contains(&tick) {
                let actual = tick as f32 * FRAME * 2.0;
                raw_peak = raw_peak.max((raw - previous.0).abs());
                blended_peak = blended_peak.max((shown - previous.1).abs());
                raw_error += (raw - actual).abs() / 140.0;
                blended_error += (shown - actual).abs() / 140.0;
            }
            previous = (raw, shown);
        }
        eprintln!(
            "{} ms delay, raw/blended peak frame step {:.3}/{:.3} m, mean pose error {:.3}/{:.3} m",
            delay * 10, raw_peak, blended_peak, raw_error, blended_error
        );
        assert!(blended_peak < raw_peak / 2.0);
        assert!((x(&scene, "remote") - 5.0).abs() < 0.005);
    }
}

#[test]
fn registration_follows_add_and_remove() {
    let mut scene = load(SCENE);
    let blend = named(&scene, "blend");
    let hand_blend = named(&scene, "hand_blend");
    let probe = named(&scene, "probe");
    let system = &scene.systems.multiplayer_blending;
    assert_eq!(system.blends().len(), 2);
    assert!(system.blends().contains(&blend) && system.blends().contains(&hand_blend));
    assert_eq!(system.probes(), &[probe]);

    let remote = named(&scene, "remote");
    scene
        .systems
        .remove_subtree_immediate(&mut scene.world, &mut scene.visuals, remote);
    scene
        .systems
        .remove_subtree_immediate(&mut scene.world, &mut scene.visuals, probe);
    let system = &scene.systems.multiplayer_blending;
    assert_eq!(system.blends(), &[hand_blend]);
    assert!(system.probes().is_empty());
    frame(&mut scene);
}

#[test]
fn reparenting_re_resolves_the_target() {
    let mut scene = load(SCENE);
    blend(&mut scene, "blend").pending = Some(at([1.0, 0.0, 0.0]));
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert!((x(&scene, "remote") - 1.0).abs() < 1.0e-3);
    let remote = named(&scene, "remote");
    assert_eq!(blend(&mut scene, "blend").target, Some(remote));

    let (id, anchor) = (named(&scene, "blend"), named(&scene, "anchor"));
    scene.world.set_parent(id, Some(anchor)).unwrap();
    blend(&mut scene, "blend").pending = Some(at([-1.0, 0.0, 0.0]));
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert_eq!(blend(&mut scene, "blend").target, Some(anchor));
    assert!((x(&scene, "anchor") + 1.0).abs() < 1.0e-3, "the new target moves");
    assert!((x(&scene, "remote") - 1.0).abs() < 1.0e-3, "the old target stays");
    assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 0);
}

#[test]
fn another_writer_is_reported_once_and_overwritten() {
    let mut scene = load(SCENE);
    blend(&mut scene, "blend").pending = Some(at([1.0, 0.0, 0.0]));
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 0);
    for _ in 0..3 {
        set_world(&mut scene, "remote", [4.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        frame(&mut scene);
    }
    assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 1);
    assert!(blend(&mut scene, "blend").foreign_writer_reported);
    assert!(
        (x(&scene, "remote") - 1.0).abs() < 1.0e-3,
        "the blend keeps its own pose rather than taking the stray write"
    );
}

#[test]
fn constant_velocity_is_tracked_without_steps() {
    let mut scene = load(SCENE);
    let v = 2.0;
    let samples = follow_path(&mut scene, 120, |t| (v * t, v, 0.0));
    let step = v * DT;
    for (k, pair) in samples.windows(2).enumerate().skip(10) {
        let moved = pair[1].1 - pair[0].1;
        assert!(
            (moved - step).abs() < 0.2 * step,
            "frame {k}: moved {moved}, expected about {step}"
        );
        assert!((pair[1].1 - pair[1].0).abs() < 0.02, "frame {k}: off the path");
    }
}

#[test]
fn acceleration_is_led_not_trailed() {
    let mut scene = load(SCENE);
    let a = 4.0;
    let samples = follow_path(&mut scene, 90, |t| (0.5 * a * t * t, a * t, a));
    for (k, (truth, shown)) in samples.iter().enumerate().skip(10) {
        assert!(
            (shown - truth).abs() < 0.02,
            "frame {k}: shown {shown}, host {truth}"
        );
    }
}

#[test]
fn a_stop_eases_in_without_overshoot() {
    let mut scene = load(SCENE);
    // From 3 m/s, braking at 6 m/s² to a stop at x = 0.75 after 0.5 s.
    let path = |t: f32| {
        if t < 0.5 {
            (3.0 * t - 3.0 * t * t, 3.0 - 6.0 * t, -6.0)
        } else {
            (0.75, 0.0, 0.0)
        }
    };
    let samples = follow_path(&mut scene, 90, path);
    for (k, (_, shown)) in samples.iter().enumerate() {
        assert!(*shown <= 0.75 + 0.005, "frame {k}: overshot to {shown}");
    }
    let last = samples.last().unwrap().1;
    assert!((last - 0.75).abs() < 0.005, "came to rest at {last}");
}

#[test]
fn a_jump_past_snap_snaps() {
    let mut scene = load(SCENE);
    blend(&mut scene, "blend").pending = Some(at([5.0, 0.0, 0.0]));
    frame(&mut scene);
    assert!((x(&scene, "remote") - 5.0).abs() < 1.0e-3);
    assert!((blend(&mut scene, "blend").error - 5.0).abs() < 1.0e-3);
}

#[test]
fn snap_to_jumps_without_blending() {
    let mut scene = load(SCENE);
    blend(&mut scene, "blend").pending_snap = Some(([0.5, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]));
    frame(&mut scene);
    assert!((x(&scene, "remote") - 0.5).abs() < 1.0e-4);
    frame(&mut scene);
    assert!((x(&scene, "remote") - 0.5).abs() < 1.0e-4, "and stays there");
}

#[test]
fn corrections_stopping_settles() {
    let mut scene = load(SCENE);
    let v = 2.0;
    follow_path(&mut scene, 30, |t| (v * t, v, 0.0));
    // The last correction went out on frame 27.
    let last_sent = v * (27.0 * DT);
    for _ in 0..60 {
        frame(&mut scene);
    }
    let rest = x(&scene, "remote");
    frame(&mut scene);
    assert!((x(&scene, "remote") - rest).abs() < 1.0e-5, "still moving");
    // At most the follow time (settle) and the ease (T) at full speed.
    assert!(
        rest - last_sent < v * (0.15 + 0.075) + 0.01,
        "drifted to {rest} from {last_sent}"
    );
}

#[test]
fn a_blend_at_rest_writes_nothing_until_something_moves() {
    let mut scene = load(
        r#"
XR.off()
T {
    name = "table"
    T { name = "remote" MotionBlend.over(0.075) { name = "blend" } }
}
"#,
    );
    blend(&mut scene, "blend").pending = Some(moving(0.5, 0.0, 0.0));
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert!((x(&scene, "remote") - 0.5).abs() < 1.0e-4);
    let settled = scene.systems.multiplayer_blending.writes();
    assert!(settled > 0);
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert_eq!(scene.systems.multiplayer_blending.writes(), settled);
    // Its parent moves: it is put back where the network has it.
    set_world(&mut scene, "table", [3.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
    for _ in 0..3 {
        frame(&mut scene);
    }
    assert!((x(&scene, "remote") - 0.5).abs() < 1.0e-3);
    let settled = scene.systems.multiplayer_blending.writes();
    // The next pose wakes it.
    blend(&mut scene, "blend").pending = Some(moving(0.8, 0.0, 0.0));
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert!((x(&scene, "remote") - 0.8).abs() < 1.0e-4);
    assert!(scene.systems.multiplayer_blending.writes() > settled);
}

#[test]
fn local_space_follows_a_moving_parent() {
    let mut scene = load(SCENE);
    blend(&mut scene, "hand_blend").pending = Some(at([0.0, 1.0, 0.0]));
    for k in 0..60 {
        let t = k as f32 * DT;
        set_world(&mut scene, "carrier", [t, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        frame(&mut scene);
    }
    let hand = named(&scene, "hand");
    let local = scene
        .world
        .get_component_by_id_as::<TransformComponent>(hand)
        .unwrap()
        .translation();
    assert!((local[1] - 1.0).abs() < 1.0e-3 && local[0].abs() < 1.0e-3, "local {local:?}");
    assert!((x(&scene, "hand") - x(&scene, "carrier")).abs() < 1.0e-3);
    assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 0);
}

#[test]
fn a_probe_reports_velocity_acceleration_and_spin() {
    let mut scene = load(SCENE);
    let (v0, a, spin) = (1.0, 2.0, 1.0);
    let mut t = 0.0;
    for _ in 0..60 {
        t += DT;
        let half = 0.5 * spin * t;
        set_world(
            &mut scene,
            "probed",
            [v0 * t + 0.5 * a * t * t, 0.0, 0.0],
            [0.0, half.sin(), 0.0, half.cos()],
        );
        frame(&mut scene);
    }
    let probe = named(&scene, "probe");
    let probe = scene
        .world
        .get_component_by_id_as::<MotionProbeComponent>(probe)
        .unwrap();
    let expected = v0 + a * t;
    assert!(
        (probe.linear[0] - expected).abs() < 0.2,
        "linear {:?}, expected about {expected}",
        probe.linear
    );
    assert!(
        (probe.acceleration[0] - a).abs() < 0.3,
        "acceleration {:?}",
        probe.acceleration
    );
    assert!((probe.angular[1] - spin).abs() < 0.05, "angular {:?}", probe.angular);
}

#[test]
fn a_probe_reads_a_teleport_as_no_motion() {
    let mut scene = load(SCENE);
    for x in [0.0, 0.0, 30.0] {
        set_world(&mut scene, "probed", [x, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0]);
        frame(&mut scene);
    }
    for _ in 0..3 {
        frame(&mut scene);
        let probe = named(&scene, "probe");
        let probe = scene
            .world
            .get_component_by_id_as::<MotionProbeComponent>(probe)
            .unwrap();
        assert_eq!((probe.linear, probe.acceleration), ([0.0; 3], [0.0; 3]));
    }
}

/// A peer's truck: its own contact spheres overlap something here, but only
/// its owner's machine resolves that.
#[test]
fn contacts_leave_a_blended_body_alone() {
    let mut scene = load(
        r#"
XR.off()
let body = T { name = "remote" }
let blend = MotionBlend.over(0.075) { name = "blend" }
body.attach(blend)
let sphere = Zone.sphere(0.5) { Collidable.slide().movement_target(body) {} }
body.attach(sphere)
body
T.position(0.4, 0.0, 0.0) { Zone.cube([0.5, 2.0, 2.0]) { Collidable.static() {} } }
"#,
    );
    // The first correction lands before the body has moved far.
    blend(&mut scene, "blend").pending_snap = Some(([0.0; 3], [0.0, 0.0, 0.0, 1.0]));
    for _ in 0..30 {
        frame(&mut scene);
        assert!(x(&scene, "remote").abs() < 1.0e-3, "pushed to {}", x(&scene, "remote"));
    }
    assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 0);

    // Handed back to this machine, it collides again.
    blend(&mut scene, "blend").set_enabled(false);
    for _ in 0..30 {
        frame(&mut scene);
    }
    assert!(x(&scene, "remote") < -0.1, "still at {}", x(&scene, "remote"));
}

#[test]
fn script_api_corrects_and_reads_back() {
    let mut scene = load(
        r#"
XR.off()
let blend = MotionBlend.over(0.1) { name = "blend" }
T { name = "remote" blend }
let probe = MotionProbe {}
T { name = "probed" probe }
T { name = "flag" }
let state = { frames = 0 }
on_global("FrameTick", fn(event) {
    state.frames = state.frames + 1
    if state.frames == 2 {
        blend.correct({ translation = [1.0, 0.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] linear = [0.0, 0.0, 0.0] })
    }
    if state.frames == 30 {
        query("[name='flag']").update_transform([blend.error(), probe.linear()[0], 0.0], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
    }
})
"#,
    );
    for _ in 0..40 {
        frame(&mut scene);
    }
    assert!((x(&scene, "remote") - 1.0).abs() < 1.0e-3);
    let flag = TransformSystem::world_position(&scene.world, named(&scene, "flag")).unwrap();
    assert!((flag[0] - 1.0).abs() < 1.0e-3, "error() read {}", flag[0]);
    assert!(flag[1].abs() < 1.0e-4, "a still probe reads {}", flag[1]);
}

/// A rider's pose sent at 20 Hz from a vehicle at 15 m/s, turning: relative to
/// the vehicle they stay in place on it every frame, whether local code or a
/// blend moves the vehicle here.
#[test]
fn a_rider_sent_relative_to_their_vehicle_stays_in_place_on_it() {
    for blended_vehicle in [false, true] {
        let source = r#"
XR.off()
let van_blend = MotionBlend.over(0.075).snap(4.0).enabled(BLENDED) {}
let probe = MotionProbe.space("carrier") { name = "rider_probe" }
let rider = T.position(0.5, 1.0, 2.0) { name = "rider" probe }
let van = T {
    name = "van"
    Mountable.carry().shared("van.1") {}
    rider
}
let blend = MotionBlend.over(0.075).snap(2.0).settle(0.15) { name = "peer_blend" }
// Before its vehicle in the scene, so it's blended first.
let peer = T { name = "peer" blend }
peer
van.attach(van_blend)
van
let state = { t = 0.0 frames = 0 }
on_global("FrameTick", fn(event) {
    state.t = state.t + event.dt_sec
    state.frames = state.frames + 1
    let yaw = state.t * 0.5
    let pose = { translation = [state.t * 15.0, 0.0, 0.0]
        rotation_quat_xyzw = [0.0, Math.sin(yaw / 2.0), 0.0, Math.cos(yaw / 2.0)] scale = [1.0, 1.0, 1.0]
        linear = [15.0, 0.0, 0.0] acceleration = [0.0, 0.0, 0.0] angular = [0.0, 0.5, 0.0] }
    if BLENDED { van_blend.correct(pose) }
    let sent = probe.pose()
    if state.frames % 3 == 0 && sent != null {
        blend.correct({ translation = sent.translation rotation_quat_xyzw = sent.rotation_quat_xyzw
            linear = probe.linear() acceleration = probe.acceleration() angular = probe.angular()
            carrier = probe.carrier() })
    }
})
"#;
        let mut scene =
            load(&source.replace("BLENDED", if blended_vehicle { "true" } else { "false" }));
        // Script callbacks run after the blends, at the end of a frame. A
        // vehicle driven here moves before them, as physics moves trucks and
        // path trains.
        let mut t = 0.0;
        let mut drive = |scene: &mut Universe| {
            t += DT;
            if !blended_vehicle {
                let yaw = quat_from_axis_angle([0.0, 1.0, 0.0], t * 0.5);
                set_world(scene, "van", [t * 15.0, 0.0, 0.0], yaw);
            }
            frame(scene);
        };
        for _ in 0..30 {
            drive(&mut scene);
        }
        let place = |scene: &Universe, name: &str| {
            TransformSystem::world_position(&scene.world, named(scene, name)).unwrap()
        };
        for k in 0..60 {
            drive(&mut scene);
            let (rider, peer) = (place(&scene, "rider"), place(&scene, "peer"));
            for axis in 0..3 {
                assert!(
                    (rider[axis] - peer[axis]).abs() < 5.0e-3,
                    "frame {k}, blended vehicle {blended_vehicle}: rider {rider:?}, shown {peer:?}"
                );
            }
        }
        assert!(x(&scene, "van") > 10.0, "the vehicle moved");
        assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 0);
    }
}

/// Stepping off changes what the pose is relative to, not where it's shown;
/// a vehicle this machine doesn't have is waited for.
#[test]
fn changing_vehicles_keeps_the_shown_pose() {
    let mut scene = load(
        r#"
XR.off()
T.position(10.0, 0.0, 0.0) { name = "van" Mountable.carry().shared("van.1") {} }
T { name = "remote" MotionBlend.over(0.075).snap(2.0) { name = "blend" } }
"#,
    );
    let send = |scene: &mut Universe, carrier: Option<&str>, x: f32| {
        let blend = blend(scene, "blend");
        blend.pending_carrier = carrier.map(str::to_string);
        blend.pending = Some(moving(x, 0.0, 0.0));
    };
    send(&mut scene, Some("van.1"), 1.0);
    for _ in 0..10 {
        frame(&mut scene);
    }
    assert!((x(&scene, "remote") - 11.0).abs() < 1.0e-3, "on the van");
    // The same place in the world, and then nowhere this scene knows.
    for (carrier, sent) in [(None, 11.0), (Some("van.2"), 500.0)] {
        send(&mut scene, carrier, sent);
        for _ in 0..10 {
            frame(&mut scene);
            let shown = x(&scene, "remote");
            assert!((shown - 11.0).abs() < 1.0e-3, "{carrier:?}: shown at {shown}");
        }
    }
    assert_eq!(scene.systems.multiplayer_blending.foreign_writer_reports(), 0);
}
