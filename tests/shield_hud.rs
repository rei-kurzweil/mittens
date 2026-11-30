use mittens_engine::engine::{
    Universe,
    ecs::{
        ComponentId, EventSignal, SignalEmitter, World,
        system::{ClockDriver, TransformSystem},
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::{Duration, Instant};

#[derive(Default)]
struct TestClock(AtomicU64);

impl ClockDriver for TestClock {
    fn name(&self) -> &'static str {
        "shield-hud-test"
    }

    fn time_now_sec(&self) -> f64 {
        self.0.load(Ordering::Relaxed) as f64 / 120.0
    }
}

fn find(scene: &Universe, name: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
}

#[test]
fn shield_damage_restarts_the_five_second_hud_timeout() {
    let mut scene = Universe::new(World::default());
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(
            r#"
            import { shield_hud } from "../assets/components/shield_hud.mms"
            import { energy_shield } from "../assets/components/energy_sheild.mms"
            Clock.bpm(120)
            let meter = shield_hud()
            let shield = energy_shield("test_shield", 2, { worn = true })
            T { meter shield }
            shield.set_worn(true, false, fn(value, damaged) { meter.set_integrity(value, damaged) })
            let events = T { name = "shield_test_events" }
            events
            on(events, "DataEvent", fn(event) {
                if event == "Hit" { shield.take_damage(35) }
                if event == "Break" { shield.take_damage(100) }
            })
            "#,
            "examples/_shield_hud_test.mms",
        )
        .unwrap();
    let tick = |scene: &mut Universe, frames| {
        for _ in 0..frames {
            clock.0.fetch_add(1, Ordering::Relaxed);
            scene.update(1.0 / 120.0, &Default::default());
        }
    };
    let hit = |scene: &mut Universe, name: &str| {
        let target = find(scene, "shield_test_events").unwrap();
        scene.command_queue.push_event(
            target,
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
    };
    let width = |scene: &Universe| {
        let fill = find(scene, "shield_bar_fill").unwrap();
        TransformSystem::world_model(&scene.world, fill).unwrap()[0][0]
    };

    tick(&mut scene, 3);
    assert!(find(&scene, "shield_bar_label").is_none());
    hit(&mut scene, "Hit");
    tick(&mut scene, 3);
    let bar = find(&scene, "shield_bar").unwrap();
    assert!(find(&scene, "shield_bar_label").is_some());
    assert!((width(&scene) - 6.24).abs() < 0.01);

    tick(&mut scene, 550);
    hit(&mut scene, "Break");
    tick(&mut scene, 80);
    assert_eq!(find(&scene, "shield_bar"), Some(bar));
    assert!(width(&scene).abs() < 0.01);

    // Recharge updates the visible meter, but leaves the deadline alone.
    tick(&mut scene, 500);
    assert!((width(&scene) - 1.92).abs() < 0.01);
    tick(&mut scene, 30);
    assert!(find(&scene, "shield_bar").is_none());
    assert!(find(&scene, "shield_bar_label").is_none());

    hit(&mut scene, "Hit");
    tick(&mut scene, 3);
    assert!(find(&scene, "shield_bar_label").is_some());

    // The renderer compiles custom materials on background threads.
    let registry = &scene.visuals.materials;
    let definitions: Vec<_> = scene
        .world
        .all_components()
        .filter_map(|id| {
            registry
                .definition(registry.source_definition(id)?)?
                .custom
                .as_ref()
        })
        .collect();
    assert!(!definitions.is_empty());
    let deadline = Instant::now() + Duration::from_secs(15);
    for definition in definitions {
        while definition.compiled.get().is_none() {
            assert!(Instant::now() < deadline, "shield shader did not compile");
            std::thread::sleep(Duration::from_millis(5));
        }
        definition.compiled.get().unwrap().as_ref().unwrap();
    }
}
