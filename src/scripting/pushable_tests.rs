//! `Pushable` and the rolling cart: walking into it moves it and what's on it,
//! for everyone.
use crate::engine::Universe;
use crate::engine::ecs::component::ReplicatedComponent;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformSpace;
use std::time::Duration;

fn load(net: &str) -> Universe {
    let source = r#"
        import { rolling_cart } from "../assets/components/furniture/rolling_cart.mms"
        let net = NET
        net
        T.position(0.0, -0.5, 0.0) { Zone.cube([20.0, 0.5, 20.0]) { Collidable.static().friction(0.85) {} } }
        let walker = T.position(-1.5, 0.5, 0.0) { name = "walker" Zone.sphere(0.3) { Collidable.slide() {} } }
        walker
        let on_cart = T {
            T.position(0.2, 0.86, 0.0) { name = "book" Replicated.id("book") {} }
        }
        let cart = rolling_cart("cart", [0.0, 0.0, 0.0], 0.0, on_cart)
        ReplicationScope { cart }
    "#
    .replace("NET", net);
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(&source, "examples/_pushable-test.mms")
        .unwrap();
    scene
}

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn position(scene: &Universe, name: &str) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, named(scene, name)).unwrap()
}

fn is_mine(scene: &Universe) -> bool {
    let cart = named(scene, "cart");
    scene
        .world
        .children_of(cart)
        .iter()
        .find_map(|&id| scene.world.get_component_by_id_as::<ReplicatedComponent>(id))
        .unwrap()
        .is_mine
}

/// A frame of walking along +X at 1.5 m/s, from wherever contacts left it.
fn walk(scene: &mut Universe) {
    let id = named(scene, "walker");
    let at = position(scene, "walker");
    scene.command_queue.push_intent_now(
        id,
        IntentValue::PatchTransformTrs {
            component_id: id,
            space: TransformSpace::World,
            translation: Some([at[0] + 1.5 / 60.0, 0.5, 0.0]),
            rotation: None,
        },
    );
}

fn tick(scenes: &mut [&mut Universe], frames: usize) {
    for _ in 0..frames {
        for scene in scenes.iter_mut() {
            scene.update(1.0 / 60.0, &Default::default());
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn walking_into_a_cart_rolls_it_along_with_its_load() {
    let mut scene = load("null");
    tick(&mut [&mut scene], 30);
    let start = position(&scene, "cart");
    assert!(start.iter().all(|v| v.abs() < 0.02), "it stands still: {start:?}");
    for _ in 0..120 {
        walk(&mut scene);
        tick(&mut [&mut scene], 1);
    }
    let (cart, walker) = (position(&scene, "cart"), position(&scene, "walker"));
    assert!(cart[0] > 0.5, "pushed along: {cart:?}");
    assert!(cart[1].abs() < 0.05 && cart[2].abs() < 0.05, "{cart:?}");
    assert!(cart[0] - walker[0] > 0.7, "{walker:?} isn't inside {cart:?}");
    assert!((position(&scene, "book")[0] - cart[0] - 0.2).abs() < 0.01);
    // Nobody pushing, the floor stops it.
    tick(&mut [&mut scene], 60);
    let stopped = position(&scene, "cart");
    tick(&mut [&mut scene], 30);
    assert!((position(&scene, "cart")[0] - stopped[0]).abs() < 0.005);
}

#[test]
fn pushing_a_cart_that_stands_still_takes_it_over() {
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = socket.local_addr().unwrap().to_string();
    drop(socket);
    let mut a = load(&format!(r#"MultiplayerSession.host("{address}") {{}}"#));
    let mut b = load(&format!(r#"MultiplayerSession.join("{address}") {{}}"#));
    tick(&mut [&mut a, &mut b], 90);
    assert!(is_mine(&a) && !is_mine(&b));
    for _ in 0..120 {
        walk(&mut b);
        tick(&mut [&mut a, &mut b], 1);
    }
    assert!(is_mine(&b) && !is_mine(&a));
    tick(&mut [&mut a, &mut b], 60);
    assert!(position(&b, "cart")[0] > 0.5);
    // The book is still the host's, and on the cart for both.
    for name in ["cart", "book"] {
        let (p, q) = (position(&a, name), position(&b, name));
        assert!((0..3).all(|i| (p[i] - q[i]).abs() < 0.02), "{name}: {p:?} != {q:?}");
    }
}
