//! The NPC hand reach (held_item_equipping.mms) and mitten_antagonist's
//! full-auto strings.
use super::rocket_motion_tests::{TestClock, advance};
use crate::engine::Universe;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use std::sync::Arc;

fn named(scene: &Universe, name: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
}

fn labels_starting(scene: &Universe, prefix: &str) -> Vec<String> {
    scene
        .world
        .all_components()
        .filter_map(|id| scene.world.component_label(id))
        .filter(|label| label.starts_with(prefix))
        .map(str::to_string)
        .collect()
}

fn load(source: &str, name: &str) -> (Universe, Arc<TestClock>) {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(source, name).unwrap();
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    advance(&mut scene, &clock);
    (scene, clock)
}

fn signal(scene: &mut Universe, name: &str) {
    scene.command_queue.push_event(
        named(scene, "test_events").unwrap(),
        EventSignal::DataEvent { name: name.into(), payload: None },
    );
}

fn frames(scene: &mut Universe, clock: &TestClock, count: usize) {
    for _ in 0..count {
        advance(scene, clock);
    }
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn hand_reaches_the_hip_and_comes_back_where_it_started() {
    let (mut scene, clock) = load(
        r#"
        import { held_item_equipping } from "../assets/components/characters/held_item_equipping.mms"
        Clock.bpm(120.0)
        let reach = held_item_equipping({})
        reach.root
        let hand = T.position(0.2, 1.2, -0.4) { name = "test_hand" }
        hand
        let events = T { name = "test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event != "Reach" { return }
            let started = reach.reach(hand, [0.15, 0.8, 0.05], fn() { T { name = "at_hip" } }, fn() { T { name = "reach_done" } })
            if started { T { name = "reach_started" } }
            if reach.busy() && !reach.reach(hand, [0.0, 0.0, 0.0], null, null) { T { name = "second_refused" } }
        })
        "#,
        "examples/_held_item_equipping_test.mms",
    );
    let hand = named(&scene, "test_hand").unwrap();
    signal(&mut scene, "Reach");
    advance(&mut scene, &clock);
    assert!(named(&scene, "reach_started").is_some());
    assert!(named(&scene, "second_refused").is_some());
    let mut at_hip = None;
    for _ in 0..240 {
        advance(&mut scene, &clock);
        if at_hip.is_none() && named(&scene, "at_hip").is_some() {
            at_hip = TransformSystem::world_position(&scene.world, hand);
        }
        if named(&scene, "reach_done").is_some() {
            break;
        }
    }
    let at_hip = at_hip.expect("the hand never reached the hip");
    assert!(distance(at_hip, [0.15, 0.8, 0.05]) < 0.03, "at the hip: {at_hip:?}");
    assert!(named(&scene, "reach_done").is_some(), "the reach never finished");
    frames(&mut scene, &clock, 6);
    let back = TransformSystem::world_position(&scene.world, hand).unwrap();
    assert!(distance(back, [0.2, 1.2, -0.4]) < 0.03, "back: {back:?}");
}

#[test]
fn full_auto_npc_fires_strings_of_ten_four_and_six_with_pauses() {
    let (mut scene, clock) = load(
        r#"
        import { mitten_antagonist } from "../assets/components/characters/target_combat.mms"
        Clock.bpm(120.0)
        let log = { pulls = 0 releases = 0 mode = null }
        let gun = {
            fire_start = fn() { log.pulls = log.pulls + 1 return true }
            fire_end = fn() { log.releases = log.releases + 1 }
            set_mode = fn(mode) { log.mode = mode }
            full_auto = fn() { return true }
        }
        let combat = mitten_antagonist({ name = "auto_test" gun = gun aim = fn(step, dt) {}
            shot_lands = fn(pose) { return false } can_attack = fn() { return true } aiming = fn(active) {} })
        combat.root
        on_global("FrameTick", fn(event) { combat.advance(event.dt_sec) })
        combat.start()
        // [pulls, releases] expected at each check.
        let checks = { first = [1, 0] ten = [1, 1] paused = [1, 1] second = [2, 1] four = [2, 2] six = [3, 3] }
        let events = T { name = "test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Shot" { combat.shot(null, "auto") }
            let expected = checks[event]
            if expected != null && log.pulls == expected[0] && log.releases == expected[1] && log.mode == "auto" {
                T { name = event + "_ok" }
            }
        })
        "#,
        "examples/_full_auto_npc_test.mms",
    );
    let check = |scene: &mut Universe, clock: &TestClock, name: &str| {
        signal(scene, name);
        advance(scene, clock);
        assert!(named(scene, &format!("{name}_ok")).is_some(), "{name}: {:?}", labels_starting(scene, name));
    };
    let shots = |scene: &mut Universe, clock: &TestClock, count: usize| {
        for _ in 0..count {
            signal(scene, "Shot");
            advance(scene, clock);
        }
    };
    // The opening wait (1.6 s), then the trigger is held for the first string.
    frames(&mut scene, &clock, 200);
    check(&mut scene, &clock, "first");
    shots(&mut scene, &clock, 10);
    check(&mut scene, &clock, "ten");
    // A 1.5 s pause before the next string.
    frames(&mut scene, &clock, 150);
    check(&mut scene, &clock, "paused");
    frames(&mut scene, &clock, 40);
    check(&mut scene, &clock, "second");
    shots(&mut scene, &clock, 4);
    check(&mut scene, &clock, "four");
    // 1 s, then six shots.
    frames(&mut scene, &clock, 130);
    shots(&mut scene, &clock, 6);
    check(&mut scene, &clock, "six");
}
