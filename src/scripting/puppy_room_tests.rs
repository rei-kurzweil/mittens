use crate::engine::Universe;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::world_raycast::raycast;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformSpace;
use std::time::{Duration, Instant};

fn named(scene: &Universe, name: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
}

fn load_desktop() -> Universe {
    let source = include_str!("../../examples/puppy-room.mms").replace(
        "let use_xr = true\nlet use_desktop = false",
        "let use_xr = false\nlet use_desktop = true",
    );
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(&source, "examples/puppy-room.mms")
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while named(&scene, "puppy_room_surfaces").is_none() {
        assert!(Instant::now() < deadline, "missing puppy_room_surfaces");
        scene.update(1.0 / 60.0, &Default::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    for _ in 0..3 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    scene
}

#[test]
fn puppy_room_builds_the_room_hall_windows_and_ajar_door() {
    let scene = load_desktop();
    for label in [
        "puppy_room_hall_surfaces",
        "puppy_room_hall_lamp",
        "puppy_room_window_frames",
        "puppy_room_god_rays",
        "puppy_room_window_patches",
        "puppy_room_door_hinge",
        "puppy_room_door_panel",
        "puppy_room_bed_frame",
        "puppy_room_bears",
        "kawaii_twilight_sky",
    ] {
        assert!(named(&scene, label).is_some(), "{label}");
    }
    // One beam light per window.
    for i in 0..3 {
        let label = format!("puppy_room_window_beam_{i}");
        assert!(named(&scene, &label).is_some(), "{label}");
    }
    assert!(named(&scene, "puppy_room_window_beam_3").is_none());
    // The door starts ajar, so its light is in the hall.
    let spill = named(&scene, "puppy_room_door_spill").unwrap();
    assert!(!scene.world.render_hidden_under(spill));
    let wall_light = named(&scene, "puppy_room_door_wall_light").unwrap();
    assert!(!scene.world.render_hidden_under(wall_light));
    // The street and houses wait until someone is by the windows.
    let detail = named(&scene, "puppy_room_outside_detail").unwrap();
    assert!(scene.world.render_hidden_under(detail));
    // The room is turned so the hall spawn (world +x of the door) faces it:
    // the floor is under the room's middle, and looking from the spawn
    // toward the door, the ajar panel is in the way within reach.
    assert!(raycast(&scene.world, [-2.75, 1.0, 0.0], [0.0, -1.0, 0.0], 1.1).is_some());
    assert!(raycast(&scene.world, [0.5, 1.0, 0.0], [-1.0, 0.0, 0.0], 0.8).is_some());
}

#[test]
fn puppy_room_graph_starts_in_the_hall_with_the_pools_unbuilt() {
    let scene = load_desktop();
    // From the hall, its neighbours draw (the room, the leg to the pools and
    // the pool entrance); the pool halls are neither drawn nor built yet.
    for label in [
        "puppy_room_room_view",
        "puppy_room_hall_view",
        "puppy_room_right_hall_view",
        "puppy_room_pool_entrance",
        "puppy_room_pool_glow",
    ] {
        let id = named(&scene, label).unwrap_or_else(|| panic!("{label}"));
        assert!(!scene.world.render_hidden_under(id), "{label} drawn");
    }
    for label in ["puppy_room_pool_front", "puppy_room_pool_back"] {
        let id = named(&scene, label).unwrap_or_else(|| panic!("{label}"));
        assert!(scene.world.render_hidden_under(id), "{label} not drawn");
    }
    assert!(named(&scene, "indoor_pool").is_none());
    assert!(named(&scene, "puppy_room_dock_frame").is_some(), "the Panels dock");
    // The leg to the pools has a floor along it (local (9.3, 7) is world
    // (7, -9.3)), and its far end is open between the collar's sides.
    assert!(raycast(&scene.world, [7.0, 1.0, -9.3], [0.0, -1.0, 0.0], 1.1).is_some());
    assert!(raycast(&scene.world, [12.6, 1.0, -9.3], [1.0, 0.0, 0.0], 1.0).is_none());
}

#[test]
fn puppy_apartment_returns_to_the_outside_room_without_an_outside_sensor() {
    let source = r#"
        import { puppy_apartment_block } from "../assets/components/buildings/puppy_apartment_block.mms"
        let player = T.position(0.0, 0.8, 12.0) {
            name = "apartment_test_player"
            Zone.cube([0.21, 0.5, 0.21]) { Collidable.sensor() {} }
        }
        player
        let apartment = puppy_apartment_block("test_apartment", [0.0, 0.0, 0.0], 0.0, {
            floors = 2 player = player
        })
        let root = apartment.root
        root
    "#;
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(source, "examples/_puppy_apartment_test.mms")
        .unwrap();
    scene.update(1.0 / 60.0, &Default::default());
    let component = |label| named(&scene, label).unwrap_or_else(|| panic!("missing {label}"));
    let player = component("apartment_test_player");
    let lobby = component("test_apartment_lobby_view");
    let stairs = component("test_apartment_stair_view");
    let hall = component("test_apartment_hall_1");
    let bedroom = component("test_apartment_u1f_bed_view");
    let zone_center =
        |label| TransformSystem::world_position(&scene.world, component(label)).unwrap();
    let lobby_center = zone_center("test_apartment_lobby_zone");
    let stairs_center = zone_center("test_apartment_stair_zone");
    let hall_center = zone_center("test_apartment_hall_1_zone");
    let main_center = zone_center("test_apartment_u1f_main_zone_0");
    let outdoors = [0.0, 0.8, 12.0];
    assert!(named(&scene, "test_apartment_outside_zone").is_none());
    assert!(!scene.world.render_hidden_under(lobby));
    assert!(scene.world.render_hidden_under(stairs));

    let move_player = |scene: &mut Universe, translation| {
        scene.command_queue.push_intent_now(
            player,
            IntentValue::PatchTransformTrs {
                component_id: player,
                space: TransformSpace::World,
                translation: Some(translation),
                rotation: None,
            },
        );
        scene.update(1.0 / 60.0, &Default::default());
    };
    move_player(&mut scene, lobby_center);
    assert!(!scene.world.render_hidden_under(stairs));
    move_player(&mut scene, stairs_center);
    assert!(!scene.world.render_hidden_under(hall));
    move_player(&mut scene, hall_center);
    assert!(scene.world.render_hidden_under(bedroom));
    move_player(&mut scene, main_center);
    assert!(!scene.world.render_hidden_under(bedroom));

    move_player(&mut scene, hall_center);
    assert!(scene.world.render_hidden_under(bedroom));
    move_player(&mut scene, stairs_center);
    move_player(&mut scene, lobby_center);
    move_player(&mut scene, outdoors);
    assert!(!scene.world.render_hidden_under(lobby));
    assert!(scene.world.render_hidden_under(stairs));
    assert!(scene.world.render_hidden_under(hall));

    move_player(&mut scene, lobby_center);
    assert!(!scene.world.render_hidden_under(stairs));
}
