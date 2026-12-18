use super::display_car_tests::wait_for_material_compilation;
use super::rocket_motion_tests::{TestClock, Uploader, advance};
use crate::engine::{
    Universe,
    ecs::{
        ComponentId, EventSignal, SignalEmitter, World,
        component::{ColorComponent, TransformComponent, TransformOperatorComponent},
        system::TransformSystem,
    },
};
use std::collections::HashSet;
use std::sync::Arc;

fn find(scene: &Universe, name: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
}

fn fixture(source: &str) -> (Universe, Arc<TestClock>, Uploader) {
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(source, "examples/_raider_rocket_test.mms")
        .unwrap();
    (scene, clock, Uploader::default())
}

fn prepare(scene: &mut Universe, uploader: &mut Uploader) {
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        uploader,
        &mut scene.command_queue,
    );
}

#[test]
fn rocket_heat_bar_fills_then_flashes_for_two_seconds() {
    let (mut scene, clock, mut uploader) = fixture(
        r#"
        import { rocket_heat, rocket_heat_bar, ROCKET_HEAT_SECONDS } from "../assets/components/characters/rocket_heat.mms"
        let heat = rocket_heat()
        let bar = rocket_heat_bar()
        bar
        bar.show(0.0, 0.0)
        let events = T { name = "heat_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Warm" { heat.step(true, ROCKET_HEAT_SECONDS * 0.25) }
            if event == "Overheat" { heat.step(true, ROCKET_HEAT_SECONDS * 0.75) }
            if event == "Flash" { heat.step(true, 0.25) }
            if event == "AlmostCool" { heat.step(true, 1.70) }
            if event == "Cool" { heat.step(true, 0.05) }
            bar.show(heat.level, heat.cooldown)
        })
        "#,
    );
    prepare(&mut scene, &mut uploader);
    wait_for_material_compilation(&scene.visuals);
    let events = find(&scene, "heat_test_events").unwrap();
    let fill = find(&scene, "rocket_heat_fill").unwrap();
    let warning = find(&scene, "rocket_heat_warning").unwrap();
    let send = |scene: &mut Universe, name: &str| {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
        advance(scene, &clock);
    };
    let color = |scene: &Universe, id| {
        let color = scene.world.find_component(id, "color").unwrap();
        scene
            .world
            .get_component_by_id_as::<ColorComponent>(color)
            .unwrap()
            .rgba
    };
    let width = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<TransformComponent>(fill)
            .unwrap()
            .transform
            .scale[0]
    };
    assert!(scene.world.render_hidden_under(fill));
    assert!(scene.world.render_hidden_under(warning));
    send(&mut scene, "Warm");
    assert!((width(&scene) - 2.4).abs() < 1e-5);
    assert_eq!(color(&scene, fill), [0.18, 0.55, 1.0, 1.0]);
    send(&mut scene, "Overheat");
    assert!(!scene.world.render_hidden_under(warning));
    assert!((width(&scene) - 4.8).abs() < 1e-5);
    assert_eq!(color(&scene, fill), [0.06, 0.17, 0.49, 1.0]);
    assert_eq!(color(&scene, warning), [1.0, 0.12, 0.16, 1.0]);
    send(&mut scene, "Flash");
    assert_eq!(color(&scene, warning), [0.36, 0.025, 0.04, 1.0]);
    send(&mut scene, "AlmostCool");
    assert!(!scene.world.render_hidden_under(warning));
    send(&mut scene, "Cool");
    assert!(scene.world.render_hidden_under(warning));
    assert!(scene.world.render_hidden_under(fill));
}

#[test]
fn rocket_cart_wheels_roll_only_on_ground() {
    let (mut scene, clock, mut uploader) = fixture(
        r#"
        import { rocket_cart } from "../assets/components/vehicles/rocket_cart.mms"
        T.position(0.0, -0.5, 0.0) { Zone.cube([10.0, 0.5, 10.0]) { Collidable.static() } }
        let cart = rocket_cart("test_rocket_cart", 0)
        cart.root
        let events = T { name = "cart_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Pull" { cart.follow([0.0, 0.91, 4.0], 0.2, cart.root) }
            if event == "Lift" { cart.root.update_transform([0.0, 2.0, 1.0]) }
            if event == "Air" { cart.follow([0.0, 2.91, 4.0], 0.2, cart.root) }
        })
        "#,
    );
    prepare(&mut scene, &mut uploader);
    wait_for_material_compilation(&scene.visuals);
    let events = find(&scene, "cart_test_events").unwrap();
    let wheels = [
        find(&scene, "test_rocket_cart_wheel_-1").unwrap(),
        find(&scene, "test_rocket_cart_wheel_1").unwrap(),
    ];
    let send = |scene: &mut Universe, name: &str| {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
        advance(scene, &clock);
    };
    let rotations = |scene: &Universe| {
        wheels.map(|wheel| {
            scene
                .world
                .get_component_by_id_as::<TransformComponent>(wheel)
                .unwrap()
                .transform
                .rotation
        })
    };
    send(&mut scene, "Pull");
    send(&mut scene, "Pull");
    let rolling = rotations(&scene);
    let expected = (0.5_f32 / 0.19 / 2.0).sin();
    assert!((rolling[0][0] - expected).abs() < 1e-4);
    assert_eq!(rolling[0], rolling[1]);
    send(&mut scene, "Lift");
    send(&mut scene, "Air");
    assert_eq!(rotations(&scene), rolling);
}

#[test]
fn raider_rocket_supply_takes_restocked_rounds() {
    let (mut scene, clock, mut uploader) = fixture(
        r#"
        import { sta_ammo_cabinet } from "../assets/components/sta_ammo_cabinet.mms"
        import { mitten_rocket_supply } from "../assets/components/characters/mitten_leg_rockets.mms"
        import { mitten_route } from "../assets/components/characters/mitten_equipment.mms"
        Clock.bpm(120.0)
        let cabinet = sta_ammo_cabinet("test_cabinet", { shelves = 1 fast = true restock_seconds = 0.25 })
        cabinet
        let supply = mitten_rocket_supply([{ root = cabinet label = "test_cabinet" approach = [0.0, 0.0, 0.9] }],
            { plan = fn(here, goal) { return mitten_route(here, [goal]) } })
        let events = T { name = "rocket_stock_test" }
        let taken = T { name = "taken_rounds" }
        events
        taken
        on(events, "DataEvent", fn(event) {
            let here = [0.0, 0.0, 1.0]
            let next = supply.nearest(here)
            if !next { return }
            for round in supply.take(next.cabinet, 1) {
                round.claim_sta_round()
                taken.attach(round)
            }
        })
        "#,
    );
    let events = find(&scene, "rocket_stock_test").unwrap();
    let taken = find(&scene, "taken_rounds").unwrap();
    let take = |scene: &mut Universe| {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: "Take".into(),
                payload: None,
            },
        );
        advance(scene, &clock);
    };
    take(&mut scene);
    assert_eq!(scene.world.children_of(taken).len(), 1);
    for _ in 0..40 {
        advance(&mut scene, &clock);
        prepare(&mut scene, &mut uploader);
    }
    take(&mut scene);
    let refill = find(&scene, "test_cabinet_round_0_0_restock_1").unwrap();
    assert_eq!(scene.world.parent_of(refill), Some(taken));
    wait_for_material_compilation(&scene.visuals);
}

#[test]
fn raider_rocket_resupply_mounts_both_thigh_rounds() {
    let (mut scene, clock, mut uploader) = fixture(
        r#"
        import { npc_mitten } from "../assets/components/characters/npc_mitten/npc_mitten.mms"
        import { mitten_antagonist } from "../assets/components/characters/target_combat.mms"
        import { sta_ammo_cabinet } from "../assets/components/sta_ammo_cabinet.mms"
        import { mitten_rocket_supply } from "../assets/components/characters/mitten_leg_rockets.mms"
        import { mitten_route } from "../assets/components/characters/mitten_equipment.mms"
        Clock.bpm(120.0)
        XR.off()
        T.position(0.0, -0.5, 0.0) { Zone.cube([10.0, 0.5, 10.0]) { Collidable.static() } }
        let cabinet = sta_ammo_cabinet("test_supply", { shelves = 1 fast = true restock_seconds = 300.0 })
        cabinet
        let target = T.position(0.0, 1.55, -8.0) {}
        target
        let approach = [0.0, 0.0, 0.9]
        let plan = fn(here, goal) { return mitten_route(here, [goal]) }
        let supply = mitten_rocket_supply([{ root = cabinet label = "test_supply" approach = approach }], { plan = plan })
        let npc = npc_mitten({ prefix = "test_resupply" avatar = "mitten" use_xr = true use_desktop = false
            physics = true position = [0.0, 0.0, 2.2] yaw = 0.0 strafe = 0.0
            combat = mitten_antagonist player = target player_alive = fn() { return true }
            rocket_supply = supply resupply_before_combat = true
            patrol = { plan = plan hunt = plan points = [[0.0, 0.0, 2.2]] }
        })
        npc.root
        "#,
    );
    let has_both = |scene: &Universe| {
        ["equipment_left_thigh", "equipment_right_thigh"]
            .iter()
            .all(|name| {
                find(scene, name).is_some_and(|thigh| {
                    scene.world.children_of(thigh).iter().any(|&id| {
                        scene
                            .world
                            .component_label(id)
                            .is_some_and(|name| name.starts_with("test_supply_round_"))
                    })
                })
            })
    };
    for _ in 0..120 {
        clock.advance_frames(6);
        scene.update(0.05, &Default::default());
        prepare(&mut scene, &mut uploader);
        if has_both(&scene) {
            break;
        }
        std::thread::yield_now();
    }
    wait_for_material_compilation(&scene.visuals);
    assert!(
        has_both(&scene),
        "raider never moved stock onto both thighs"
    );
}

#[test]
fn raider_rocket_gunner_loads_a_cart_round() {
    let (mut scene, clock, mut uploader) = fixture(
        r#"
        import { npc_mitten } from "../assets/components/characters/npc_mitten/npc_mitten.mms"
        import { mitten_antagonist } from "../assets/components/characters/target_combat.mms"
        Clock.bpm(120.0)
        XR.off()
        T.position(0.0, -0.5, -4.0) { Zone.cube([12.0, 0.5, 25.0]) { Collidable.static() } }
        let target = T.position(0.0, 1.55, -11.0) { name = "test_gunner_target" }
        target
        let npc = npc_mitten({ prefix = "test_gunner" avatar = "mitten" use_xr = true use_desktop = false
            physics = true position = [0.0, 0.0, 0.0] yaw = 0.0 strafe = 0.0
            combat = mitten_antagonist player = target player_alive = fn() { return true }
            rocket_gunner = {}
        })
        npc.root
        "#,
    );
    let mut shots = HashSet::new();
    let mut opened = false;
    let mut loaded = false;
    for _ in 0..160 {
        clock.advance_frames(6);
        scene.update(0.05, &Default::default());
        prepare(&mut scene, &mut uploader);
        shots.extend(
            scene
                .world
                .all_components()
                .filter(|&id| scene.world.component_label(id) == Some("sta_rocket_flight")),
        );
        if let Some(hinge) = find(&scene, "test_gunner_rocket_gunner_sta_hinge")
            && let Some(operator) = scene
                .world
                .get_component_by_id_as::<TransformOperatorComponent>(hinge)
        {
            opened |= operator
                .hinge_settings()
                .is_some_and(|hinge| hinge.angle() > 0.8);
        }
        if let Some(chamber) = find(&scene, "test_gunner_rocket_gunner_sta_chamber")
            && let Some(round) = find(&scene, "test_gunner_rocket_gunner_cart_round_0")
        {
            loaded |= scene.world.parent_of(round) == Some(chamber);
        }
        if shots.len() >= 2 && opened && loaded {
            break;
        }
        std::thread::yield_now();
    }
    wait_for_material_compilation(&scene.visuals);
    assert!(opened, "gunner never opened the breech");
    assert!(loaded, "cart round never entered the chamber");
    assert!(
        shots.len() >= 2,
        "expected launch before and after the reload"
    );
    let cart = find(&scene, "test_gunner_rocket_gunner_cart").unwrap();
    assert!(TransformSystem::world_position(&scene.world, cart).is_some());
    assert!(
        scene
            .world
            .get_component_by_id_as::<TransformComponent>(cart)
            .is_some()
    );
}
