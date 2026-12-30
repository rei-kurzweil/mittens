//! A downed NPC's ragdoll, simulated by two peers over loopback UDP and kept
//! together by assets/components/network/ragdoll_sync.mms.
use super::rocket_motion_tests::{TestClock, Uploader, advance};
use crate::engine::{
    Universe,
    ecs::{
        ComponentId, EventSignal, SignalEmitter, World,
        component::{RagdollComponent, UdpChannelComponent},
        system::TransformSystem,
    },
};
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SOURCE: &str = r#"
    import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
    import { get_up, ragdoll_down } from "../assets/components/characters/downed.mms"
    import { shared_npc } from "../assets/components/network/npc_replication.mms"
    XR.off()
    let socket = UdpSocket.bind("__LOCAL__") {}
    socket
    let host = __HOST__
    let state = { body = null }
    if host {
        state.body = make_rooftop_player({
            prefix = "owner" avatar = "mitten" local_player = false use_xr = true use_desktop = false
        })
        state.body.root
    }
    let target = {
        npc = state.body
        alive = fn() { return state.body["downed"] == null }
        lying = fn() { if state.body["downed"] { return "back" } return null }
        health_fraction = fn() { return 1.0 }
        shield_integrity = fn() { return 0.0 }
        armed = fn() { return false }
    }
    let link = shared_npc({
        socket = socket name = "test.npc" host = host prefix = "test_npc" avatar = "mitten"
        position = [0.0, 0.0, 0.0]
        current = fn() { if host { return target } return null }
        spawn = fn() {} remove = fn() {}
    })
    link.root
    let events = T { name = "sync_test_events" }
    events
    on(events, "DataEvent", fn(event) {
        if event == "Connect" {
            link.connect(events, "__REMOTE__")
            if host { link.spawned() }
        }
        if event == "Down" && ragdoll_down(state.body, "back") { link.down("back") }
        // Something only the owner's body feels.
        if event == "Shove" {
            let p = state.body.head_target().world_trs().translation
            state.body.downed.ragdoll.push(p, [6.0, 1.0, 0.0])
        }
        if event == "Blast" {
            let p = state.body.head_target().world_trs().translation
            Damage.at(p[0] - 1.0, p[1], p[2], 1.0, 0.0).blast(8.0, 6.0, 4.0)
        }
        if event == "Up" {
            get_up(state.body)
            link.respawned()
        }
    })
"#;

fn named(scene: &Universe, label: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(label))
}

fn event(scene: &mut Universe, name: &str) {
    let target = named(scene, "sync_test_events").unwrap();
    scene.command_queue.push_event(
        target,
        EventSignal::DataEvent {
            name: name.into(),
            payload: None,
        },
    );
}

fn bone(scene: &Universe, label: &str) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, named(scene, label).unwrap()).unwrap()
}

fn apart(a: &Universe, b: &Universe, label: &str) -> f32 {
    let (a, b) = (bone(a, label), bone(b, label));
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}

fn ragdolls(scene: &Universe) -> Vec<ComponentId> {
    scene.world.ids_of::<RagdollComponent>().collect()
}

#[test]
fn a_peers_ragdoll_follows_its_owners_and_gets_up_with_it() {
    let first = UdpSocket::bind("127.0.0.1:0").unwrap();
    let second = UdpSocket::bind("127.0.0.1:0").unwrap();
    let addresses = [first.local_addr().unwrap(), second.local_addr().unwrap()];
    drop((first, second));
    let clock = Arc::new(TestClock::default());
    let load = |index: usize| {
        let source = SOURCE
            .replace("__LOCAL__", &addresses[index].to_string())
            .replace("__REMOTE__", &addresses[1 - index].to_string())
            .replace("__HOST__", if index == 0 { "true" } else { "false" });
        let mut scene = Universe::new(World::default());
        scene.systems.clock.set_driver(clock.clone());
        scene
            .load_mms_source_at_path(&source, "examples/_ragdoll_sync_test.mms")
            .unwrap();
        scene
    };
    let mut scenes = [load(0), load(1)];
    let mut uploaders = [Uploader::default(), Uploader::default()];
    let mut step = |scenes: &mut [Universe; 2]| {
        for (scene, uploader) in scenes.iter_mut().zip(&mut uploaders) {
            advance(scene, &clock);
            scene.systems.prepare_render(
                &mut scene.world,
                &mut scene.visuals,
                &mut scene.render_assets,
                uploader,
                &mut scene.command_queue,
            );
        }
        // Loopback datagrams arrive on their own time.
        std::thread::sleep(Duration::from_millis(1));
    };
    for _ in 0..3 {
        step(&mut scenes);
    }
    for scene in &mut scenes {
        event(scene, "Connect");
    }
    let ready = |scene: &Universe| {
        scene.world.all_components().any(|id| {
            scene
                .world
                .get_component_by_id_as::<UdpChannelComponent>(id)
                .is_some_and(|channel| channel.channel_name == "test.npc.ragdoll" && channel.ready)
        })
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    while !(scenes.iter().all(ready)
        && scenes.iter().all(|scene| named(scene, "J_Bip_C_Hips").is_some()))
    {
        assert!(Instant::now() < deadline, "the channel or a body never got ready");
        step(&mut scenes);
    }
    for _ in 0..60 {
        step(&mut scenes);
    }

    event(&mut scenes[0], "Down");
    for _ in 0..60 {
        step(&mut scenes);
    }
    for scene in &scenes {
        let bodies = ragdolls(scene);
        assert_eq!(bodies.len(), 1, "both peers simulate the body");
        let ragdoll = scene
            .world
            .get_component_by_id_as::<RagdollComponent>(bodies[0])
            .unwrap();
        assert_eq!(ragdoll.diagnostic, None);
    }

    let before = bone(&scenes[0], "J_Bip_C_Hips");
    event(&mut scenes[0], "Shove");
    for _ in 0..240 {
        step(&mut scenes);
    }
    let after = bone(&scenes[0], "J_Bip_C_Hips");
    assert!((after[0] - before[0]).abs() > 0.3, "the shove moved the owner's body: {before:?} {after:?}");
    for label in ["J_Bip_C_Hips", "J_Bip_C_Head", "J_Bip_L_UpperArm", "J_Bip_R_UpperArm"] {
        let gap = apart(&scenes[0], &scenes[1], label);
        assert!(gap < 0.15, "{label} is {gap} m from the owner's");
    }

    // Both come to rest well before the 8 s limit would stop them.
    let resting = |scene: &Universe| {
        let body = ragdolls(scene)[0];
        scene
            .world
            .get_component_by_id_as::<RagdollComponent>(body)
            .unwrap()
            .frozen
    };
    let mut frames = 0;
    while !scenes.iter().all(resting) {
        frames += 1;
        assert!(frames < 480, "the bodies never came to rest");
        step(&mut scenes);
    }
    // A blast only the owner's body feels wakes it, and the peer's follows.
    let lying = bone(&scenes[0], "J_Bip_C_Hips");
    event(&mut scenes[0], "Blast");
    for _ in 0..30 {
        step(&mut scenes);
    }
    assert!(!resting(&scenes[0]), "the blast left the owner's body asleep");
    for _ in 0..720 {
        step(&mut scenes);
    }
    let thrown = bone(&scenes[0], "J_Bip_C_Hips");
    assert!((thrown[0] - lying[0]).abs() > 0.3, "the blast moved it: {lying:?} {thrown:?}");
    assert!(scenes.iter().all(resting), "both rest again");
    let gap = apart(&scenes[0], &scenes[1], "J_Bip_C_Hips");
    assert!(gap < 0.15, "after the blast the hips are {gap} m from the owner's");

    event(&mut scenes[0], "Up");
    for _ in 0..60 {
        step(&mut scenes);
    }
    assert!(scenes.iter().all(|scene| ragdolls(scene).is_empty()), "both got up");
}

/// One player's machine and the peer's copy of them (peer_ragdoll.mms).
const PLAYER_SOURCE: &str = r#"
    import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
    import { get_up, ragdoll_down } from "../assets/components/characters/downed.mms"
    import { peer_ragdoll } from "../assets/components/network/peer_ragdoll.mms"
    XR.off()
    let socket = UdpSocket.bind("__LOCAL__") {}
    socket
    let owner = __HOST__
    let body = make_rooftop_player({
        prefix = "player" avatar = "mitten" local_player = false use_xr = true use_desktop = false
    })
    body.root
    let nobody = {}
    let local = nobody
    if owner { local = body }
    let root = T { name = "sync_test_events" }
    root
    let ragdolls = peer_ragdoll({ socket = socket local = local root = root
        remote = fn() -> any { if owner { return null } return body } on_down = fn() {} })
    let beat = { elapsed = 0.0 }
    on_global("FrameTick", fn(event) {
        beat.elapsed = beat.elapsed + event.dt_sec
        if beat.elapsed < 0.05 { return }
        beat.elapsed = 0.0
        ragdolls.beat()
    })
    on(root, "DataEvent", fn(event) {
        if event == "Connect" { ragdolls.connect(root, "__REMOTE__") }
        if event == "Down" { ragdoll_down(body, "back") }
        if event == "Up" { get_up(body) }
    })
"#;

#[test]
fn a_players_death_falls_and_gets_up_on_the_peers_machine_too() {
    let first = UdpSocket::bind("127.0.0.1:0").unwrap();
    let second = UdpSocket::bind("127.0.0.1:0").unwrap();
    let addresses = [first.local_addr().unwrap(), second.local_addr().unwrap()];
    drop((first, second));
    let clock = Arc::new(TestClock::default());
    let mut scenes = [0, 1].map(|index: usize| {
        let source = PLAYER_SOURCE
            .replace("__LOCAL__", &addresses[index].to_string())
            .replace("__REMOTE__", &addresses[1 - index].to_string())
            .replace("__HOST__", if index == 0 { "true" } else { "false" });
        let mut scene = Universe::new(World::default());
        scene.systems.clock.set_driver(clock.clone());
        scene
            .load_mms_source_at_path(&source, "examples/_peer_ragdoll_test.mms")
            .unwrap();
        scene
    });
    let mut uploaders = [Uploader::default(), Uploader::default()];
    let mut step = |scenes: &mut [Universe; 2]| {
        for (scene, uploader) in scenes.iter_mut().zip(&mut uploaders) {
            advance(scene, &clock);
            scene.systems.prepare_render(
                &mut scene.world,
                &mut scene.visuals,
                &mut scene.render_assets,
                uploader,
                &mut scene.command_queue,
            );
        }
        std::thread::sleep(Duration::from_millis(1));
    };
    step(&mut scenes);
    for scene in &mut scenes {
        event(scene, "Connect");
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while !scenes
        .iter()
        .all(|scene| named(scene, "J_Bip_C_Hips").is_some())
    {
        assert!(Instant::now() < deadline, "a body never loaded");
        step(&mut scenes);
    }
    for _ in 0..90 {
        step(&mut scenes);
    }

    // Twice: the second death must not be taken for a repeat of the first.
    for death in 1..=2 {
        event(&mut scenes[0], "Down");
        for _ in 0..240 {
            step(&mut scenes);
        }
        for scene in &scenes {
            assert_eq!(ragdolls(scene).len(), 1, "death {death}: both bodies fall");
        }
        for label in ["J_Bip_C_Hips", "J_Bip_C_Head"] {
            let gap = apart(&scenes[0], &scenes[1], label);
            assert!(gap < 0.15, "death {death}: {label} is {gap} m from the owner's");
        }
        event(&mut scenes[0], "Up");
        for _ in 0..60 {
            step(&mut scenes);
        }
        assert!(
            scenes.iter().all(|scene| ragdolls(scene).is_empty()),
            "death {death}: both got up"
        );
    }
}
