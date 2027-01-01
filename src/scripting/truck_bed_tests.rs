//! Items released over the pickup bed attach to it and ride the truck.
use super::rocket_motion_tests::Uploader;
use crate::engine::Universe;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformSpace;

fn scene(source: &str) -> Universe {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(source, "examples/_truck_bed_test.mms")
        .unwrap();
    step(&mut scene);
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        &mut Uploader::default(),
        &mut scene.command_queue,
    );
    step(&mut scene);
    scene
}

fn step(scene: &mut Universe) {
    scene.update(0.0, &Default::default());
}

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn position(scene: &Universe, id: ComponentId) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, id).unwrap()
}

fn move_to(scene: &mut Universe, id: ComponentId, translation: [f32; 3]) {
    let mut value = TransformSystem::world_trs(&scene.world, id).unwrap();
    value.translation = translation;
    scene.command_queue.push_intent_now(
        id,
        IntentValue::SetTransformTrs {
            component_id: id,
            space: TransformSpace::World,
            value,
        },
    );
    step(scene);
}

fn grab(scene: &mut Universe, target: ComponentId) {
    let pointer = named(scene, "test_pointer");
    let renderable = scene.world.find_component(target, "renderable").unwrap();
    scene.command_queue.push_event(
        renderable,
        EventSignal::GrabStart {
            pointer,
            target,
            renderable,
            raycaster: pointer,
            ray_origin_world: [0.0, 0.0, 2.0],
            ray_dir_world: [0.0, 0.0, -1.0],
        },
    );
    step(scene);
    assert_eq!(scene.world.parent_of(target), Some(named(scene, "hand")));
}

fn release(scene: &mut Universe, target: ComponentId) {
    let pointer = named(scene, "test_pointer");
    scene
        .command_queue
        .push_event(target, EventSignal::GrabEnd { pointer, target });
    step(scene);
    step(scene);
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-4)
}

#[test]
fn items_released_over_the_bed_stay_put_and_ride_the_truck() {
    let mut scene = scene(
        r#"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        T.position(10, 0, 0) { name = "truck_place" pickup_truck(null, null, false) }
        T { name = "hand" Pointer { name = "test_pointer" } }
        T.position(3, 1, 0) { name = "gun" Grabbable {} R.cube() }
        T.position(3, 1, 0) { name = "ammo" Grabbable {} R.cube() }
        T.position(3, 1, 0) { name = "spare" Grabbable {} R.cube() }
    "#,
    );
    let bed = named(&scene, "pickup_bed_cargo_zone");
    let center = position(&scene, named(&scene, "pickup_bed_cargo_frame"));
    let mut placed = Vec::new();
    // No item limit: every release over the bed attaches.
    for (name, offset) in [
        ("gun", [0.3, 0.0, 0.2]),
        ("ammo", [-0.3, 0.1, -0.4]),
        ("spare", [0.0, -0.2, 0.6]),
    ] {
        let item = named(&scene, name);
        let target = std::array::from_fn(|i| center[i] + offset[i]);
        grab(&mut scene, item);
        move_to(&mut scene, item, target);
        release(&mut scene, item);
        assert_eq!(scene.world.parent_of(item), Some(bed), "{name} attaches to the bed");
        assert!(near(position(&scene, item), target), "{name} stays where it was released");
        placed.push((item, target));
    }

    let place = named(&scene, "truck_place");
    move_to(&mut scene, place, [15.0, 0.0, -2.0]);
    for (item, target) in &placed {
        let expected = [target[0] + 5.0, target[1], target[2] - 2.0];
        assert!(near(position(&scene, *item), expected), "items ride the truck");
    }

    // Taking an item out and releasing it in the open leaves the bed.
    let (gun, _) = placed[0];
    grab(&mut scene, gun);
    move_to(&mut scene, gun, [3.0, 1.0, 0.0]);
    release(&mut scene, gun);
    assert_eq!(scene.world.parent_of(gun), None);
    assert!(near(position(&scene, gun), [3.0, 1.0, 0.0]));
}

/// Seat, dash and floor alike.
#[test]
fn items_released_in_the_cab_ride_the_truck() {
    let mut scene = scene(
        r#"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        T.position(10, 0, 0) { name = "truck_place" pickup_truck(null, null, false) }
        T { name = "hand" Pointer { name = "test_pointer" } }
        T.position(3, 1, 0) { name = "item" Grabbable {} R.cube() }
    "#,
    );
    let cab = named(&scene, "pickup_cab_cargo_zone");
    let item = named(&scene, "item");
    let model = TransformSystem::world_model(&scene.world, chassis_frame(&scene)).unwrap();
    for spot in [[0.41, 1.05, 0.13], [0.41, 1.55, -0.55], [0.0, 0.55, -0.3]] {
        let p = crate::utils::math::mat4_mul_vec4(model, [spot[0], spot[1], spot[2], 1.0]);
        let target = [p[0], p[1], p[2]];
        grab(&mut scene, item);
        move_to(&mut scene, item, target);
        release(&mut scene, item);
        assert_eq!(scene.world.parent_of(item), Some(cab), "let go at {spot:?}");
        assert!(near(position(&scene, item), target));
    }
}

fn chassis_frame(scene: &Universe) -> ComponentId {
    named(scene, "pickup_chassis_frame")
}

fn zone_holds(scene: &Universe, zone: &str, point: [f32; 3]) -> bool {
    use crate::engine::ecs::system::{ZoneRelation, classify_zone_point};
    matches!(
        classify_zone_point(&scene.world, named(scene, zone), point),
        Ok(ZoneRelation::Inside | ZoneRelation::Boundary)
    )
}

#[test]
fn driver_and_passenger_seats_share_the_truck_grip_and_the_bed_is_a_deck() {
    use crate::engine::ecs::component::MountableComponent;
    let scene = scene(
        r#"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        T { name = "truck_place" pickup_truck(null, null, false) }
    "#,
    );
    // Both grip seats live on the truck root, so a grip anywhere on the
    // truck reaches them and the rider's entry zone picks one.
    let truck = named(&scene, "pickup_truck");
    let seats = scene
        .world
        .children_of(truck)
        .iter()
        .filter(|&&child| {
            scene
                .world
                .get_component_by_id_as::<MountableComponent>(child)
                .is_some_and(|m| m.enabled && m.on_grip)
        })
        .count();
    assert_eq!(seats, 2, "driver and passenger");
    // The bed is a carry deck on the truck root whose deck frame and
    // collision context follow the chassis; passthrough skips the whole truck.
    let deck = named(&scene, "pickup_bed_mountable");
    assert_eq!(scene.world.parent_of(deck), Some(truck));
    let deck_settings = scene
        .world
        .get_component_by_id_as::<MountableComponent>(deck)
        .unwrap();
    assert!(deck_settings.carry && !deck_settings.on_grip && deck_settings.context.is_some());
    let context = named(&scene, "pickup_bed_context");
    assert_eq!(scene.world.parent_of(context), Some(chassis_frame(&scene)));
    assert!(
        scene
            .world
            .get_component_by_id_as::<crate::engine::ecs::component::CollisionContextComponent>(
                context
            )
            .unwrap()
            .exclude
            .is_some()
    );
    assert!(deck_settings.mount_anchor.is_some());
    let chassis = named(&scene, "pickup_chassis_frame");
    let model = TransformSystem::world_model(&scene.world, chassis).unwrap();
    let at = |p: [f32; 3]| {
        let w = crate::utils::math::mat4_mul_vec4(model, [p[0], p[1], p[2], 1.0]);
        [w[0], w[1], w[2]]
    };
    let zones = ["pickup_entry_zone", "pickup_passenger_entry_zone", "pickup_bed_entry_zone"];
    // Heads beside each door, standing in the bed, at a bed wall and
    // behind the tailgate, all in chassis space.
    for (point, expected) in [
        ([-1.2, 1.7, -0.25], "pickup_entry_zone"),
        ([1.2, 1.7, -0.25], "pickup_passenger_entry_zone"),
        ([0.0, 2.3, 1.7], "pickup_bed_entry_zone"),
        ([1.05, 1.7, 1.7], "pickup_bed_entry_zone"),
        ([-1.05, 1.7, 2.2], "pickup_bed_entry_zone"),
        ([0.0, 1.7, 2.85], "pickup_bed_entry_zone"),
    ] {
        let holders: Vec<&str> = zones
            .iter()
            .copied()
            .filter(|zone| zone_holds(&scene, zone, at(point)))
            .collect();
        assert_eq!(holders, vec![expected], "head at {point:?}");
    }
    // The cab interior and the hood belong to no seat.
    for point in [[0.0, 1.7, -0.25], [0.0, 1.5, -1.6]] {
        assert!(
            zones.iter().all(|zone| !zone_holds(&scene, zone, at(point))),
            "{point:?}"
        );
    }
}

#[test]
fn cab_doors_hang_on_grabbable_hinges_and_keep_their_colliders() {
    use crate::engine::ecs::component::{
        CollidableComponent, GrabbableComponent, TransformOperatorComponent,
    };
    let scene = scene(
        r#"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        T { name = "truck_place" pickup_truck(null, null, false) }
    "#,
    );
    let world = &scene.world;
    for name in ["door_left", "door_right"] {
        let door = named(&scene, name);
        let hinge = world.parent_of(door).expect("door has a parent");
        assert!(
            world
                .get_component_by_id_as::<TransformOperatorComponent>(hinge)
                .and_then(|operator| operator.hinge_settings())
                .is_some(),
            "{name} hangs directly under a hinge"
        );
        assert!(
            world
                .children_of(door)
                .iter()
                .any(|&child| world.get_component_by_id_as::<GrabbableComponent>(child).is_some()),
            "{name} is grabbable"
        );
        let panel = world.find_component(door, "renderable").unwrap();
        assert!(
            world
                .children_of(panel)
                .iter()
                .any(|&child| world.get_component_by_id_as::<CollidableComponent>(child).is_some()),
            "{name} keeps its panel collider"
        );
    }
}

#[test]
fn engine_damage_smokes_then_wrecks_the_truck_and_stops_its_drive() {
    use crate::engine::ecs::component::IntegrityComponent;
    let mut scene = scene(
        r##"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        let motion = pickup_truck(null, null, false, null)
        T { name = "truck_place" motion }
        let truck = motion.query("#pickup_truck")
        let events = T { name = "damage_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            let p = query("#pickup_engine").world_trs().translation
            if event == "Hit" { Damage.at(p[0], p[1], p[2], 0.3, 35.0) }
            if event == "Drive" { truck.set_control_input({ throttle = 1.0 }) }
        })
    "##,
    );
    let engine = named(&scene, "pickup_engine_integrity");
    let hit = |scene: &mut Universe| {
        scene.command_queue.push_event(
            named(scene, "damage_test_events"),
            EventSignal::DataEvent {
                name: "Hit".into(),
                payload: None,
            },
        );
        step(scene);
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut Uploader::default(),
            &mut scene.command_queue,
        );
        step(scene);
    };
    let fraction = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<IntegrityComponent>(engine)
            .unwrap()
            .fraction()
    };
    // A hit creates no Damage component and lowers the engine's integrity.
    hit(&mut scene);
    assert_eq!(scene.world.damage_ids().count(), 0);
    // Already burning, so a little lower by the end of the step.
    assert!((fraction(&scene) - (13.0 / 48.0)).abs() < 0.01);
    assert!(has(&scene, "pickup_engine_smoke_pool"), "the engine smokes past half");

    // The next hit wrecks it: the truck's own input leaves only the brake.
    hit(&mut scene);
    assert_eq!(fraction(&scene), 0.0);
    scene.command_queue.push_event(
        named(&scene, "damage_test_events"),
        EventSignal::DataEvent {
            name: "Drive".into(),
            payload: None,
        },
    );
    step(&mut scene);
    let drive = scene
        .world
        .get_component_by_id_as::<crate::engine::ecs::component::AccelerationComponent>(named(
            &scene,
            "pickup_drive_acceleration",
        ))
        .unwrap();
    let state = drive.drive.as_ref().unwrap();
    assert!(state.throttle == 0.0 && state.braking, "a wrecked truck only brakes");
}

fn has(scene: &Universe, name: &str) -> bool {
    scene
        .world
        .all_components()
        .any(|id| scene.world.component_label(id) == Some(name))
}

#[test]
fn the_hud_shows_only_while_on_and_occupied() {
    use crate::engine::ecs::component::{TextComponent, TransformComponent};
    use crate::engine::ecs::system::BvhSystem;

    let mut scene = scene(
        r##"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        let vehicle = pickup_truck(null, null, false)
        T { vehicle }
        let control = T { name = "control" }
        on(control, "DataEvent", fn(event) {
            let truck = vehicle.query("#pickup_truck")
            if event == "On" { truck.set_powered(true) }
            if event == "Off" { truck.set_powered(false) }
            if event == "Board" { truck.claim_script_driver() }
            if event == "Leave" { truck.release_script_driver() }
            if event == "Push" { vehicle.translate_world([10.0, 0.0, 0.0]) }
        })
    "##,
    );
    let send = |scene: &mut Universe, name: &str| {
        let control = named(scene, "control");
        scene.command_queue.push_event(
            control,
            EventSignal::DataEvent { name: name.into(), payload: None },
        );
        step(scene);
        step(scene);
    };
    let check = |scene: &Universe, shown: bool, when: &str| {
        for part in ["pickup_speedometer", "truck_damage_readout", "pickup_hydraulics_panel"] {
            let hidden = scene.world.render_hidden_under(named(scene, part));
            assert_eq!(!hidden, shown, "{part} {when}");
        }
        for (button, clickable) in [("pickup_hydraulics_raise", shown), ("pickup_power_button", true)] {
            let face = scene
                .world
                .find_component(named(scene, button), "renderable")
                .unwrap();
            assert_eq!(
                BvhSystem::renderable_is_raycastable(&scene.world, face),
                clickable,
                "{button} {when}"
            );
        }
        let power = named(scene, "pickup_power_button");
        assert!(!scene.world.render_hidden_under(power), "power button {when}");
    };
    check(&scene, false, "off and empty");
    send(&mut scene, "On");
    check(&scene, false, "on and empty");
    send(&mut scene, "Board");
    check(&scene, true, "on and occupied");

    let readout = |scene: &Universe| {
        let id = named(scene, "pickup_speedometer_readout");
        let text = scene.world.get_component_by_id_as::<TextComponent>(id).unwrap();
        text.text.parse::<f32>().unwrap()
    };
    let pointer = |scene: &Universe| {
        let id = named(scene, "pickup_speedometer_pointer");
        let pointer = scene.world.get_component_by_id_as::<TransformComponent>(id).unwrap();
        pointer.rotation_quat_xyzw()
    };
    assert_eq!(readout(&scene), 0.0);
    let resting = pointer(&scene);
    send(&mut scene, "Push");
    for _ in 0..12 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    assert!(readout(&scene) > 0.0, "the number follows the truck's speed");
    assert_ne!(pointer(&scene), resting, "so does the pointer");

    send(&mut scene, "Off");
    check(&scene, false, "off and occupied");
    send(&mut scene, "On");
    check(&scene, true, "on again");
    send(&mut scene, "Leave");
    check(&scene, false, "on and left");
}
