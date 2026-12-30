//! Two native local grab lifecycles linked only by the MMS channel helper.
use crate::engine::Universe;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformSpace;
use std::time::Duration;

fn named(scene: &Universe, name: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
        .unwrap()
}
fn position(scene: &Universe, name: &str) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, named(scene, name)).unwrap()
}
fn load(port: u16, other: u16, rank: u32) -> Universe {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            &format!(
                r#"
import {{ shared_grabbable }} from "../assets/components/network/shared_grabbable.mms"
let socket = UdpSocket.bind("127.0.0.1:{port}") {{}}
socket
let pointer = Pointer {{ name = "pointer" }}
T.position(0.0, 1.0, 2.0) {{ name = "driver" pointer }}
let prop = T.position(0.0, 1.0, 0.0) {{ name = "prop"
    Grabbable.to_hand(true) {{}}
    R.cube() {{ name = "mesh" Raycastable.enabled() }}
}}
let shared = shared_grabbable({{ socket = socket name = "prop.1" target = prop rank = {rank} }})
shared.root
shared.bind_pointer(pointer)
let channels = T {{ name = "channels" }}
channels
shared.connect(channels, "127.0.0.1:{other}")
let control = T {{ name = "control" }}
control
on(control, "DataEvent", fn(event) {{
    if event == "disconnect" {{ shared.disconnect() }}
}})
let observed = T {{ name = "observed" }}
observed
on_global("FrameTick", fn(event) {{
    let held = 0.0
    if shared.state.held {{ held = 1.0 }}
    observed.update_transform([shared.state.revision, shared.state.owner, held])
}})
"#
            ),
            "examples/_shared-grab-test.mms",
        )
        .unwrap();
    scene
}
fn tick(a: &mut Universe, b: &mut Universe, frames: usize) {
    for _ in 0..frames {
        a.update(1.0 / 60.0, &Default::default());
        b.update(1.0 / 60.0, &Default::default());
        std::thread::sleep(Duration::from_millis(4));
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
fn move_driver(scene: &mut Universe, x: f32) {
    let id = named(scene, "driver");
    scene.command_queue.push_intent_now(
        id,
        IntentValue::PatchTransformTrs {
            component_id: id,
            space: TransformSpace::World,
            translation: Some([x, 1., 2.]),
            rotation: Some([0.0, 0.0, 0.38268343, 0.9238795]),
        },
    );
}
fn same_pose(a: &Universe, b: &Universe) {
    let p = position(a, "prop");
    let q = position(b, "prop");
    assert!((0..3).all(|i| (p[i] - q[i]).abs() < 0.01), "{p:?} != {q:?}");
    let p = TransformSystem::world_rotation_quat_xyzw(&a.world, named(a, "prop")).unwrap();
    let q = TransformSystem::world_rotation_quat_xyzw(&b.world, named(b, "prop")).unwrap();
    let dot: f32 = (0..4).map(|i| p[i] * q[i]).sum();
    assert!(dot.abs() > 0.999, "rotation {p:?} != {q:?}");
}
#[test]
fn mms_shared_grab_replicates_native_hold_move_release_and_handoff() {
    let a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let ports = (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    );
    drop((a, b));
    let (mut a, mut b) = (load(ports.0, ports.1, 1), load(ports.1, ports.0, 2));
    tick(&mut a, &mut b, 100);
    grab(&mut a);
    tick(&mut a, &mut b, 25);
    assert_eq!(
        position(&a, "observed")[2],
        1.0,
        "local grab must notify MMS; parent {:?}",
        a.world.parent_of(named(&a, "prop"))
    );
    assert_eq!(
        position(&b, "observed")[2],
        1.0,
        "remote state {:?}; local {:?}",
        position(&b, "observed"),
        position(&a, "observed")
    );
    move_driver(&mut a, -2.0);
    tick(&mut a, &mut b, 25);
    same_pose(&a, &b);
    release(&mut a);
    tick(&mut a, &mut b, 20);
    assert_eq!(position(&b, "observed")[2], 0.0);
    let dropped = position(&a, "prop");
    move_driver(&mut a, 3.0);
    tick(&mut a, &mut b, 15);
    assert_eq!(position(&a, "prop"), dropped);
    same_pose(&a, &b);
    grab(&mut b);
    tick(&mut a, &mut b, 20);
    move_driver(&mut b, 2.0);
    tick(&mut a, &mut b, 25);
    assert_eq!(position(&a, "observed")[1..], [2.0, 1.0]);
    same_pose(&a, &b);
    release(&mut b);
    tick(&mut a, &mut b, 20);
    assert_eq!(position(&a, "observed")[2], 0.0);
    same_pose(&a, &b);
    // Both grab before either receives the other's transition. The rank tie
    // break must stop the losing native hold, not merely hide its packets.
    grab(&mut a);
    grab(&mut b);
    tick(&mut a, &mut b, 25);
    assert_eq!(position(&a, "observed")[1..], [2.0, 1.0]);
    assert_eq!(
        a.world.parent_of(named(&a, "prop")),
        Some(named(&a, "prop.1_mount"))
    );
    move_driver(&mut a, -5.0);
    move_driver(&mut b, 4.0);
    tick(&mut a, &mut b, 25);
    same_pose(&a, &b);
    release(&mut b);
    tick(&mut a, &mut b, 20);
    assert_eq!(position(&a, "observed")[2], 0.0);
    same_pose(&a, &b);
    grab(&mut b);
    tick(&mut a, &mut b, 20);
    assert_eq!(position(&a, "observed")[2], 1.0);
    let control = named(&a, "control");
    a.command_queue.push_event(
        control,
        EventSignal::DataEvent {
            name: "disconnect".into(),
            payload: None,
        },
    );
    tick(&mut a, &mut b, 10);
    assert_eq!(position(&a, "observed")[1..], [1.0, 0.0]);
    let retained = position(&a, "prop");
    move_driver(&mut b, 8.0);
    tick(&mut a, &mut b, 20);
    assert_eq!(
        position(&a, "prop"),
        retained,
        "obsolete incoming callback must not move the object"
    );
}

#[test]
fn mms_pointer_grab_notifications_are_scoped_and_have_component_payloads() {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(r#"
let pointer = Pointer { name = "pointer" }
let other = Pointer { name = "other" }
T { name = "driver" pointer other }
let target = T { name = "prop" Grabbable {} R.cube() { name = "mesh" } }
target
let flags = T { name = "flags" }
flags
on(pointer, "PointerGrabbed", fn(event) {
    if event.pointer == pointer && event.target == target { flags.update_transform([1.0, 0.0, 0.0]) }
})
on(pointer, "PointerReleased", fn(event) {
    if event.pointer == pointer && event.target == target { flags.update_transform([2.0, 0.0, 0.0]) }
})
on(other, "PointerGrabbed", fn(event) { flags.update_transform([99.0, 0.0, 0.0]) })
"#, "examples/_pointer-events-test.mms").unwrap();
    scene.update(1. / 60., &Default::default());
    grab(&mut scene);
    scene.update(1. / 60., &Default::default());
    assert_eq!(position(&scene, "flags")[0], 1.0);
    release(&mut scene);
    scene.update(1. / 60., &Default::default());
    assert_eq!(position(&scene, "flags")[0], 2.0);
}

#[test]
fn mms_shared_grab_late_receiver_gets_final_release_snapshot() {
    let a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let ports = (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    );
    drop((a, b));
    let mut a = load(ports.0, ports.1, 1);
    // The receiver is absent for both transitions; neither event can reach it.
    for _ in 0..3 {
        a.update(1. / 60., &Default::default());
    }
    grab(&mut a);
    for _ in 0..3 {
        a.update(1. / 60., &Default::default());
    }
    move_driver(&mut a, -3.0);
    for _ in 0..20 {
        a.update(1. / 60., &Default::default());
    }
    release(&mut a);
    for _ in 0..3 {
        a.update(1. / 60., &Default::default());
    }
    assert_eq!(position(&a, "observed"), [2.0, 1.0, 0.0]);
    let mut b = load(ports.1, ports.0, 2);
    tick(&mut a, &mut b, 150);
    assert_eq!(position(&b, "observed"), [2.0, 1.0, 0.0]);
    same_pose(&a, &b);
}

/// Like `load`, plus a moving "cart" whose zone is shared mount 7.
fn load_with_cart(port: u16, other: u16, rank: u32) -> Universe {
    load_cart_scene(port, other, rank, "", "shared.root")
}

/// `options` are more of the prop's shared_grabbable options; `stand` places it.
fn load_cart_scene(port: u16, other: u16, rank: u32, options: &str, stand: &str) -> Universe {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            &format!(
                r#"
import {{ shared_grabbable }} from "../assets/components/network/shared_grabbable.mms"
import {{ shared_mounts, attach_drops }} from "../assets/components/network/shared_mounts.mms"
let socket = UdpSocket.bind("127.0.0.1:{port}") {{}}
socket
let scene_root = T {{ name = "scene_root" }}
scene_root
let mounts = shared_mounts()
let pointer = Pointer {{ name = "pointer" }}
T.position(0.0, 1.0, 2.0) {{ name = "driver" pointer }}
// No to_hand snap, so the test can place the held prop directly.
let prop = T.position(0.0, 1.0, 0.0) {{ name = "prop"
    Grabbable {{}}
    R.cube() {{ name = "mesh" Raycastable.enabled() }}
}}
let bed = Zone.cube([0.5, 0.5, 0.5]).receive_drops(0) {{ name = "cart_bed" }}
let cart = T.position(3.0, 1.0, 0.0) {{ name = "cart" bed }}
cart
attach_drops(bed, mounts, 7)
let shared = shared_grabbable({{ socket = socket name = "prop.1" target = prop rank = {rank} mounts = mounts {options} }})
{stand}
shared.bind_pointer(pointer)
let channels = T {{ name = "channels" }}
channels
shared.connect(channels, "127.0.0.1:{other}")
"#
            ),
            "examples/_shared-mount-test.mms",
        )
        .unwrap();
    scene
}
fn set_world_translation(scene: &mut Universe, name: &str, translation: [f32; 3]) {
    let id = named(scene, name);
    let mut value = TransformSystem::world_trs(&scene.world, id).unwrap();
    value.translation = translation;
    scene.command_queue.push_intent_now(
        id,
        IntentValue::SetTransformTrs {
            component_id: id,
            space: TransformSpace::World,
            value,
        },
    );
}

#[test]
fn mms_shared_mount_drop_attaches_on_both_peers_and_rides_without_streaming() {
    let a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let ports = (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    );
    drop((a, b));
    let (mut a, mut b) = (
        load_with_cart(ports.0, ports.1, 1),
        load_with_cart(ports.1, ports.0, 2),
    );
    tick(&mut a, &mut b, 100);

    // Peer A carries the prop into its cart and lets go.
    grab(&mut a);
    tick(&mut a, &mut b, 5);
    set_world_translation(&mut a, "prop", [3.0, 1.1, 0.1]);
    tick(&mut a, &mut b, 5);
    release(&mut a);
    tick(&mut a, &mut b, 30);
    assert_eq!(a.world.parent_of(named(&a, "prop")), Some(named(&a, "cart_bed")));
    assert_eq!(
        b.world.parent_of(named(&b, "prop")),
        Some(named(&b, "cart_bed")),
        "the drop event must mount B's copy in B's own cart"
    );
    same_pose(&a, &b);

    // Each peer moves its own cart (as truck replication would). The prop
    // follows locally on both sides.
    for scene in [&mut a, &mut b] {
        set_world_translation(scene, "cart", [6.0, 1.0, 1.0]);
    }
    tick(&mut a, &mut b, 5);
    let p = position(&a, "prop");
    assert!(
        (p[0] - 6.0).abs() < 1e-3 && (p[1] - 1.1).abs() < 1e-3 && (p[2] - 1.1).abs() < 1e-3,
        "{p:?}"
    );
    same_pose(&a, &b);

    // Peer B takes it out of the cart and drops it in the open.
    grab(&mut b);
    tick(&mut a, &mut b, 20);
    assert_eq!(
        a.world.parent_of(named(&a, "prop")),
        Some(named(&a, "prop.1_mount")),
        "a grab on B must unmount A's copy"
    );
    move_driver(&mut b, -2.0);
    tick(&mut a, &mut b, 10);
    release(&mut b);
    tick(&mut a, &mut b, 30);
    assert_ne!(b.world.parent_of(named(&b, "prop")), Some(named(&b, "cart_bed")));
    same_pose(&a, &b);
    let resting = position(&a, "prop");
    set_world_translation(&mut a, "cart", [9.0, 1.0, 0.0]);
    tick(&mut a, &mut b, 5);
    assert_eq!(position(&a, "prop"), resting, "an unmounted prop stays put");
}

/// On a stand that moves (a cabinet on a train) a resting item rides it; taken
/// and put down elsewhere it stays there on both peers.
#[test]
fn an_item_taken_from_a_moving_stand_is_left_where_its_put_down() {
    let a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let ports = (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    );
    drop((a, b));
    let load = |port, other, rank| {
        load_cart_scene(
            port,
            other,
            rank,
            "loose = scene_root",
            "cart.attach(shared.root)",
        )
    };
    let (mut a, mut b) = (load(ports.0, ports.1, 1), load(ports.1, ports.0, 2));
    tick(&mut a, &mut b, 100);
    for scene in [&mut a, &mut b] {
        let p = position(scene, "prop");
        assert!((p[0] - 3.0).abs() < 1e-3, "rests on the cart: {p:?}");
        set_world_translation(scene, "cart", [6.0, 1.0, 0.0]);
    }
    tick(&mut a, &mut b, 20);
    for scene in [&a, &b] {
        let p = position(scene, "prop");
        assert!((p[0] - 6.0).abs() < 1e-3, "rides the cart: {p:?}");
    }

    grab(&mut a);
    tick(&mut a, &mut b, 5);
    move_driver(&mut a, -2.0);
    tick(&mut a, &mut b, 10);
    release(&mut a);
    tick(&mut a, &mut b, 30);
    same_pose(&a, &b);
    let resting = position(&a, "prop");
    for scene in [&mut a, &mut b] {
        set_world_translation(scene, "cart", [12.0, 1.0, 0.0]);
    }
    tick(&mut a, &mut b, 20);
    assert_eq!(position(&a, "prop"), resting, "left where it was put down");
    same_pose(&a, &b);
}

/// A held item hangs on the peer's copy of the hand that holds it, and rides
/// it between records; let go, it's back in the world.
#[test]
fn a_held_item_rides_the_peers_copy_of_the_hand() {
    let a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let ports = (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    );
    drop((a, b));
    // Turned, so a world pose wouldn't do.
    let hand = r#"shared.root
let hand = T.position(1.0, 1.0, 0.0).rotation(0.0, 1.5707963, 0.0) { name = "hand" }
hand
hand.hand_frame = true
mounts.register(9, hand)
mounts.set_hands(fn(pointer) { return 9 })"#;
    let (mut a, mut b) = (
        load_cart_scene(ports.0, ports.1, 1, "", hand),
        load_cart_scene(ports.1, ports.0, 2, "", hand),
    );
    tick(&mut a, &mut b, 100);
    grab(&mut a);
    tick(&mut a, &mut b, 5);
    set_world_translation(&mut a, "prop", [1.0, 1.2, 0.3]);
    tick(&mut a, &mut b, 25);
    assert_eq!(b.world.parent_of(named(&b, "prop")), Some(named(&b, "hand")));
    same_pose(&a, &b);

    // B's hand moves: its copy goes along in the same frame.
    let before = position(&b, "prop");
    set_world_translation(&mut b, "hand", [3.0, 1.0, 0.0]);
    b.update(1.0 / 60.0, &Default::default());
    let after = position(&b, "prop");
    assert!((after[0] - before[0] - 2.0).abs() < 1e-3, "{before:?} -> {after:?}");

    release(&mut a);
    tick(&mut a, &mut b, 30);
    assert_eq!(
        b.world.parent_of(named(&b, "prop")),
        Some(named(&b, "prop.1_mount"))
    );
    same_pose(&a, &b);

    // B takes it out of A's hand and puts it down: it stays off the hand.
    grab(&mut a);
    tick(&mut a, &mut b, 25);
    grab(&mut b);
    tick(&mut a, &mut b, 25);
    release(&mut b);
    tick(&mut a, &mut b, 30);
    assert_ne!(b.world.parent_of(named(&b, "prop")), Some(named(&b, "hand")));
    same_pose(&a, &b);
}

/// A hand's own drop receiver (its wrist slot) refuses what that hand lets
/// go of; another receiver the item is in still takes it.
#[test]
fn a_hand_never_drops_into_its_own_wrist() {
    for own_grip in [false, true] {
        let mut scene = Universe::new(World::default());
        scene
            .load_mms_source_at_path(
                r#"
let pointer = Pointer { name = "pointer" }
T.position(0.0, 1.0, 2.0) { name = "driver" pointer }
let prop = T.position(0.0, 1.0, 0.0) { name = "prop"
    Grabbable {}
    R.cube() { name = "mesh" Raycastable.enabled() }
}
let wrist = Zone.sphere(0.3).receive_drops(0) { name = "wrist" }
T.position(3.0, 1.0, 0.0) { name = "hand" T { name = "grip" } wrist }
let thigh = Zone.cube([0.5, 0.5, 0.5]).receive_drops(0) { name = "thigh" }
T.position(3.0, 1.0, 0.25) { thigh }
on(wrist, "ZoneDropped", fn(drop) { wrist.attach(drop.target) })
on(thigh, "ZoneDropped", fn(drop) { thigh.attach(drop.target) })
"#,
                "examples/_own-wrist-drop-test.mms",
            )
            .unwrap();
        let step = |scene: &mut Universe, frames: usize| {
            for _ in 0..frames {
                scene.update(1.0 / 60.0, &Default::default());
            }
        };
        step(&mut scene, 5);
        if own_grip {
            let grip = named(&scene, "grip");
            let pointer = named(&scene, "pointer");
            scene
                .world
                .get_component_by_id_as_mut::<crate::engine::ecs::component::PointerComponent>(pointer)
                .unwrap()
                .avatar_grab_attachment = Some(grip);
        }
        grab(&mut scene);
        step(&mut scene, 5);
        // Nearer the wrist (0.1 m) than the thigh's frame (0.15 m), inside both.
        set_world_translation(&mut scene, "prop", [3.0, 1.0, 0.1]);
        step(&mut scene, 5);
        release(&mut scene);
        step(&mut scene, 5);
        let expected = if own_grip { "thigh" } else { "wrist" };
        assert_eq!(
            scene.world.parent_of(named(&scene, "prop")),
            Some(named(&scene, expected)),
            "own grip {own_grip}"
        );
    }
}
