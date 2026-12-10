use crate::engine::Universe;
use crate::engine::ecs::system::world_raycast::raycast;
use crate::engine::ecs::{ComponentId, World};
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
