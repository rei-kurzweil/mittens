use crate::engine::ecs::World;
use crate::engine::ecs::component::DamageComponent;

#[test]
fn subway_train_sections_lose_collision_and_keep_the_opaque_batch() {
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
    let window = |world: &World| raycast(world, [2.0, 2.275, 6.55], [-1., 0., 0.], 0.8);
    let wall = |world: &World| raycast(world, [2.0, 1.45, 0.0], [-1., 0., 0.], 0.8);
    let roof = |world: &World| raycast(world, [0., 4., 1.25], [0., -1., 0.], 0.8);
    assert!(window(&scene.world).is_some());
    assert!(wall(&scene.world).is_some());
    assert!(roof(&scene.world).is_some());

    for (position, amount) in [
        ([1.46, 2.275, 6.55], 3.0),
        ([1.46, 1.45, 0.0], 3.0),
        ([0., 3.475, 1.25], 6.0),
    ] {
        scene.world.add_component(DamageComponent {
            position,
            radius: 0.12,
            amount,
            blast: None,
            dent: None,
        });
    }
    let intact_count = scene.visuals.instance_count();
    tick(&mut scene);
    assert!(window(&scene.world).is_none());
    assert!(wall(&scene.world).is_some());
    assert!(roof(&scene.world).is_none());
    assert_eq!(scene.visuals.instance_count(), intact_count - 1);
    let updated_batch = scene.visuals.instance_handle_for_component(shell).unwrap();
    assert_ne!(updated_batch, original_batch);

    scene.world.add_component(DamageComponent {
        position: [1.46, 1.45, 0.0],
        radius: 0.12,
        amount: 3.0,
        blast: None,
        dent: None,
    });
    tick(&mut scene);
    assert!(wall(&scene.world).is_none());
    assert!(scene.visuals.instance_handle_for_component(shell).is_some());
    assert_eq!(scene.visuals.instance_count(), intact_count - 1);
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
    for _ in 0..24 * 120 {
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
            import { practice_target } from "../assets/components/target_practice.mms"
            import { mitten_antagonist } from "../assets/components/characters/target_combat.mms"
            Clock.bpm(120)
            let aim = T.position(0.0, 2.7, 10.0) { name = "raider_test_target" }
            aim
            let muzzle_report = T { name = "raider_airborne_shot" }
            muzzle_report
            let raider = practice_target({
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
}
