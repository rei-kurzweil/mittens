use crate::engine::ecs::World;
use crate::engine::ecs::component::DamageComponent;

#[test]
fn subway_station_floors_take_more_damage_than_walls_pillars_and_ceilings() {
    use super::rocket_motion_tests::Uploader;
    use crate::engine::Universe;
    use crate::engine::ecs::component::DestroyableComponent;
    use crate::engine::ecs::system::world_raycast::raycast;
    use std::time::{Duration, Instant};

    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(
        r#"
        import { subway_loop_stations } from "../assets/components/towns/subway_loop_stations.mms"
        import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
        import { subway_dark_surface } from "../assets/components/towns/subway_loop_terrain.mms"
        let station = subway_loop_stations(subway_loop_layout(), subway_dark_surface())
        station.root
        "#,
        "examples/_subway_station_surface_damage.mms",
    ).unwrap();
    let mut uploader = Uploader::default();
    let mut tick = |scene: &mut Universe| {
        scene.update(1.0 / 60.0, &Default::default());
        scene.systems.prepare_render(
            &mut scene.world, &mut scene.visuals, &mut scene.render_assets,
            &mut uploader, &mut scene.command_queue,
        );
    };
    tick(&mut scene);
    let world = &scene.world;
    for (name, threshold) in [
        ("subway_lower_walls", 2.0), ("subway_upper_walls", 2.0), ("subway_lower_pillars", 2.0),
        ("subway_lower_ceiling_slab", 3.0), ("subway_upper_ceiling", 3.0),
        ("subway_lower_platform", 24.0), ("subway_upper_platform", 24.0),
        ("subway_upper_tunnel_floors", 24.0), ("subway_stairwell_landing", 24.0),
    ] {
        let root = world.all_components().find(|&id| world.component_label(id) == Some(name)).unwrap();
        let marker = world.children_of(root).iter().find_map(|&id| world.get_component_by_id_as::<DestroyableComponent>(id)).unwrap();
        assert_eq!(marker.threshold, threshold, "{name}");
    }

    let wall = |world: &World| raycast(world, [-12.0, 3.0, -27.2], [0., 0., 1.], 1.4);
    let pillar = |world: &World| raycast(world, [0.0, 3.0, -35.5], [0., 0., -1.], 1.6);
    let ceiling = |world: &World| raycast(world, [-15.0, 5.4, -31.0], [0., 1., 0.], 0.9);
    let floor = |world: &World| raycast(world, [-14.0, 2.1, -34.0], [0., -1., 0.], 1.0);
    assert!(wall(world).is_some() && pillar(world).is_some() && ceiling(world).is_some());
    let intact_floor = floor(world).unwrap();
    let impact = |scene: &mut Universe, position, amount| {
        scene.world.add_component(DamageComponent {
            position, radius: 0.65, amount, blast: None, dent: None, ragdoll_push: None, carve: None,
        });
    };
    impact(&mut scene, [-12.0, 3.0, -26.4], 2.0);
    impact(&mut scene, [0.0, 3.0, -36.2], 2.0);
    impact(&mut scene, [-15.0, 6.0, -31.0], 3.0);
    impact(&mut scene, [-14.0, 1.51, -34.0], 23.0);
    let deadline = Instant::now() + Duration::from_secs(5);
    while wall(&scene.world).is_some() || pillar(&scene.world).is_some() || ceiling(&scene.world).is_some() {
        assert!(Instant::now() < deadline, "a wall, pillar, or ceiling did not carve");
        tick(&mut scene);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(floor(&scene.world), Some(intact_floor));
    impact(&mut scene, [-14.0, 1.51, -34.0], 1.0);
    let deadline = Instant::now() + Duration::from_secs(5);
    while floor(&scene.world).is_some_and(|distance| distance < intact_floor + 0.1) {
        assert!(Instant::now() < deadline, "the floor did not carve at its higher threshold");
        tick(&mut scene);
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn subway_train_panels_carve_and_windows_break_away() {
    use super::rocket_motion_tests::Uploader;
    use crate::engine::Universe;
    use crate::engine::ecs::system::world_raycast::raycast;

    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { subway_car } from "../assets/components/trains/subway_car.mms"
            let car = subway_car({ light = false })
            car.root
            "#,
            "examples/_subway_car_test.mms",
        )
        .unwrap();
    let mut uploader = Uploader::default();
    let mut tick = |scene: &mut Universe| {
        scene.update(1.0 / 60.0, &Default::default());
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
    };
    tick(&mut scene);
    let shell = scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some("subway_car_shell"))
        .unwrap();
    let original_batch = scene.visuals.instance_handle_for_component(shell).unwrap();
    let window = |world: &World| raycast(world, [2.0, 2.275, 6.8], [-1., 0., 0.], 0.8);
    let wall = |world: &World| raycast(world, [2.0, 1.10, 0.45], [-1., 0., 0.], 0.8);
    let roof = |world: &World| raycast(world, [0., 4., 1.25], [0., -1., 0.], 0.8);
    assert!(window(&scene.world).is_some());
    assert!(wall(&scene.world).is_some());
    assert!(roof(&scene.world).is_some());

    for (position, amount) in [
        ([1.46, 2.275, 6.8], 3.0),
        ([1.46, 1.10, 0.45], 3.0),
        ([0., 3.475, 1.25], 6.0),
    ] {
        scene.world.add_component(DamageComponent {
            position,
            radius: 0.12,
            amount,
            blast: None,
            dent: None,
            ragdoll_push: None,
            carve: None,
        });
    }
    let intact_count = scene.visuals.instance_count();
    tick(&mut scene);
    assert!(window(&scene.world).is_none());
    assert!(wall(&scene.world).is_some());
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while roof(&scene.world).is_some() && std::time::Instant::now() < deadline {
        tick(&mut scene);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(roof(&scene.world).is_none());
    assert!(raycast(&scene.world, [0.45, 4.0, 1.25], [0., -1., 0.], 0.8).is_some());
    let updated_batch = scene.visuals.instance_handle_for_component(shell).unwrap();
    assert_eq!(updated_batch, original_batch, "the shell only stops drawing the cut slab");

    scene.world.add_component(DamageComponent {
        position: [1.46, 1.10, 0.45],
        radius: 0.12,
        amount: 3.0,
        blast: None,
        dent: None,
        ragdoll_push: None,
        carve: None,
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while wall(&scene.world).is_some() && std::time::Instant::now() < deadline {
        tick(&mut scene);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(wall(&scene.world).is_none());
    assert!(scene.visuals.instance_handle_for_component(shell).is_some());
    // The two carved surfaces each add one mesh and up to three pieces of debris.
    assert!(scene.visuals.instance_count() <= intact_count + 7);
    assert!(raycast(&scene.world, [0., 1.2, 0.], [0., -1., 0.], 0.5).is_some());
}

#[test]
fn subway_platform_launcher_shares_cooldown_between_manual_and_auto_fire() {
    use super::rocket_motion_tests::{TestClock, advance};
    use crate::engine::Universe;
    use crate::engine::ecs::{EventSignal, SignalEmitter};
    use std::sync::Arc;

    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(
            r#"
            import { surveillance_camera } from "../assets/components/control_room/surveillance_camera.mms"
            Clock.bpm(90)
            let turret = surveillance_camera({
                gun = "rocket"
                pitch = 0.0
                targets = fn() { return [{ point = [0.0, -0.28, -10.0] kind = "npc" }] }
            })
            turret.root
            let events = T { name = "subway_turret_test_events" }
            events
            on(events, "DataEvent", fn(event) {
                if event == "manual" { turret.set_manual(true) turret.fire_start() }
                if event == "auto" { turret.set_manual(false) turret.set_armed(true) }
            })
            "#,
            "examples/_subway_turret_test.mms",
        )
        .unwrap();
    let events = scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some("subway_turret_test_events"))
        .unwrap();
    let send = |scene: &mut Universe, name: &str| {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
    };
    let flights = |scene: &Universe| {
        scene
            .world
            .all_components()
            .filter(|&id| scene.world.component_label(id) == Some("sta_rocket_flight"))
            .count()
    };

    send(&mut scene, "manual");
    advance(&mut scene, &clock);
    advance(&mut scene, &clock);
    assert_eq!(flights(&scene), 1);
    send(&mut scene, "manual");
    advance(&mut scene, &clock);
    assert_eq!(flights(&scene), 1);
    send(&mut scene, "auto");
    for _ in 0..11 * 120 {
        advance(&mut scene, &clock);
    }
    assert_eq!(
        flights(&scene),
        0,
        "the first rocket expired during cooldown"
    );
    for _ in 0..2 * 120 {
        advance(&mut scene, &clock);
    }
    assert_eq!(
        flights(&scene),
        1,
        "automatic fire resumed once the cooldown ended"
    );
}

#[test]
fn subway_raider_flies_on_silver_rockets_and_fires_back_after_damage() {
    use super::rocket_motion_tests::{TestClock, Uploader, advance};
    use crate::engine::Universe;
    use crate::engine::ecs::system::TransformSystem;
    use crate::engine::ecs::{EventSignal, SignalEmitter};
    use std::sync::Arc;

    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(
            r#"
            import { npc_mitten } from "../assets/components/characters/npc_mitten/npc_mitten.mms"
            import { mitten_antagonist } from "../assets/components/characters/target_combat.mms"
            Clock.bpm(120)
            let aim = T.position(0.0, 2.7, 10.0) { name = "raider_test_target" }
            aim
            let muzzle_report = T { name = "raider_airborne_shot" }
            muzzle_report
            let raider = npc_mitten({
                prefix = "test_raider" avatar = "mitten" use_xr = true use_desktop = false
                position = [0.0, 1.0, 0.0] yaw = Math.pi strafe = 0.0
                starter_leg_rockets = true
                weapon = "plasma" weapon_name = "test_raider_plasma"
                combat = mitten_antagonist player = aim
                on_shot = fn(pose, mode) { muzzle_report.set_translation(pose.translation, "world") }
            })
            raider.root
            let events = T { name = "raider_test_events" }
            events
            on(events, "DataEvent", fn(event) { raider.take_damage(0.0, 10.0) })
            "#,
            "examples/_subway_raider_test.mms",
        )
        .unwrap();
    let named = |scene: &Universe, label| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
    };
    let mut uploader = Uploader::default();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        advance(&mut scene, &clock);
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
        if named(&scene, "test_raider_left_leg_rocket").is_some()
            && named(&scene, "test_raider_right_leg_rocket").is_some()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "starter leg rockets did not mount"
        );
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let root = named(&scene, "test_raider_root").unwrap();
    let y = |scene: &Universe| TransformSystem::world_position(&scene.world, root).unwrap()[1];
    let start_y = y(&scene);
    scene.command_queue.push_event(
        named(&scene, "raider_test_events").unwrap(),
        EventSignal::DataEvent {
            name: "hit".into(),
            payload: None,
        },
    );
    for _ in 0..72 {
        advance(&mut scene, &clock);
    }
    assert!(y(&scene) > start_y + 1.0, "damage triggers a climb");
    for _ in 0..3 * 120 {
        advance(&mut scene, &clock);
    }
    let shot = named(&scene, "raider_airborne_shot").unwrap();
    let shot_y = TransformSystem::world_position(&scene.world, shot).unwrap()[1];
    assert!(shot_y > start_y + 3.0, "the raider fires while airborne");
    for _ in 0..3 * 120 {
        advance(&mut scene, &clock);
    }
    assert!(
        (y(&scene) - start_y).abs() < 0.05,
        "returns to launch elevation"
    );
}

#[test]
fn subway_station_loads_with_the_rocket_launcher_on_the_second_camera() {
    use crate::engine::Universe;

    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            include_str!("../../examples/subway-station.mms"),
            "examples/subway-station.mms",
        )
        .unwrap();
    assert!(
        scene
            .world
            .all_components()
            .any(|id| { scene.world.component_label(id) == Some("subway_camera_1_rocket_muzzle") })
    );
    // The inside comes from subway_interior.mms under the same names: its
    // drawing, the room zones (its own and the scene's tunnels and portal
    // entrances), the vent and the security room's map.
    for label in [
        "subway_interior",
        "subway_room_zones",
        "subway_lower_room_zone",
        "subway_lower_west_tunnel_zone",
        "subway_west_entrance_room_zone",
        "subway_upper_tunnel_room_zone",
        "subway_lower_station",
        "subway_washroom_holder",
    ] {
        assert!(
            scene
                .world
                .all_components()
                .any(|id| scene.world.component_label(id) == Some(label)),
            "{label}"
        );
    }
    // The map reads the room zones, so it's built once the scene has run for
    // a couple of frames.
    for _ in 0..4 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    assert!(
        scene
            .world
            .all_components()
            .any(|id| scene.world.component_label(id) == Some("subway_station_map")),
        "subway_station_map"
    );
}

#[test]
fn subway_third_raider_waits_for_the_pickup_then_boards_and_drives() {
    use super::rocket_motion_tests::{TestClock, advance};
    use crate::engine::Universe;
    use crate::engine::ecs::system::TransformSystem;
    use crate::engine::ecs::{EventSignal, SignalEmitter};

    let clock = std::sync::Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(
            r#"
            import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
            import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
            import { subway_mitten_raiders } from "../assets/components/towns/subway_mitten_raiders.mms"
            let layout = subway_loop_layout()
            let control = subway_control_state({ host = true doors = [] cameras = 0 monitors = 0 })
            let ground_y = layout.terrace.y
            let chassis = T { name = "test_pickup_chassis" }
            let truck = T.position(150.0, ground_y, 56.5).rotation(0.0, Math.pi / 2.0, 0.0) { chassis }
            truck
            T.position(150.0, ground_y - 0.5, 56.5).scale(30.0, 1.0, 30.0) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() }
            }
            let input = T { name = "test_pickup_input" }
            input
            let state = { occupied = true claimed = false drives = 0 }
            truck.drive_status = fn() { return { mounted = state.occupied } }
            truck.script_driver_active = fn() { return state.claimed }
            truck.claim_script_driver = fn() {
                if state.occupied || state.claimed { return false }
                state.claimed = true
                return true
            }
            truck.release_script_driver = fn() { state.claimed = false }
            truck.set_powered = fn(value) {}
            truck.set_control_input = fn(value) {
                if value.throttle > 0.0 { state.drives = state.drives + 1 }
                input.set_translation([state.drives, 0.0, 0.0], "world")
            }
            let car_root = T { name = "test_car" }
            car_root
            let train = { root = car_root cars = fn() { return [{ root = car_root floor_top = 0.95 }] } }
            let fleet = { truck_at = fn(index) { return { truck = truck chassis = chassis } } }
            let raiders = subway_mitten_raiders({ layout = layout control = control train = train
                host = true pickups = fleet mitten_truck = 0 hostiles = fn() { return [] }
            })
            raiders.root
            control.add_mitten()
            control.add_mitten()
            let events = T { name = "test_deploy_events" }
            events
            on(events, "DataEvent", fn(event) {
                if event == "third" { control.add_mitten() }
                if event == "free" { state.occupied = false }
            })
            "#,
            "examples/_subway_raider_deployment_test.mms",
        )
        .unwrap();
    let named = |scene: &Universe, label: &str| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
    };
    let send = |scene: &mut Universe, name: &str| {
        scene.command_queue.push_event(
            named(scene, "test_deploy_events").unwrap(),
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
    };
    let car = named(&scene, "test_car").unwrap();
    let chassis = named(&scene, "test_pickup_chassis").unwrap();
    assert!(named(&scene, "subway_mitten_2_frame").is_none());
    for i in 0..2 {
        let label = format!("subway_mitten_{i}_frame");
        assert_eq!(
            scene.world.parent_of(named(&scene, &label).unwrap()),
            Some(car)
        );
    }

    send(&mut scene, "third");
    for _ in 0..8 {
        advance(&mut scene, &clock);
    }
    let driver = named(&scene, "subway_mitten_2_frame").unwrap();
    assert!(![Some(car), Some(chassis)].contains(&scene.world.parent_of(driver)));
    let input = named(&scene, "test_pickup_input").unwrap();
    assert_eq!(
        TransformSystem::world_position(&scene.world, input).unwrap()[0],
        0.0
    );

    send(&mut scene, "free");
    for _ in 0..6 * 120 {
        advance(&mut scene, &clock);
        if TransformSystem::world_position(&scene.world, input).unwrap()[0] > 0.0 {
            break;
        }
    }
    assert_eq!(scene.world.parent_of(driver), Some(chassis));
    assert!(TransformSystem::world_position(&scene.world, input).unwrap()[0] > 0.0);
    for i in 0..2 {
        let label = format!("subway_mitten_{i}_frame");
        assert_eq!(
            scene.world.parent_of(named(&scene, &label).unwrap()),
            Some(car)
        );
    }
}

#[test]
fn subway_turrets_stun_explode_and_invalidate_monitor_feeds() {
    use super::rocket_motion_tests::{TestClock, Uploader, advance};
    use crate::engine::Universe;
    use crate::engine::ecs::system::TransformSystem;
    use crate::engine::ecs::{EventSignal, SignalEmitter, component::TextComponent};

    let mut scene = Universe::new(World::default());
    let clock = std::sync::Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    scene.load_mms_source_at_path(
        r#"
        import { surveillance_camera } from "../assets/components/control_room/surveillance_camera.mms"
        import { control_room } from "../assets/components/control_room/control_room.mms"
        import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
        Clock.bpm(120)
        let control = subway_control_state({ host = true doors = [] cameras = 2 monitors = 1 repair_seconds = 0.5 })
        control.root
        fn camera(index, gun) {
            let camera = surveillance_camera({ name = "test_" + gun gun = gun
                on_stun = fn() { control.stun_camera(index) }
                on_destroy = fn(ammo) { control.destroy_camera(index, ammo) }
            })
            T.position(index * 10.0, 5.0, 0.0) { camera.root }
            return camera
        }
        let plasma = camera(0, "plasma")
        let launcher = camera(1, "rocket")
        let room = control_room({ name = "test_room" cameras = [plasma, launcher] control = control })
        room.root
        let events = T { name = "turret_damage_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "capture" { room.monitors[0].captured(0) }
            if event == "shield" { plasma.hit_hull(5.0) }
            if event == "light_hull" { plasma.hit_hull(7.0) }
            if event == "stun" { plasma.hit_hull(20.01) }
            if event == "break" { plasma.hit_hull(65.0) }
            if event == "switch" { control.select(0, 1) control.select(0, 0) }
        })
        "#,
        "examples/_subway_turret_damage_test.mms",
    ).unwrap();
    let named = |scene: &Universe, label: &str| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
    };
    let read = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<TextComponent>(
                named(scene, "test_room_monitor_0_no_signal").unwrap(),
            )
            .unwrap()
            .text
            .clone()
    };
    let mut uploader = Uploader::default();
    let mut tick = |scene: &mut Universe| {
        advance(scene, &clock);
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
    };
    let action = |scene: &mut Universe, name: &str| {
        scene.command_queue.push_event(
            named(scene, "turret_damage_events").unwrap(),
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
    };
    tick(&mut scene);
    let health_bar = named(&scene, "test_plasma_health_bar").unwrap();
    let shield = named(&scene, "test_plasma_shield").unwrap();
    assert!(scene.world.render_hidden_under(health_bar));
    assert!(scene.world.render_hidden_under(shield));
    action(&mut scene, "capture");
    tick(&mut scene);
    assert_eq!(read(&scene), "");
    action(&mut scene, "shield");
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert_eq!(read(&scene), "", "shield absorbs five world damage");
    assert!(scene.world.render_hidden_under(health_bar));
    assert!(!scene.world.render_hidden_under(shield));
    action(&mut scene, "stun");
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert_eq!(read(&scene), "NO SIGNAL");
    assert!(!scene.world.render_hidden_under(health_bar));
    assert!(named(&scene, "test_plasma_hull_hitbox").is_some());
    for _ in 0..65 {
        advance(&mut scene, &clock);
    }
    action(&mut scene, "capture");
    tick(&mut scene);
    assert_eq!(read(&scene), "", "stunned turret can recover");
    action(&mut scene, "light_hull");
    for _ in 0..3 { tick(&mut scene); }
    assert!(!scene.world.render_hidden_under(health_bar));
    for _ in 0..9 { scene.update(0.5, &Default::default()); }
    assert!(!scene.world.render_hidden_under(health_bar));
    scene.update(0.6, &Default::default());
    assert!(scene.world.render_hidden_under(health_bar));
    action(&mut scene, "break");
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert!(named(&scene, "test_plasma_hull_hitbox").is_none());
    action(&mut scene, "switch");
    action(&mut scene, "capture");
    tick(&mut scene);
    assert_eq!(
        read(&scene),
        "NO SIGNAL",
        "old frame cannot revive a dead feed"
    );

    let ammo = named(&scene, "test_rocket_ammo_box").unwrap();
    let position = TransformSystem::world_position(&scene.world, ammo).unwrap();
    for amount in [107.0, 1.5] {
        scene.world.add_component(DamageComponent {
            position,
            radius: 0.05,
            amount,
            blast: None,
            dent: None,
            ragdoll_push: None,
            carve: None,
        });
        for _ in 0..3 {
            tick(&mut scene);
        }
        assert_eq!(
            named(&scene, "test_rocket_hull_hitbox").is_some(),
            amount > 100.0
        );
    }
    assert!(named(&scene, "test_rocket_ammo_box").is_none());
}

#[test]
fn subway_monitor_static_appears_only_when_a_destroyed_feed_is_selected() {
    use super::rocket_motion_tests::{TestClock, advance};
    use crate::engine::Universe;
    use crate::engine::ecs::{EventSignal, SignalEmitter};

    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(
        r#"
        import { lcd_computer_monitor } from "../assets/components/control_room/lcd_computer_monitor.mms"
        import { monitor_static_material } from "../assets/components/materials/monitor_static.mms"
        let first = C3D.capture_target(16, 16) {}
        let second = C3D.capture_target(16, 16) {}
        T { first second }
        let monitor = lcd_computer_monitor([{ feed = first label = "East" }, { feed = second label = "West" }], {
            name = "test_monitor" static_material = monitor_static_material()
        })
        monitor.root
        let events = T { name = "test_monitor_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "stun" { monitor.set_feed_status(1, true, false) monitor.show(1) }
            if event == "dead" { monitor.show(0) monitor.set_feed_status(1, true, true) }
            if event == "select" { monitor.show(1) }
        })
        "#,
        "examples/_subway_monitor_static_test.mms",
    ).unwrap();
    let named = |label: &str| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
            .unwrap()
    };
    let layer = named("test_monitor_static");
    let events = named("test_monitor_events");
    let clock = TestClock::default();
    assert!(scene.world.render_hidden_under(layer));
    for (name, hidden) in [("stun", true), ("dead", true), ("select", false)] {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
        advance(&mut scene, &clock);
        assert_eq!(scene.world.render_hidden_under(layer), hidden, "{name}");
    }
}

#[test]
fn subway_ammo_slots_refill_five_minutes_after_consumption() {
    use super::rocket_motion_tests::{TestClock, advance};
    use crate::engine::Universe;
    use crate::engine::ecs::system::TransformSystem;
    use crate::engine::ecs::{EventSignal, SignalEmitter};

    let clock = std::sync::Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene.load_mms_source_at_path(
        r##"
        import { sta_ammo_cabinet } from "../assets/components/sta_ammo_cabinet.mms"
        import { ammo_restock_slot } from "../assets/components/weapons/weapon_restock.mms"
        import { bullet_magazine } from "../assets/components/weapons/bullet_magazine.mms"
        import { plasma_rifle_ammo } from "../assets/components/weapons/plasma_rifle_ammo.mms"
        Clock.bpm(120)
        let cabinet = sta_ammo_cabinet("test_cabinet", { shelves = 1 fast = true restock_seconds = 300.0 })
        cabinet
        let magazine_slot = ammo_restock_slot("test_magazine", 300.0, 2.0, bullet_magazine)
        let cell_slot = ammo_restock_slot("test_cell", 300.0, 2.0, plasma_rifle_ammo)
        magazine_slot
        cell_slot
        let events = T { name = "test_ammo_events" }
        events
        on(events, "DataEvent", fn(event) {
            let magazine = magazine_slot.query("#test_magazine")
            let cell = cell_slot.query("#test_cell")
            let round = cabinet.query("#test_cabinet_round_0_0")
            if magazine.claim_magazine() { magazine.remove_subtree() }
            if cell.claim_magazine() { cell.remove_subtree() }
            if round.claim_sta_round() { round.detach() round.set_translation([1.0, 1.0, 1.0], "world") }
        })
        "##,
        "examples/_subway_ammo_restock_test.mms",
    ).unwrap();
    let named = |scene: &Universe, label: &str| {
        scene
            .world
            .all_components()
            .find(|&id| scene.world.component_label(id) == Some(label))
    };
    let original = named(&scene, "test_cabinet_round_0_0").unwrap();
    let home = TransformSystem::world_position(&scene.world, original).unwrap();
    let magazines = ["test_magazine", "test_cell"];
    for label in magazines {
        assert!(named(&scene, label).is_some());
    }
    scene.command_queue.push_event(
        named(&scene, "test_ammo_events").unwrap(),
        EventSignal::DataEvent {
            name: "use".into(),
            payload: None,
        },
    );
    for _ in 0..3 {
        advance(&mut scene, &clock);
    }
    for label in magazines {
        assert!(named(&scene, label).is_none());
    }
    clock.advance_frames(299 * 120);
    for _ in 0..3 {
        advance(&mut scene, &clock);
    }
    for label in [
        "test_magazine_restock_1",
        "test_cell_restock_1",
        "test_cabinet_round_0_0_restock_1",
    ] {
        assert!(named(&scene, label).is_none(), "{label} restocked early");
    }
    clock.advance_frames(2 * 120);
    for _ in 0..5 {
        advance(&mut scene, &clock);
    }
    for label in ["test_magazine_restock_1", "test_cell_restock_1"] {
        assert!(named(&scene, label).is_some(), "{label} did not restock");
    }
    let replacement = named(&scene, "test_cabinet_round_0_0_restock_1").unwrap();
    assert_eq!(
        TransformSystem::world_position(&scene.world, replacement).unwrap(),
        home
    );
    assert_ne!(replacement, original);
    assert!(named(&scene, "test_cabinet_round_0_1_restock_1").is_none());
}
