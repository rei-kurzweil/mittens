//! Profile: what a moving Line 1 train costs the raycast index each frame.
//!
//! Three Rocket cars (`subway_car`, as `ttc_line_1_route.mms` builds them)
//! move along Z every frame, as the route moves its cars. Every raycastable
//! target under a moved car gets new world bounds, so the index refits it in
//! `BvhSystem::flush_pending`, once a frame, whether or not anything casts a
//! ray.
//!
//! Phases:
//!   A  moving, poles and handles raycastable (Climbable, keep_transforms),
//!      in each car's RaycastContext: the current cars.
//!      The cars' fixed structure (walls, floor, seats) is in another, so
//!      moved/frame should be near zero.
//!   B  moving, the poles' and handles' raycastables removed. With raycast contexts
//!      working, A matches B (before them, A refitted every pole and
//!      handle part each frame: commit 5e9fea6f measures that).
//!   C  stopped: the floor.
//!
//! cargo test --release --test moving_raycast_refit_profile -- --ignored --nocapture
//! FRAMES (default 600) sets the frames per phase.
use mittens_engine::engine::{
    Universe,
    ecs::{EventSignal, IntentValue, SignalEmitter, component::RaycastableComponent},
};
use std::time::{Duration, Instant};

const SCENE: &str = r##"
    import { subway_car } from "../assets/components/trains/subway_car.mms"
    let cars = []
    for i in range(3) {
        let car = subway_car({ name = "profile_car_" + i doors = true rocket_lights = true
            gangway_minus = i > 0 gangway_plus = i < 2 })
        cars.push(car.root)
    }
    let train = T { name = "profile_train" }
    for car in cars { train.attach(car) }
    train
    let state = { z = 0.0 moving = true }
    let control = T { name = "control" }
    control
    on(control, "DataEvent", fn(event) { if event == "Stop" { state.moving = false } })
    // 15 m/s at 60 frames a second.
    on(world, "FrameTick", fn(event) {
        if !state.moving { return }
        state.z = state.z + 0.25
        for i in range(3) {
            cars[i].update_transform([0.0, -1.08, state.z + (i - 1.0) * 15.6], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0])
        }
    })
"##;

struct Phase {
    frame: Duration,
    flush: Duration,
    worst_flush: Duration,
    moved: usize,
    targets: usize,
    in_contexts: usize,
}

fn run(scene: &mut Universe, frames: usize) -> Phase {
    let mut phase = Phase {
        frame: Duration::ZERO,
        flush: Duration::ZERO,
        worst_flush: Duration::ZERO,
        moved: 0,
        targets: scene.systems.bvh.target_count(),
        in_contexts: scene.systems.bvh.context_target_count(),
    };
    scene.systems.bvh.take_flush_totals();
    for _ in 0..frames {
        let started = Instant::now();
        scene.update(1.0 / 60.0, &Default::default());
        phase.frame += started.elapsed();
        let (moved, flush) = scene.systems.bvh.take_flush_totals();
        phase.flush += flush;
        phase.worst_flush = phase.worst_flush.max(flush);
        phase.moved += moved;
    }
    phase
}

fn report(name: &str, phase: &Phase, frames: usize) {
    let per = |d: Duration| d.as_secs_f64() * 1000.0 / frames as f64;
    println!(
        "[raycast-refit] {name}: world targets {} in contexts {} moved/frame {:.0} flush avg {:.4} ms worst {:.4} ms frame avg {:.3} ms",
        phase.targets,
        phase.in_contexts,
        phase.moved as f64 / frames as f64,
        per(phase.flush),
        phase.worst_flush.as_secs_f64() * 1000.0,
        per(phase.frame),
    );
}

#[test]
#[ignore = "profile: run with --ignored --nocapture"]
fn moving_train_raycast_refit_profile() {
    let frames = std::env::var("FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let mut scene = Universe::new(Default::default());
    scene
        .load_mms_source_at_path(SCENE, "examples/_moving_raycast_refit_profile.mms")
        .unwrap();
    // Settle loading (registration, first rebuild) before measuring.
    run(&mut scene, 30);

    let a = run(&mut scene, frames);
    report("A moving, poles and handles in raycast contexts", &a, frames);

    assert!(a.in_contexts > 0, "the cars' targets are in their contexts");

    // The handles' Climbable generated a Raycastable on their near level (below
    // the `_handles` root): turning it off takes every pole and handle part out of the index.
    let markers: Vec<_> = scene
        .world
        .all_components()
        .filter(|&id| scene.world.component_label(id) == Some("grabbable_generated_raycastable"))
        .filter(|&id| {
            std::iter::successors(scene.world.parent_of(id), |&above| scene.world.parent_of(above))
                .filter_map(|above| scene.world.component_label(above))
                .any(|label| label.ends_with("_handles"))
        })
        .collect();
    assert_eq!(markers.len(), 3, "one handles root per car");
    for &marker in &markers {
        scene
            .world
            .get_component_by_id_as_mut::<RaycastableComponent>(marker)
            .unwrap()
            .enable = false;
        scene.command_queue.push_intent_now(
            marker,
            IntentValue::RemoveRaycastable {
                component_id: marker,
            },
        );
    }
    run(&mut scene, 2);
    let b = run(&mut scene, frames);
    // In raycast contexts the poles and handles were never in the world
    // index, so its count doesn't change.
    assert!(b.targets <= a.targets);
    report("B moving, poles and handles not raycastable", &b, frames);

    let control = scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some("control"))
        .unwrap();
    scene.command_queue.push_event(
        control,
        EventSignal::DataEvent {
            name: "Stop".into(),
            payload: None,
        },
    );
    run(&mut scene, 2);
    let c = run(&mut scene, frames);
    report("C stopped", &c, frames);
}
