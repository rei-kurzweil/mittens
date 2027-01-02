//! `multiplayer_player.mms`: one call makes a scene playable alone or by two.
use crate::engine::Universe;
use crate::engine::ecs::component::{
    MultiplayerSessionComponent, TubeLightComponent, UdpSocketComponent,
};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use std::time::Duration;

fn named(scene: &Universe, name: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
}

fn position(scene: &Universe, name: &str) -> [f32; 3] {
    let id = named(scene, name).unwrap_or_else(|| panic!("missing {name}"));
    TransformSystem::world_position(&scene.world, id).unwrap()
}

/// `net` is the scene's own session, so the test doesn't depend on the
/// environment.
fn load(net: &str) -> Universe {
    let source = r#"
        import { multiplayer_player } from "../assets/components/multiplayer_player.mms"
        T.position(0.0, -0.5, 0.0) { Zone.cube([20.0, 0.5, 20.0]) { Collidable.static() {} } }
        let net = NET
        net
        let player = multiplayer_player({
            name = "prefab_test", spawn = [0.0, 0.0, 2.0], view = "desktop", net = net, port = 47061
        })
        let marker = T { name = "share_marker" }
        marker
        player.share({
            connect = fn(group, address) { marker.update_transform([player.rank, 0.0, 0.0]) }
            disconnect = fn() { marker.update_transform([9.0, 0.0, 0.0]) }
        })
    "#
    .replace("NET", net);
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(&source, "examples/_multiplayer_player_test.mms")
        .unwrap();
    scene
}

#[test]
fn alone_there_is_a_player_and_a_dock_but_no_network() {
    if std::env::var_os("MITTENS_MULTIPLAYER_ROLE").is_some() {
        return;
    }
    let mut scene = load("null");
    for _ in 0..30 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    for name in ["local_root", "local_desktop_locomotion", "prefab_test_dock_frame"] {
        assert!(named(&scene, name).is_some(), "missing {name}");
    }
    assert!(named(&scene, "remote_root").is_none());
    assert_eq!(position(&scene, "share_marker"), [0.0; 3]);
    assert!(!scene.world.all_components().any(|id| {
        scene
            .world
            .get_component_by_id_as::<MultiplayerSessionComponent>(id)
            .is_some()
            || scene
                .world
                .get_component_by_id_as::<UdpSocketComponent>(id)
                .is_some()
    }));
}

#[test]
fn two_players_see_each_other_and_shared_things_connect() {
    let mut host = load(r#"MultiplayerSession.host("127.0.0.1:47015").player_name("rei") {}"#);
    let mut client = load(r#"MultiplayerSession.join("127.0.0.1:47015").player_name("dan") {}"#);
    for _ in 0..180 {
        host.update(1.0 / 60.0, &Default::default());
        std::thread::sleep(Duration::from_millis(1));
        client.update(1.0 / 60.0, &Default::default());
        std::thread::sleep(Duration::from_millis(1));
    }
    let apart = position(&client, "local_root")[0] - position(&host, "local_root")[0];
    assert!((apart - 1.2).abs() < 0.1, "players start {apart} m apart");
    for (receiver, sender) in [(&host, &client), (&client, &host)] {
        let remote = position(receiver, "remote_root");
        let local = position(sender, "local_root");
        assert!(
            (0..3).all(|i| (remote[i] - local[i]).abs() < 0.05),
            "remote {remote:?} vs their own {local:?}"
        );
    }
    assert_eq!(position(&host, "share_marker"), [1.0, 0.0, 0.0]);
    assert_eq!(position(&client, "share_marker"), [2.0, 0.0, 0.0]);
}

#[test]
fn the_garage_loads_with_its_trucks_and_book() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            include_str!("../../examples/seat_adjustment.mms"),
            "examples/seat_adjustment.mms",
        )
        .unwrap();
    for name in [
        "local_root",
        "readme_book",
        "seat_adjustment_truck",
        "seat_adjustment_raised_truck",
        "garage_cart",
        "seat_adjustment_garage_pit_door_hinge",
        "seat_adjustment_garage_pit_red_light_tube",
        "seat_adjustment_garage_control_room_door_hinge",
        "seat_adjustment_garage_cables",
        "seat_adjustment_garage_vent",
        "garage_rocket_cabinet",
        "garage_armory_cabinet",
        "garage_armory_crate",
        "garage_armory_machine_gun_1_assembly",
        "seat_adjustment_lot_paving_slabs",
        "seat_adjustment_lot_palm_frond_6",
        "seat_adjustment_lot_fence_side_mesh_0",
        "seat_adjustment_lot_fence_side_texture_13",
        "seat_adjustment_dock_frame",
    ] {
        assert!(named(&scene, name).is_some(), "missing {name}");
    }

    // Each side of the entranceway is drawn only from there, both from near it.
    let garage = named(&scene, "seat_adjustment_garage").unwrap();
    let lot = named(&scene, "seat_adjustment_lot").unwrap();
    let truck = named(&scene, "seat_adjustment_truck").unwrap();
    let armory = named(&scene, "garage_armory_cabinet").unwrap();
    for (viewer, hidden) in [
        ([0.0, 1.6, 4.6], [false, true]),
        ([0.0, 1.6, -5.6], [false, false]),
        ([0.0, 1.6, -9.0], [false, false]),
        ([0.0, 1.6, -20.0], [true, false]),
        ([12.0, 9.0, 4.0], [true, false]),
        ([0.0, 1.6, -9.0], [false, false]),
        ([-5.9, 1.6, -6.5], [false, true]),
        // The trench, the stairs, and the armory past the building's walls.
        ([-2.0, -0.8, -1.6], [false, true]),
        ([7.4, 0.5, 1.0], [false, true]),
        ([11.0, -0.8, -1.5], [false, true]),
        ([0.0, 1.6, 0.0], [false, true]),
    ] {
        scene
            .systems
            .rooms
            .tick(&mut scene.world, Some(viewer), 0.0, &mut scene.command_queue);
        assert_eq!(
            [garage, lot].map(|id| scene.world.room_hidden_under(id)),
            hidden,
            "{viewer:?}"
        );
        // The armory draws only from below the floor and the stairs.
        let below = viewer[1] < -0.25 || (viewer[0] > 6.7 && viewer[0] < 8.2);
        assert_eq!(scene.world.room_hidden_under(armory), !below, "{viewer:?}");
        // It drives in and out, so it's drawn from both sides.
        assert!(!scene.world.room_hidden_under(truck));
    }

    // The trench's button turns its tube light off, and on again.
    let button = named(&scene, "seat_adjustment_garage_control_room_switches_button_2").unwrap();
    let tube = named(&scene, "seat_adjustment_garage_pit_red_light_tube").unwrap();
    let mut brightest = |press: bool| {
        if press {
            scene.command_queue.push_event(
                button,
                EventSignal::Click {
                    raycaster: ComponentId::default(),
                    renderable: button,
                    hit_point: [0.0; 3],
                    screen_pos_px: None,
                },
            );
        }
        // The press lands within these; the blink's clock is the real one.
        for _ in 0..3 {
            scene.update(1.0 / 60.0, &Default::default());
        }
        let mut brightest = 0.0f32;
        for _ in 0..200 {
            scene.update(1.0 / 60.0, &Default::default());
            std::thread::sleep(Duration::from_millis(10));
            let light = scene.world.get_component_by_id_as::<TubeLightComponent>(tube);
            brightest = brightest.max(light.unwrap().intensity);
        }
        brightest
    };
    assert!(brightest(false) > 1.0);
    assert_eq!(brightest(true), 0.0);
    assert!(brightest(true) > 1.0);
}
