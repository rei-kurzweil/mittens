//! `ReplicationScope` and `Replicated`: two scenes sharing objects over a
//! session, with real grabs.
use crate::engine::Universe;
use crate::engine::ecs::component::{
    MotionBlendComponent, MotionProbeComponent, ReplicatedComponent, ReplicationScopeComponent,
    TransformComponent, VelocityComponent,
};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::grabbable_system::reparent_preserving_world;
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformSpace;
use std::time::Duration;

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

fn is_mine(scene: &Universe, name: &str) -> bool {
    scene
        .world
        .get_component_by_id_as::<ReplicatedComponent>(named(scene, name))
        .unwrap()
        .is_mine
}

/// `seen` counts the prop's owner changes at the scope and has the last one's
/// owner and whether that's this machine.
fn load(net: &str) -> Universe {
    let source = r#"
let net = NET
net
let pointer = Pointer { name = "pointer" }
T.position(0.0, 1.0, 2.0) { name = "driver" pointer }
T.position(4.0, 0.0, 0.0) {
    name = "van"
    Mountable.carry().shared("van.1") {}
    T.position(0.0, 1.0, 0.0) { name = "bed" }
}
let scope = ReplicationScope {
    name = "scope"
    T.position(0.0, 0.5, 0.0) {
        name = "table"
        T.position(0.0, 0.5, 0.0) {
            name = "prop"
            Replicated.id("prop") { name = "prop_shared" }
            Grabbable.to_hand(true) {}
            R.cube() { name = "mesh" Raycastable.enabled() }
        }
    }
    Velocity {
        name = "fall"
        Gravity {}
        T.position(5.0, 100.0, 0.0) {
            name = "ball"
            Replicated.id("ball") { name = "ball_shared" }
        }
    }
}
scope
let state = { count = 0.0 }
let seen = T { name = "seen" }
seen
on(scope, "ReplicatedOwnerChanged", fn(event) {
    if event.id == "prop" {
        state.count = state.count + 1.0
        let mine = 0.0
        if event.is_mine { mine = 1.0 }
        let owner = 0.0
        if event.owner != null { owner = event.owner }
        seen.update_transform([state.count, owner, mine])
    }
})
let added = T { name = "added" }
added
on(scope, "ReplicatedAdded", fn(event) { added.update_transform([len(scope.objects()), 0.0, 0.0]) })
"#
    .replace("NET", net);
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(&source, "examples/_replicated-test.mms")
        .unwrap();
    scene
}

fn free_address() -> String {
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().to_string()
}

fn host(address: &str) -> Universe {
    load(&format!(r#"MultiplayerSession.host("{address}") {{}}"#))
}

fn client(address: &str) -> Universe {
    load(&format!(r#"MultiplayerSession.join("{address}") {{}}"#))
}

fn tick(scenes: &mut [&mut Universe], frames: usize) {
    for _ in 0..frames {
        for scene in scenes.iter_mut() {
            scene.update(1.0 / 60.0, &Default::default());
        }
        std::thread::sleep(Duration::from_millis(3));
    }
}

fn grab(scene: &mut Universe) {
    let pointer = named(scene, "pointer");
    let target = named(scene, "prop");
    let renderable = named(scene, "mesh");
    scene.command_queue.push_event(
        renderable,
        EventSignal::GrabStart {
            pointer,
            target,
            renderable,
            raycaster: pointer,
            ray_origin_world: [0., 1., 2.],
            ray_dir_world: [0., 0., -1.],
        },
    );
}

fn release(scene: &mut Universe) {
    let pointer = named(scene, "pointer");
    let target = named(scene, "prop");
    scene
        .command_queue
        .push_event(target, EventSignal::GrabEnd { pointer, target });
}

fn move_to(scene: &mut Universe, name: &str, to: [f32; 3]) {
    let id = named(scene, name);
    scene.command_queue.push_intent_now(
        id,
        IntentValue::PatchTransformTrs {
            component_id: id,
            space: TransformSpace::World,
            translation: Some(to),
            rotation: Some([0.0, 0.0, 0.38268343, 0.9238795]),
        },
    );
}

fn put_on(scene: &mut Universe, name: &str) {
    let (prop, on) = (named(scene, "prop"), named(scene, name));
    reparent_preserving_world(&mut scene.world, prop, Some(on), &mut scene.command_queue).unwrap();
}

fn hangs_on(scene: &Universe, name: &str) -> bool {
    scene.world.parent_of(named(scene, "prop")) == Some(named(scene, name))
}

fn local_position(scene: &Universe) -> [f32; 3] {
    scene
        .world
        .get_component_by_id_as::<TransformComponent>(named(scene, "prop"))
        .unwrap()
        .transform
        .translation
}

fn same_pose(a: &Universe, b: &Universe) {
    let (p, q) = (position(a, "prop"), position(b, "prop"));
    assert!((0..3).all(|i| (p[i] - q[i]).abs() < 0.01), "{p:?} != {q:?}");
    let turn = |scene: &Universe| {
        TransformSystem::world_rotation_quat_xyzw(&scene.world, named(scene, "prop")).unwrap()
    };
    let (p, q): ([f32; 4], [f32; 4]) = (turn(a), turn(b));
    let dot: f32 = (0..4).map(|i| p[i] * q[i]).sum();
    assert!(dot.abs() > 0.999, "rotation {p:?} != {q:?}");
}

fn helpers(scene: &Universe) -> usize {
    scene
        .world
        .all_components()
        .filter(|&id| {
            scene
                .world
                .get_component_by_id_as::<MotionBlendComponent>(id)
                .is_some()
                || scene
                    .world
                    .get_component_by_id_as::<MotionProbeComponent>(id)
                    .is_some()
        })
        .count()
}

#[test]
fn alone_a_replicated_object_is_an_ordinary_one() {
    let mut scene = load("null");
    tick(&mut [&mut scene], 30);
    assert!(is_mine(&scene, "prop_shared"));
    assert_eq!(helpers(&scene), 0);
    assert!(position(&scene, "ball")[1] < 99.0, "the ball falls");
    grab(&mut scene);
    move_to(&mut scene, "driver", [-2.0, 1.0, 2.0]);
    tick(&mut [&mut scene], 60);
    assert!(position(&scene, "prop")[0] < -1.5, "it follows the hand");
    // Handlers added by the scene's own script hear of its objects.
    assert_eq!(position(&scene, "added")[0], 2.0);
    let scope = scene
        .world
        .get_component_by_id_as::<ReplicationScopeComponent>(named(&scene, "scope"))
        .unwrap();
    assert_eq!(scope.objects.len(), 2);
}

#[test]
fn a_grabbed_object_moves_for_everyone_and_changes_hands() {
    let address = free_address();
    let mut a = host(&address);
    let mut b = client(&address);
    tick(&mut [&mut a, &mut b], 90);
    assert!(is_mine(&a, "prop_shared") && !is_mine(&b, "prop_shared"));

    grab(&mut b);
    move_to(&mut b, "driver", [-2.0, 1.5, 2.0]);
    tick(&mut [&mut a, &mut b], 60);
    assert!(is_mine(&b, "prop_shared") && !is_mine(&a, "prop_shared"));
    assert!(position(&b, "prop")[0] < -1.5);
    same_pose(&a, &b);
    // Once each, though the object is in a hand outside the scope.
    assert_eq!(position(&a, "seen"), [1.0, 2.0, 0.0]);
    assert_eq!(position(&b, "seen"), [2.0, 2.0, 1.0]);

    // Let go, it stays, and still belongs to whoever held it.
    release(&mut b);
    tick(&mut [&mut a, &mut b], 40);
    let dropped = position(&b, "prop");
    move_to(&mut b, "driver", [3.0, 1.0, 2.0]);
    tick(&mut [&mut a, &mut b], 40);
    assert_eq!(position(&b, "prop"), dropped);
    assert!(is_mine(&b, "prop_shared"));
    same_pose(&a, &b);

    // The host takes it out of the client's hand.
    grab(&mut b);
    tick(&mut [&mut a, &mut b], 40);
    grab(&mut a);
    tick(&mut [&mut a, &mut b], 40);
    assert!(is_mine(&a, "prop_shared") && !is_mine(&b, "prop_shared"));
    assert_eq!(
        b.world.parent_of(named(&b, "prop")),
        Some(named(&b, "table")),
        "the client's hand let go"
    );
    move_to(&mut b, "driver", [8.0, 1.0, 2.0]);
    move_to(&mut a, "driver", [1.0, 2.0, 1.0]);
    tick(&mut [&mut a, &mut b], 60);
    same_pose(&a, &b);
}

#[test]
fn only_the_owners_physics_moves_it() {
    let address = free_address();
    let mut a = host(&address);
    let mut b = client(&address);
    let falls = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<VelocityComponent>(named(scene, "fall"))
            .unwrap()
            .enabled
    };
    tick(&mut [&mut a, &mut b], 90);
    assert!(falls(&a) && !falls(&b));
    let (p, q) = (position(&a, "ball")[1], position(&b, "ball")[1]);
    assert!(p < 95.0 && (p - q).abs() < 1.5, "falling: {p} and {q}");
    // The host leaves: the ball is the client's own again, where it was.
    let last = position(&b, "ball")[1];
    drop(a);
    tick(&mut [&mut b], 20);
    assert!(falls(&b) && is_mine(&b, "ball_shared"));
    assert!(position(&b, "ball")[1] < last);
}

#[test]
fn a_late_joiner_sees_things_where_they_were_left() {
    let address = free_address();
    let mut a = host(&address);
    tick(&mut [&mut a], 10);
    grab(&mut a);
    move_to(&mut a, "driver", [-3.0, 1.2, 2.0]);
    tick(&mut [&mut a], 60);
    release(&mut a);
    tick(&mut [&mut a], 10);
    let mut b = client(&address);
    tick(&mut [&mut a, &mut b], 90);
    assert!(position(&b, "prop")[0] < -2.5);
    same_pose(&a, &b);
}

/// Put on a vehicle by one player, it's on it for the other too: it goes
/// where that machine's own vehicle goes, until it's picked up.
#[test]
fn what_is_put_on_a_vehicle_rides_it_everywhere() {
    let address = free_address();
    let mut a = host(&address);
    let mut b = client(&address);
    tick(&mut [&mut a, &mut b], 90);
    grab(&mut b);
    move_to(&mut b, "driver", [3.0, 1.5, 2.0]);
    tick(&mut [&mut a, &mut b], 40);
    release(&mut b);
    tick(&mut [&mut a, &mut b], 10);
    assert!(hangs_on(&a, "table"));
    put_on(&mut b, "bed");
    tick(&mut [&mut a, &mut b], 40);
    assert!(hangs_on(&a, "bed") && hangs_on(&b, "bed"));
    same_pose(&a, &b);

    // Only the host's van drives off, and its prop with it.
    let (on, before) = (local_position(&a), position(&a, "prop"));
    move_to(&mut a, "van", [20.0, 0.0, 5.0]);
    tick(&mut [&mut a, &mut b], 40);
    assert!(position(&a, "prop")[0] - before[0] > 10.0);
    for (now, then) in [(local_position(&a), on), (local_position(&b), on)] {
        assert!((0..3).all(|i| (now[i] - then[i]).abs() < 0.01), "{now:?} != {then:?}");
    }

    // In a hand it's off the van again.
    grab(&mut b);
    tick(&mut [&mut a, &mut b], 60);
    assert!(hangs_on(&a, "table"));
    same_pose(&a, &b);
}

#[test]
fn a_late_joiner_sees_what_is_on_a_vehicle() {
    let address = free_address();
    let mut a = host(&address);
    tick(&mut [&mut a], 10);
    put_on(&mut a, "bed");
    tick(&mut [&mut a], 10);
    let mut b = client(&address);
    tick(&mut [&mut a, &mut b], 90);
    assert!(hangs_on(&b, "bed"));
    same_pose(&a, &b);
}

#[test]
fn an_object_can_be_kept_from_others() {
    let address = free_address();
    let mut a = host(&address);
    let mut b = client(&address);
    let id = named(&a, "prop_shared");
    a.world
        .get_component_by_id_as_mut::<ReplicatedComponent>(id)
        .unwrap()
        .claimable = false;
    tick(&mut [&mut a, &mut b], 90);
    grab(&mut b);
    tick(&mut [&mut a, &mut b], 30);
    assert!(is_mine(&a, "prop_shared"));
    assert_eq!(
        b.world.parent_of(named(&b, "prop")),
        Some(named(&b, "table"))
    );
    same_pose(&a, &b);
}
