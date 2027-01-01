//! A steering wheel turned by a hand, and by show().
use crate::engine::Universe;
use crate::engine::ecs::component::{TransformComponent, TransformOperatorComponent};
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn step(scene: &mut Universe, frames: usize) {
    for _ in 0..frames {
        scene.update(1.0 / 60.0, &Default::default());
    }
}

fn send(scene: &mut Universe, name: &str) {
    let control = named(scene, "control");
    scene
        .command_queue
        .push_event(control, EventSignal::DataEvent { name: name.into(), payload: None });
}

fn angle(scene: &Universe) -> f32 {
    scene
        .world
        .get_component_by_id_as::<TransformOperatorComponent>(named(scene, "steering_wheel_hinge"))
        .and_then(|operator| operator.hinge_settings())
        .unwrap()
        .angle()
}

/// What turned() last heard, and how often it was called.
fn heard(scene: &Universe) -> [f32; 3] {
    scene
        .world
        .get_component_by_id_as::<TransformComponent>(named(scene, "heard"))
        .unwrap()
        .transform
        .translation
}

#[test]
fn a_hand_steers_and_letting_go_turns_it_back() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r##"
            import { steering_wheel } from "../assets/components/steering_wheel.mms"
            let heard = T { name = "heard" }
            heard
            let count = { calls = 0.0 }
            let wheel = steering_wheel({ turned = fn(steering) {
                count.calls = count.calls + 1.0
                heard.update_transform([steering, count.calls, 0.0])
            } })
            T { wheel.root }
            T { name = "hand" Pointer { name = "test_pointer" } }
            let control = T { name = "control" }
            control
            on(control, "DataEvent", fn(event) {
                if event == "Turn" { wheel.root.query("#steering_wheel_hinge").set_angle(-1.05) }
                if event == "Show" { wheel.show(-1.0) }
            })
            "##,
            "examples/_steering_wheel_test.mms",
        )
        .unwrap();
    step(&mut scene, 2);

    // From a stick: it turns left, and says nothing.
    send(&mut scene, "Show");
    step(&mut scene, 60);
    assert!((angle(&scene) - 2.1).abs() < 1e-3, "{}", angle(&scene));
    assert_eq!(heard(&scene)[1], 0.0);

    let (pointer, target) = (named(&scene, "test_pointer"), named(&scene, "steering_wheel_rim"));
    let renderable = scene.world.find_component(target, "renderable").unwrap();
    scene.command_queue.push_event(
        renderable,
        EventSignal::GrabStart {
            pointer,
            target,
            renderable,
            raycaster: pointer,
            ray_origin_world: [0.2, 0.0, 0.5],
            ray_dir_world: [0.0, 0.0, -1.0],
        },
    );
    step(&mut scene, 2);
    send(&mut scene, "Turn");
    step(&mut scene, 3);
    assert!((heard(&scene)[0] - 0.5).abs() < 1e-3, "clockwise is right: {:?}", heard(&scene));
    send(&mut scene, "Show");
    step(&mut scene, 30);
    assert!((angle(&scene) + 1.05).abs() < 1e-3, "a stick doesn't turn it out of a hand");

    scene
        .command_queue
        .push_event(renderable, EventSignal::GrabEnd { pointer, target });
    step(&mut scene, 60);
    assert_eq!(angle(&scene), 0.0);
    assert_eq!(heard(&scene)[0], 0.0);
    let calls = heard(&scene)[1];
    step(&mut scene, 10);
    assert_eq!(heard(&scene)[1], calls, "nothing runs once it's back");
}
