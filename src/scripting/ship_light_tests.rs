//! `ship_light.mms`: power, flash, and a TubeLight blinking along with it.
use super::rocket_motion_tests::{TestClock, advance as advance_clock};
use crate::engine::Universe;
use crate::engine::ecs::component::{
    AnimationComponent, AnimationState, PointLightComponent, TubeLightComponent,
};
use crate::engine::ecs::{ComponentId, EventSignal, KeyboardEvent, SignalEmitter, World};
use std::sync::Arc;

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn release(scene: &mut Universe, code: &str) {
    scene.command_queue.push_event(
        ComponentId::default(),
        EventSignal::KeyUp(KeyboardEvent {
            code: Some(code.into()),
            key: String::new(),
        }),
    );
}

#[test]
fn a_ship_light_blinks_only_while_powered_and_a_tube_blinks_with_it() {
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(
            r#"
            import { ship_light, flash_light } from "../assets/components/ship_light.mms"
            Clock.bpm(120.0)
            let light = ship_light({ name = "warning", intensity = 2.0, distance = 3.0 })
            light
            let tube = TubeLight.intensity(0.0).distance(1.0).length(4.0) { name = "tube" }
            T { tube }
            on_global("KeyUp", fn(event) {
                if event.code == "KeyA" { light.flash(true) }
                if event.code == "KeyB" { light.power(true) }
                if event.code == "KeyC" { light.flash(false) }
                if event.code == "KeyD" { light.power(false) }
                if event.code == "KeyE" { flash_light(tube, [0.5, 1.0], [2.0, 4.0]) }
            })
            "#,
            "examples/_ship_light_test.mms",
        )
        .unwrap();
    // The dimmest and brightest (intensity, distance) over `frames`.
    let run = |scene: &mut Universe, frames: usize, tube: bool| {
        let id = named(scene, if tube { "tube" } else { "warning_point" });
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for _ in 0..frames {
            advance_clock(scene, &clock);
            let now = if tube {
                let light = scene
                    .world
                    .get_component_by_id_as::<TubeLightComponent>(id)
                    .unwrap();
                [light.intensity, light.distance]
            } else {
                let light = scene
                    .world
                    .get_component_by_id_as::<PointLightComponent>(id)
                    .unwrap();
                [light.intensity, light.distance]
            };
            for i in 0..2 {
                low[i] = low[i].min(now[i]);
                high[i] = high[i].max(now[i]);
            }
        }
        (low, high)
    };
    let close = |a: f32, b: f32| (a - b).abs() < 1e-4;

    // Flashing but off: dark.
    release(&mut scene, "KeyA");
    let (_, high) = run(&mut scene, 200, false);
    assert!(close(high[0], 0.0), "{high:?}");

    // On: one blink is 180 frames at 120 a second.
    release(&mut scene, "KeyB");
    run(&mut scene, 10, false);
    let (low, high) = run(&mut scene, 400, false);
    assert!(close(low[0], 0.0) && close(high[0], 2.0), "{low:?} {high:?}");
    assert!(close(low[1], 1.2) && close(high[1], 3.0), "{low:?} {high:?}");

    // Steady.
    release(&mut scene, "KeyC");
    run(&mut scene, 10, false);
    let (low, high) = run(&mut scene, 200, false);
    assert!(close(low[0], 2.0) && close(high[0], 2.0), "{low:?} {high:?}");
    let clip = named(&scene, "ship_light_blink");
    let state = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<AnimationComponent>(clip)
            .unwrap()
            .state
    };
    assert_eq!(state(&scene), AnimationState::Paused);

    release(&mut scene, "KeyD");
    run(&mut scene, 10, false);
    let (_, high) = run(&mut scene, 10, false);
    assert!(close(high[0], 0.0), "{high:?}");

    // A tube on its own starts the blinking again.
    release(&mut scene, "KeyE");
    run(&mut scene, 10, true);
    let (low, high) = run(&mut scene, 400, true);
    assert!(close(low[0], 0.5) && close(high[0], 2.0), "{low:?} {high:?}");
    assert!(close(low[1], 1.0) && close(high[1], 4.0), "{low:?} {high:?}");
    assert_eq!(state(&scene), AnimationState::Looping);
}
