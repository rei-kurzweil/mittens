//! A body on ground springs: it stands at its rest height, takes a kerb
//! without losing its speed, leans toward a one-sided bump, noses down over a
//! ledge, and settles after a drop.
use super::rocket_motion_tests::{TestClock, advance};
use crate::engine::Universe;
use crate::engine::ecs::component::VelocityComponent;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

fn named(scene: &Universe, label: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

/// A cart whose wheels (0.3 m) rest at its origin's height, starting `height`
/// above it, over `ground`. "Go" gives it 3 m/s along -Z.
fn cart(height: f32, ground: &str) -> Universe {
    let source = format!(
        r#"
        XR.off()
        fn slab(x: f32, top: f32, z: f32, width: f32, length: f32) {{
            return T.position(x, top - 0.5, z).scale(width, 1.0, length) {{
                Zone.cube([0.5, 0.5, 0.5]) {{ Collidable.static() {{}} }}
            }}
        }}
        {ground}
        let body = T.position(0.0, {height:?}, 0.0) {{
            name = "cart"
            T.position(-0.7, 0.3, -1.2) {{ Spring.ground(0.3) {{}} }}
            T.position(0.7, 0.3, -1.2) {{ Spring.ground(0.3) {{}} }}
            T.position(-0.7, 0.3, 1.2) {{ Spring.ground(0.3) {{}} }}
            T.position(0.7, 0.3, 1.2) {{ Spring.ground(0.3) {{}} }}
        }}
        let motion = Velocity {{ name = "cart_velocity" body Gravity.enabled(true) {{}} }}
        motion
        let events = T {{ name = "cart_events" }}
        events
        on(events, "DataEvent", fn(event) {{ motion.translate_world([0.0, 0.0, -3.0]) }})
        "#
    );
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(&source, "examples/_spring_test.mms")
        .unwrap();
    scene
}

fn go(scene: &mut Universe) {
    scene.command_queue.push_event(
        named(scene, "cart_events"),
        EventSignal::DataEvent { name: "Go".into(), payload: None },
    );
}

/// Position, and how high its nose and its right side point.
fn pose(scene: &Universe) -> ([f32; 3], f32, f32) {
    let model = TransformSystem::world_model(&scene.world, named(scene, "cart")).unwrap();
    ([model[3][0], model[3][1], model[3][2]], -model[2][1], model[0][1])
}

fn velocity(scene: &Universe) -> [f32; 3] {
    scene
        .world
        .get_component_by_id_as::<VelocityComponent>(named(scene, "cart_velocity"))
        .unwrap()
        .linear_local_mps
}

const FLOOR: &str = "slab(0.0, 0.0, 0.0, 20.0, 60.0)";

#[test]
fn a_dropped_cart_bounces_and_settles_level_at_its_rest_height() {
    let mut scene = cart(1.0, FLOOR);
    let clock = TestClock::default();
    let mut lowest = f32::MAX;
    for _ in 0..360 {
        advance(&mut scene, &clock);
        lowest = lowest.min(pose(&scene).0[1]);
    }
    let (at, nose, side) = pose(&scene);
    assert!(lowest < -0.05, "its springs give: {lowest}");
    assert!(at[1].abs() < 0.01, "{at:?}");
    assert!(at[0].abs() < 1e-3 && at[2].abs() < 1e-3, "{at:?}");
    assert!(nose.abs() < 1e-3 && side.abs() < 1e-3, "{nose} {side}");
    assert_eq!(velocity(&scene), [0.0; 3], "it comes to rest");
}

#[test]
fn a_kerb_moves_the_wheels_more_than_the_body_and_takes_no_speed() {
    let mut scene = cart(0.0, &format!("{FLOOR}\nslab(0.0, 0.12, -5.0, 20.0, 0.5)"));
    let clock = TestClock::default();
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    go(&mut scene);
    let mut highest = 0.0f32;
    for _ in 0..480 {
        advance(&mut scene, &clock);
        highest = highest.max(pose(&scene).0[1]);
    }
    let speed = velocity(&scene);
    assert!(pose(&scene).0[2] < -10.0, "it drives on: {:?}", pose(&scene));
    assert!((speed[2] + 3.0).abs() < 0.05, "{speed:?}");
    assert!(highest > 0.005 && highest < 0.12, "the body rides it out: {highest}");
}

#[test]
fn a_bump_under_one_side_leans_the_cart_away() {
    let mut scene = cart(0.0, &format!("{FLOOR}\nslab(2.0, 0.1, 0.0, 3.0, 10.0)"));
    let clock = TestClock::default();
    for _ in 0..360 {
        advance(&mut scene, &clock);
    }
    let (_, nose, side) = pose(&scene);
    assert!(side > 0.04 && side < 0.1, "the right side is up: {side}");
    assert!(nose.abs() < 0.01, "{nose}");
}

#[test]
fn a_cart_noses_down_as_its_front_wheels_leave_a_ledge() {
    // The ledge is at z = -2; the floor below it is out of the wheels' reach.
    let mut scene = cart(0.0, "slab(0.0, 0.0, 8.0, 20.0, 20.0)\nslab(0.0, -3.0, -20.0, 20.0, 36.0)");
    let clock = TestClock::default();
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    go(&mut scene);
    while pose(&scene).0[2] > -2.6 {
        advance(&mut scene, &clock);
        assert!(velocity(&scene)[2] < -2.0 || pose(&scene).0[2] > -0.1, "it stopped");
    }
    let (at, nose, side) = pose(&scene);
    assert!(nose < -0.05, "the rear wheels are still on: {nose} at {at:?}");
    assert!(side.abs() < 0.01, "{side}");
}
