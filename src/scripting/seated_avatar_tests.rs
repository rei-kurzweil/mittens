//! A peer's avatar sitting in a vehicle's seat, by the names it's sent.
use super::rocket_motion_tests::Uploader;
use crate::engine::Universe;
use crate::engine::ecs::component::{AvatarControlComponent, TransformComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::ik::BodyMode;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use crate::utils::math::{quat_rotate_vec3, vec3_add, vec3_dot, vec3_len, vec3_scale, vec3_sub};

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn step(scene: &mut Universe, frames: usize) {
    for _ in 0..frames {
        scene.update(1.0 / 60.0, &Default::default());
    }
}

fn place(scene: &Universe, name: &str) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, named(scene, name)).unwrap()
}

fn send(scene: &mut Universe, event: &str) {
    let events = named(scene, "pose_events");
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: event.into(),
            payload: None,
        },
    );
    step(scene, 6);
}

#[test]
fn a_peer_sits_in_their_seat_with_their_hips_on_it() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
            XR.off()
            let peer = make_rooftop_player({
                prefix = "remote" local_player = false avatar = "mitten"
                use_xr = false use_desktop = true peer_hands = true
            })
            peer.root
            T.position(4.0, 0.0, 1.0).rotation(0.0, 0.6, 0.0) {
                name = "van"
                Mountable.carry().shared("van.1") {}
                T { T.position(0.4, 1.1, 0.2) { name = "van_hips" } }
            }
            T.position(0.0, -0.5, 0.0) { Zone.cube([20.0, 0.5, 20.0]) { Collidable.static() {} } }
            let events = T { name = "pose_events" }
            events
            on(events, "DataEvent", fn(event) {
                if event == "Sit" { peer.avatar().sit_on("van.1", "van_hips", 0.0, 0.0) }
                if event == "Stand" { peer.avatar().sit_on("", "", 0.0, 0.0) }
                if event == "Unknown" { peer.avatar().sit_on("van.2", "van_hips", 0.0, 0.0) }
            })
            "#,
            "examples/_seated_avatar_test.mms",
        )
        .unwrap();
    let mut uploader = Uploader::default();
    for _ in 0..8 {
        step(&mut scene, 1);
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
    }
    let avatar = named(&scene, "remote_avatar");
    let mode = |scene: &Universe| scene.systems.body_solver.mode(avatar);
    assert_eq!(mode(&scene), BodyMode::Vertical);
    send(&mut scene, "Unknown");
    assert_eq!(mode(&scene), BodyMode::Vertical, "a vehicle this scene lacks");

    // Their root arrives placed so their head is where a sitting one is.
    let seat = TransformSystem::world_trs(&scene.world, named(&scene, "van_hips")).unwrap();
    let (offset, head, model) = {
        let avatar = scene
            .world
            .get_component_by_id_as::<AvatarControlComponent>(avatar)
            .unwrap();
        (
            avatar.seated_head_offset.unwrap(),
            avatar.displaced_head.unwrap(),
            avatar.model_root_id.unwrap(),
        )
    };
    let scale = TransformSystem::world_trs(&scene.world, model).unwrap().scale[0];
    let sitting_head = vec3_add(
        seat.translation,
        quat_rotate_vec3(seat.rotation_quat_xyzw, vec3_scale(offset, scale)),
    );
    let root = named(&scene, "remote_root");
    let head = TransformSystem::world_position(&scene.world, head).unwrap();
    let transform = &mut scene
        .world
        .get_component_by_id_as_mut::<TransformComponent>(root)
        .unwrap()
        .transform;
    transform.translation = vec3_add(transform.translation, vec3_sub(sitting_head, head));
    transform.recompute_model();
    scene
        .systems
        .transform_changed(&mut scene.world, &mut scene.visuals, root);

    send(&mut scene, "Sit");
    assert_eq!(mode(&scene), BodyMode::Seated);
    let thighs = ["J_Bip_L_UpperLeg", "J_Bip_R_UpperLeg"].map(|name| place(&scene, name));
    let hips = vec3_scale(vec3_add(thighs[0], thighs[1]), 0.5);
    let off = vec3_len(vec3_sub(hips, seat.translation));
    assert!(off < 0.05, "hips {off} m off the seat: {hips:?}, {:?}", seat.translation);

    let forward = quat_rotate_vec3(seat.rotation_quat_xyzw, [0.0, 0.0, -1.0]);
    for side in ["L", "R"] {
        let [thigh, knee, foot] =
            ["UpperLeg", "LowerLeg", "Foot"].map(|bone| place(&scene, &format!("J_Bip_{side}_{bone}")));
        let upper = vec3_sub(knee, thigh);
        let lower = vec3_sub(foot, knee);
        assert!(vec3_dot(upper, forward) > 0.9 * vec3_len(upper), "{side} thigh {upper:?}");
        assert!(-lower[1] > 0.9 * vec3_len(lower), "{side} shin {lower:?}");
    }

    send(&mut scene, "Stand");
    assert_eq!(mode(&scene), BodyMode::Vertical);
    step(&mut scene, 60);
    let thigh = place(&scene, "J_Bip_L_UpperLeg");
    let knee = place(&scene, "J_Bip_L_LowerLeg");
    assert!(thigh[1] - knee[1] > 0.6 * vec3_len(vec3_sub(knee, thigh)), "legs under them again");
}

/// A skirt of four panels under a pelvis whose bone axes aren't the body's.
#[test]
fn a_seated_skirt_lies_forward_over_the_thighs() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { seated_skirt } from "../assets/components/secondary_motion/seated_skirt.mms"
            XR.off()
            fn panel(name: str, x: f32, z: f32) -> any {
                // 0.1 m up, and 0.2 m down to the next, flaring 20 degrees. The
                // pelvis's Y is the body's front and its Z the body's down.
                return T.position(x, z, -0.1) { name = name
                    T.position(x * 0.684, z * 0.684, 0.188) { name = name + "_next" } }
            }
            let pelvis = T.rotation(Math.pi / 2.0, 0.0, 0.0) { name = "pelvis"
                panel("front", 0.0, 0.1) panel("back", 0.0, -0.1)
                panel("left", 0.1, 0.0) panel("right", -0.1, 0.0)
                T.position(0.08, 0.0, 0.0) { name = "left_leg" }
                T.position(-0.08, 0.0, 0.0) { name = "right_leg" } }
            let model = T { name = "model" pelvis }
            // Yawed, as a rider in a turning truck.
            let body = T.position(3.0, 1.0, 2.0).rotation(0.0, 0.7, 0.0) { name = "body" model }
            body
            let events = T { name = "pose_events" }
            events
            let state = { skirt = null }
            on(events, "DataEvent", fn(event) {
                if event == "Build" {
                    state.skirt = seated_skirt({
                        panels = [
                            { joint = model.query("[name='front']") next = model.query("[name='front_next']") },
                            { joint = model.query("[name='back']") next = model.query("[name='back_next']") },
                            { joint = model.query("[name='left']") next = model.query("[name='left_next']") },
                            { joint = model.query("[name='right']") next = model.query("[name='right_next']") }]
                        left_leg = model.query("[name='left_leg']") right_leg = model.query("[name='right_leg']") })
                }
                if event == "Sit" { state.skirt.set_seated(body, true) }
                if event == "Stand" { state.skirt.set_seated(body, false) }
            })
            "#,
            "examples/_seated_skirt_test.mms",
        )
        .unwrap();
    step(&mut scene, 2);
    send(&mut scene, "Build");
    let body = TransformSystem::world_trs(&scene.world, named(&scene, "body")).unwrap();
    // Degrees ahead of hanging straight down.
    let lift = |scene: &Universe, name: &str| {
        let along = vec3_sub(place(scene, &format!("{name}_next")), place(scene, name));
        let ahead = vec3_dot(along, quat_rotate_vec3(body.rotation_quat_xyzw, [0.0, 0.0, 1.0]));
        ahead.atan2(-along[1]).to_degrees()
    };
    let names = ["front", "back", "left", "right"];
    let standing = names.map(|name| (lift(&scene, name), place(&scene, name)));
    assert!((standing[0].0 - 20.0).abs() < 1.0, "{standing:?}");

    send(&mut scene, "Sit");
    for (name, wanted) in names.into_iter().zip([75.0, standing[1].0, 55.0, 55.0]) {
        let lifted = lift(&scene, name);
        assert!((lifted - wanted).abs() < 1.0, "{name}: {lifted}, wanted {wanted}");
    }
    for (name, (_, root)) in names.into_iter().zip(standing) {
        let moved = vec3_len(vec3_sub(place(&scene, name), root));
        assert!(moved < 1.0e-3, "{name} came off the waist by {moved}");
    }

    send(&mut scene, "Stand");
    for (name, (wanted, _)) in names.into_iter().zip(standing) {
        assert!((lift(&scene, name) - wanted).abs() < 0.1, "{name} hangs as before");
    }
}
