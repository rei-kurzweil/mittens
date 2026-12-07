//! The attack drone (vehicles/small_truck.mms) drives on a static floor:
//! it settles grounded, full throttle takes it forward (-Z) and steering
//! turns it. Separates the drive itself from the security room's input path.
use super::rocket_motion_tests::{TestClock, advance};
use crate::engine::Universe;
use crate::engine::ecs::component::VelocityComponent;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use std::sync::Arc;

fn named(scene: &Universe, label: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

fn position(scene: &Universe) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, named(scene, "drive_test_truck_body")).unwrap()
}

fn event(scene: &mut Universe, name: &str) {
    scene.command_queue.push_event(
        named(scene, "drive_test_events"),
        EventSignal::DataEvent { name: name.into(), payload: None },
    );
}

fn step(scene: &mut Universe, clock: &TestClock, frames: usize) {
    for _ in 0..frames {
        advance(scene, clock);
    }
}

#[test]
fn the_attack_drone_drives_forward_and_turns_on_a_floor() {
    let source = r#"
        import { small_truck } from "../assets/components/vehicles/small_truck.mms"
        T.position(0.0, -0.5, 0.0).scale(60.0, 1.0, 60.0) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        let truck = small_truck({ name = "drive_test_truck" position = [0.0, 0.05, 0.0] })
        truck.root
        let events = T { name = "drive_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Go" { truck.set_control_input({ throttle = 1.0 steering = 0.0 brake = false }) }
            if event == "Turn" { truck.set_control_input({ throttle = 1.0 steering = 1.0 brake = false }) }
            if event == "Stop" { truck.set_control_input({ throttle = 0.0 steering = 0.0 brake = true }) }
        })
    "#;
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(source, "examples/_small_truck_drive_test.mms")
        .unwrap();

    // Settles on the floor, grounded.
    step(&mut scene, &clock, 120);
    let velocity = named(&scene, "drive_test_truck_velocity");
    let grounded = scene
        .world
        .get_component_by_id_as::<VelocityComponent>(velocity)
        .unwrap()
        .grounded;
    let rest = position(&scene);
    assert!(grounded, "the drone rests grounded on the floor: {rest:?}");
    assert!(rest[1].abs() < 0.1, "resting on the floor: {rest:?}");

    // Two seconds at full throttle: forward (-Z), near its 3 m/s top speed.
    event(&mut scene, "Go");
    step(&mut scene, &clock, 240);
    let driven = position(&scene);
    assert!(driven[2] < rest[2] - 3.0, "drove forward: {rest:?} -> {driven:?}");
    assert!((driven[0] - rest[0]).abs() < 0.5, "straight ahead: {driven:?}");

    // Full right steering for a second turns it off its line.
    event(&mut scene, "Turn");
    step(&mut scene, &clock, 120);
    let turned = position(&scene);
    assert!((turned[0] - driven[0]).abs() > 0.3, "steered: {driven:?} -> {turned:?}");

    // Braking stops it.
    event(&mut scene, "Stop");
    step(&mut scene, &clock, 120);
    let stopped = position(&scene);
    step(&mut scene, &clock, 60);
    let still = position(&scene);
    let moved = ((still[0] - stopped[0]).powi(2) + (still[2] - stopped[2]).powi(2)).sqrt();
    assert!(moved < 0.05, "braked to a stop: {stopped:?} -> {still:?}");
}
