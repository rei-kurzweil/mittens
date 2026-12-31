//! A peer's avatar sitting in a vehicle's seat, by the names it's sent.
use super::rocket_motion_tests::Uploader;
use crate::engine::Universe;
use crate::engine::ecs::component::{AvatarControlComponent, TransformComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::ik::BodyMode;
use crate::engine::ecs::{ComponentId, EventSignal, World};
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
                if event == "Sit" { peer.avatar().sit_on("van.1", "van_hips") }
                if event == "Stand" { peer.avatar().sit_on("", "") }
                if event == "Unknown" { peer.avatar().sit_on("van.2", "van_hips") }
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
