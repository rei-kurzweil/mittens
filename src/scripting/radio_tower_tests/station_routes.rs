use super::{load, named, raycast, wait_for};
use crate::engine::Universe;
use crate::engine::ecs::component::RoomGraphComponent;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter};
use crate::engine::transform::TransformSpace;

fn move_to(scene: &mut Universe, component: ComponentId, translation: [f32; 3]) {
    scene.command_queue.push_intent_now(
        component,
        IntentValue::PatchTransformTrs {
            component_id: component,
            space: TransformSpace::World,
            translation: Some(translation),
            rotation: None,
        },
    );
    for _ in 0..3 {
        scene.update(1.0 / 60.0, &Default::default());
    }
}

fn check_station(example: &str, source: &str) {
    let mut scene = load(
        &source.replace("morning = true", "morning = true view = \"desktop\""),
        example,
    );
    wait_for(&mut scene, "radio_tower_pool_facade");
    let id = |scene: &Universe, name: &str| {
        named(scene, name).unwrap_or_else(|| panic!("missing {name}"))
    };

    let graph = scene
        .world
        .get_component_by_id_as::<RoomGraphComponent>(id(&scene, "subway_room_graph"))
        .unwrap();
    let connected = |name| {
        let room = id(&scene, name);
        let mut neighbors: Vec<_> = graph
            .runtime
            .core
            .links()
            .filter_map(|(a, b)| {
                if a == room {
                    scene.world.component_label(b)
                } else if b == room {
                    scene.world.component_label(a)
                } else {
                    None
                }
            })
            .collect();
        neighbors.sort_unstable();
        neighbors
    };
    assert_eq!(connected("vent"), ["boiler", "security_room"]);
    assert_eq!(connected("silo_vent"), ["boiler", "silo"]);

    // The old T-junction is filled in. The new boiler opening pierces the
    // wall after its movable grate is out of the way.
    assert!(raycast(&scene.world, [50.0, 2.85, 47.2], [1.0, 0.0, 0.0], 0.25).is_some());
    let grate = id(&scene, "subway_silo_vent_grate_boiler");
    let vent = [35.0, 2.85, 33.45];
    assert!(raycast(&scene.world, vent, [0.0, 0.0, 1.0], 0.9).is_some());
    move_to(&mut scene, grate, [35.0, 4.0, 33.8]);
    assert!(raycast(&scene.world, vent, [0.0, 0.0, 1.0], 0.9).is_none());
    assert!(raycast(&scene.world, [35.65, 2.85, 33.45], [0.0, 0.0, 1.0], 0.9).is_some());

    let player = id(&scene, "local_root");
    let shell = id(&scene, "radio_tower_station_shell");
    for (point, hidden) in [
        ([-28.0, 2.85, 30.0], false), // ground-level entrance
        ([20.0, 4.02, 38.0], true),   // lower platform
        ([45.5, 3.0, 50.25], true),   // security room, back at ground level
        ([35.0, 3.0, 39.15], true),   // boiler room
        ([0.0, 11.05, 51.0], true),   // upper platform
        ([0.0, 16.85, 51.0], false),  // standing on the roof, which is outside
        ([-31.0, 2.85, 30.0], false), // back outside
    ] {
        move_to(&mut scene, player, point);
        let actual =
            crate::engine::ecs::system::TransformSystem::world_position(&scene.world, player)
                .unwrap();
        assert_eq!(
            scene.world.render_hidden_under(shell),
            hidden,
            "target {point:?}, actual {actual:?}"
        );
    }
}

#[test]
fn radio_morning_station_routes_and_shell_visibility() {
    check_station(
        "examples/radio-morning.mms",
        include_str!("../../../examples/radio-morning.mms"),
    );
}

#[test]
fn radio_morning_simple_station_routes_and_shell_visibility() {
    check_station(
        "examples/radio-morning-simple.mms",
        include_str!("../../../examples/radio-morning-simple.mms"),
    );
}
