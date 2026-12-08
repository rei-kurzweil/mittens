use crate::engine::Universe;
use crate::engine::ecs::component::{
    AvatarControlComponent, MotionBlendComponent, MotionCorrection,
};
use crate::engine::ecs::system::{TransformSystem, ik::lower_body::FootPhase};
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformSpace;
use crate::utils::math::quat_from_axis_angle;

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

#[test]
fn desktop_peer_keeps_body_height_and_walks_with_raw_and_blended_root() {
    use super::rocket_motion_tests::Uploader;

    for blended in [false, true] {
        let mut scene = Universe::new(World::default());
        let source = r#"
            import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
            XR.off()
            let peer = make_rooftop_player({
                prefix = "remote" local_player = false avatar = "mitten"
                use_xr = false use_desktop = true peer_hands = true
            })
            peer.root
            if BLEND {
                let blend = MotionBlend.over(0.075) { name = "blend" }
                peer.root.attach(blend)
            }
            let events = T { name = "pose_events" }
            events
            on(events, "DataEvent", fn(event) { peer.set_remote_desktop_head(event == "Desktop") })
            T.position(0.0, -0.5, 3.0) {
                name = "near_floor"
                Zone.cube([20.0, 0.5, 4.0]) { Collidable.static() {} }
            }
            T.position(0.0, -0.5, -5.0) {
                name = "far_floor"
                Zone.cube([20.0, 0.5, 4.0]) { Collidable.static() {} }
            }
            T.position(0.0, -0.32, -11.0) {
                Zone.cube([20.0, 0.5, 2.0]) { Collidable.static() {} }
            }
        "#;
        scene
            .load_mms_source_at_path(
                &source.replace("BLEND", if blended { "true" } else { "false" }),
                "examples/_peer_avatar_pose_test.mms",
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
        let root = named(&scene, "remote_root");
        let head = named(&scene, "remote_head_target");
        let avc = named(&scene, "remote_avatar");
        let model_root = scene
            .world
            .get_component_by_id_as::<AvatarControlComponent>(avc)
            .unwrap()
            .model_root_id
            .unwrap();
        let head_mount = scene
            .world
            .get_component_by_id_as::<AvatarControlComponent>(avc)
            .unwrap()
            .head_mount
            .unwrap();
        let events = named(&scene, "pose_events");
        let set_head_mode = |scene: &mut Universe, mode: &str| {
            scene.command_queue.push_event(
                events,
                EventSignal::DataEvent {
                    name: mode.into(),
                    payload: None,
                },
            );
            step(scene, 4);
        };
        let set_head = |scene: &mut Universe, axis, angle| {
            scene.command_queue.push_intent_now(
                head,
                IntentValue::PatchTransformTrs {
                    component_id: head,
                    space: TransformSpace::Local,
                    translation: None,
                    rotation: Some(quat_from_axis_angle(axis, angle)),
                },
            );
            step(scene, 6);
        };
        let position =
            |scene: &Universe, id| TransformSystem::world_position(&scene.world, id).unwrap();

        // The same replicated pivot used as a measured eye pose reproduces the bob.
        let pitch_axis = [1.0, 0.0, 0.0];
        set_head(&mut scene, pitch_axis, -0.85);
        let down_view = position(&scene, model_root)[1];
        set_head(&mut scene, pitch_axis, 0.85);
        assert!((position(&scene, model_root)[1] - down_view).abs() > 0.05);

        set_head_mode(&mut scene, "Desktop");
        set_head(&mut scene, pitch_axis, 0.0);
        // Allow steps started under the previous convention to finish.
        step(&mut scene, 90);
        let standing_y = position(&scene, model_root)[1];
        let neutral_head = TransformSystem::world_trs(&scene.world, head_mount).unwrap();
        for (axis, angle) in [
            (pitch_axis, -0.85),
            ([0.0, 0.0, 1.0], 0.55),
            (pitch_axis, 0.85),
        ] {
            set_head(&mut scene, axis, angle);
            let model_y = position(&scene, model_root)[1];
            assert!(
                (standing_y - model_y).abs() < 0.002,
                "axis={axis:?}, angle={angle}, standing={standing_y}, tilted={model_y}"
            );
            assert_ne!(
                TransformSystem::world_trs(&scene.world, head_mount)
                    .unwrap()
                    .rotation_quat_xyzw,
                neutral_head.rotation_quat_xyzw
            );
            let feet = scene.systems.lower_body_ik.feet(avc).unwrap();
            assert!(
                feet.iter()
                    .all(|foot| foot.support.is_some() && foot.solved_sole[1].abs() < 0.025),
                "axis={axis:?}, angle={angle}, model_y={model_y}, feet={feet:?}"
            );
        }

        let blend = blended.then(|| named(&scene, "blend"));
        let receive_root = |scene: &mut Universe, translation, yaw, linear, angular| {
            let rotation = quat_from_axis_angle([0.0, 1.0, 0.0], yaw);
            if let Some(blend) = blend {
                scene
                    .world
                    .get_component_by_id_as_mut::<MotionBlendComponent>(blend)
                    .unwrap()
                    .pending = Some(MotionCorrection {
                    translation,
                    rotation_quat_xyzw: rotation,
                    linear: Some(linear),
                    acceleration: Some([0.0; 3]),
                    angular: Some(angular),
                });
            } else {
                scene.command_queue.push_intent_now(
                    root,
                    IntentValue::PatchTransformTrs {
                        component_id: root,
                        space: TransformSpace::World,
                        translation: Some(translation),
                        rotation: Some(rotation),
                    },
                );
            }
        };
        let mut swung = false;
        let mut swung_after_seam = false;
        let mut max_gap = 0.0_f32;
        for index in 1..=70 {
            let translation = [0.0, 0.0, -(index as f32) * 0.1];
            // Turn to the side while still moving, as with a desktop strafe.
            let yaw = ((index as f32 - 40.0) * 0.15).clamp(0.0, std::f32::consts::FRAC_PI_2);
            receive_root(&mut scene, translation, yaw, [0.0, 0.0, -2.0], [0.0; 3]);
            for _ in 0..3 {
                step(&mut scene, 1);
                let feet = scene.systems.lower_body_ik.feet(avc).unwrap();
                assert!(
                    feet.iter().any(|foot| foot.support.is_some()),
                    "lost both supports while crossing the floor, blended={blended}, feet={feet:?}"
                );
                let gap = feet
                    .iter()
                    .filter(|foot| matches!(foot.phase, FootPhase::Rest | FootPhase::Planted))
                    .filter_map(|foot| Some((foot.solved_sole[1] - foot.support_height?).abs()))
                    .fold(f32::INFINITY, f32::min);
                max_gap = max_gap.max(gap);
                let swinging = feet.iter().any(|foot| foot.phase == FootPhase::Swing);
                swung |= swinging;
                swung_after_seam |= swinging && position(&scene, root)[2] < -1.2;
            }
        }
        assert!(
            max_gap <= 0.02,
            "closest planted sole floated {max_gap:.3} m above support, blended={blended}"
        );
        assert!(
            swung,
            "walking did not produce a swing, blended={blended}, status={:?}",
            scene.systems.lower_body_ik.status(avc)
        );
        assert!(
            swung_after_seam,
            "gait stopped after crossing the floor seam"
        );
        assert!(position(&scene, root)[1].abs() < 0.001);

        use crate::engine::ecs::system::ik::head_neck_body_constraint::HeadNeckBodyConstraintStatus;
        if blended {
            // Repeatedly reading and rewriting a world-space scale used to
            // accumulate enough error to take both IK solvers offline.
            for frame in (0..1800).step_by(3) {
                receive_root(
                    &mut scene,
                    [0.0, 0.0, -7.0],
                    frame as f32 * 0.018,
                    [0.0; 3],
                    [0.0, 1.08, 0.0],
                );
                step(&mut scene, 3);
                assert_eq!(
                    scene.systems.head_neck_body_constraint.status(avc),
                    HeadNeckBodyConstraintStatus::Ready,
                    "head constraint dropped after {frame} frames of blended yaw"
                );
                assert!(scene.systems.lower_body_ik.feet(avc).is_some());
            }
        }

        // Sample the airborne pose and then land on a higher collider.
        for (translation, floor) in [([0.0, 0.7, -8.8], None), ([0.0, 0.18, -10.0], Some(0.18))] {
            receive_root(&mut scene, translation, 1.5, [0.0; 3], [0.0; 3]);
            // Let the reception settle and any final landing steps finish.
            step(&mut scene, 90);
            let body_position = position(&scene, model_root);
            for angle in [-0.85, 0.85] {
                set_head(&mut scene, pitch_axis, angle);
                let after_pitch = position(&scene, model_root);
                assert!(
                    (0..3).all(|axis| (body_position[axis] - after_pitch[axis]).abs() < 0.003),
                    "pitch moved the body from {body_position:?} to {after_pitch:?}, floor={floor:?}"
                );
                assert_eq!(
                    scene.systems.head_neck_body_constraint.status(avc),
                    HeadNeckBodyConstraintStatus::Ready
                );
                let feet = scene.systems.lower_body_ik.feet(avc).unwrap();
                if let Some(floor) = floor {
                    assert!(
                        feet.iter().all(|foot| {
                            foot.phase == FootPhase::Planted
                                && foot.support.is_some()
                                && (foot.solved_sole[1] - floor).abs() < 0.025
                        }),
                        "landing did not restore both contacts: {feet:?}"
                    );
                } else {
                    assert!(feet.iter().all(|foot| foot.phase == FootPhase::Airborne));
                }
            }
        }
    }
}

#[test]
fn real_desktop_pitch_input_keeps_the_transmitted_pivot_and_both_stances_fixed() {
    use super::rocket_motion_tests::Uploader;
    use crate::engine::ecs::component::TransformComponent;
    use crate::engine::ecs::system::ik::BodyMode;
    use crate::engine::transform::TransformTrs;
    use crate::engine::user_input::{InputState, Key, NamedKey};

    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
        import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
        XR.off()
        let voice = Amplitude.rolling_window(0.08) {}
        let local = make_rooftop_player({
            prefix = "local" local_player = true avatar = "mitten" use_xr = false use_desktop = true
            voice_level = voice mouth_tuning = { center_rms = 0.05 range_rms = 0.08 amount = 1.0 }
        })
        I.speed(2.0) {
            InputTransformMode.forward_z() { fps_rotation() roll_axis_y() pitch_target("../#local_head_target") }
            local.locomotion
        }
        let peer = make_rooftop_player({
            prefix = "remote" local_player = false avatar = "mitten" use_xr = false use_desktop = true
        })
        peer.root
        peer.root.update_transform([3.0, 0.0, 0.0])
        peer.set_remote_desktop_head(true)
        T.position(0.0, -0.5, 0.0) { Zone.cube([20.0, 0.5, 20.0]) { Collidable.static() {} } }
    "#, "examples/_desktop_pitch_peer_test.mms").unwrap();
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
    step(&mut scene, 30);

    let sender = named(&scene, "local_head_target");
    let receiver = named(&scene, "remote_head_target");
    let avatars = [
        named(&scene, "local_avatar"),
        named(&scene, "remote_avatar"),
    ];
    let model_roots = avatars.map(|id| {
        scene
            .world
            .get_component_by_id_as::<AvatarControlComponent>(id)
            .unwrap()
            .model_root_id
            .unwrap()
    });
    let head_pose = |scene: &Universe| {
        let head = &scene
            .world
            .get_component_by_id_as::<TransformComponent>(sender)
            .unwrap()
            .transform;
        TransformTrs::new(head.translation, head.rotation, head.scale)
    };
    let original = head_pose(&scene);
    let world_y =
        |scene: &Universe, id| TransformSystem::world_position(&scene.world, id).unwrap()[1];
    let original_y = model_roots.map(|id| world_y(&scene, id));

    for direction in [NamedKey::ArrowUp, NamedKey::ArrowDown, NamedKey::ArrowUp] {
        let mut input = InputState::default();
        input.keys_down.insert(Key::Named(direction));
        input.keys_pressed.insert(Key::Named(direction));
        for _ in 0..35 {
            scene.update(1.0 / 60.0, &input);
            input.keys_pressed.clear();
            let pose = head_pose(&scene);
            assert!(
                (0..3)
                    .all(|axis| (pose.translation[axis] - original.translation[axis]).abs() < 1e-4),
                "desktop pitch leaked into outgoing translation: {pose:?}, rest={original:?}"
            );
            scene.command_queue.push_intent_now(
                receiver,
                IntentValue::SetTransformTrs {
                    component_id: receiver,
                    space: TransformSpace::Local,
                    value: pose,
                },
            );
            for (index, &avatar) in avatars.iter().enumerate() {
                assert!((world_y(&scene, model_roots[index]) - original_y[index]).abs() < 0.003);
                assert_eq!(scene.systems.body_solver.mode(avatar), BodyMode::Vertical);
                let feet = scene.systems.lower_body_ik.feet(avatar).unwrap();
                assert!(
                    feet.iter()
                        .all(|foot| foot.support.is_some() && foot.phase != FootPhase::Swing),
                    "pitch disturbed the stance: {feet:?}"
                );
            }
        }
    }
    assert_ne!(
        head_pose(&scene).rotation_quat_xyzw,
        original.rotation_quat_xyzw
    );
}
