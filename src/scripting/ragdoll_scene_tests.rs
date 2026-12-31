use super::display_car_tests::wait_for_material_compilation;
use super::rocket_motion_tests::{TestClock, Uploader, advance};
use crate::engine::{
    Universe,
    ecs::{
        ComponentId, EventSignal, SignalEmitter, World,
        component::{AvatarControlComponent, RagdollComponent, TransformComponent},
        system::TransformSystem,
    },
};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn named(world: &World, name: &str) -> ComponentId {
    world
        .all_components()
        .find(|&id| world.component_label(id) == Some(name))
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn impact_scene(local_player: bool) -> (Universe, Arc<TestClock>, Uploader) {
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    let source = r#"
            import { make_rooftop_player } from "../assets/components/characters/rooftop_player.mms"
            import { player_ragdoll_hooks } from "../assets/components/characters/downed.mms"
            import { shared_player_health } from "../assets/components/network/shared_player_health.mms"
            import { apply_machine_pistol_impact } from "../assets/components/weapons/ship_machine_pistol.mms"
            XR.off()
            T.position(0.0, -0.5, 0.0) { Zone.cube([10.0, 0.5, 10.0]) { Collidable.static() } }
            let player = make_rooftop_player({
                prefix = "raider" avatar = "mitten" local_player = false
                use_xr = false use_desktop = true physics = true show_health = true
            })
            player.locomotion
            let down = player_ragdoll_hooks(player, null)
            let health = shared_player_health(null)
            health.root
            health.bind(player.health, player.health, null)
            health.bind_death(fn(local) { if local { down.down() } })
            let events = T { name = "ragdoll_test_events" }
            events
            on(events, "DataEvent", fn(event) {
                if event == "Down" { health.kill_local() }
                if event == "Up" { down.up() }
                if event == "Bullet" {
                    let p = player.head_target().world_trs().translation
                    apply_machine_pistol_impact(p, 3.0, [-1.0, 0.0, 0.0, 1.0])
                }
                if event == "Blast" {
                    let p = player.head_target().world_trs().translation
                    Damage.at(p[0] - 1.0, p[1], p[2], 1.0, 0.0).blast(8.0, 6.0, 4.0)
                }
            })
            "#;
    let source = source.replace(
        "local_player = false",
        &format!("local_player = {local_player}"),
    );
    scene
        .load_mms_source_at_path(&source, "examples/_ragdoll_floor_test.mms")
        .unwrap();
    let avatar = named(&scene.world, "raider_avatar");
    let mut uploader = Uploader::default();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !scene
        .world
        .get_component_by_id_as::<AvatarControlComponent>(avatar)
        .unwrap()
        .capsule_ready
    {
        assert!(
            Instant::now() < deadline,
            "raider capsule did not initialize"
        );
        advance(&mut scene, &clock);
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    wait_for_material_compilation(&scene.visuals);
    for _ in 0..30 {
        advance(&mut scene, &clock);
    }
    (scene, clock, uploader)
}

#[test]
fn ttc_raider_falls_and_takes_local_weapon_damage_after_respawn() {
    use crate::engine::ecs::component::TextComponent;

    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(
            r#"
            import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
            import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
            import { subway_mitten_raiders } from "../assets/components/towns/subway_mitten_raiders.mms"
            import { launch_plasma_bolt } from "../assets/components/projectiles/plasma_bolt.mms"
            import { laser } from "../assets/components/laser.mms"
            XR.off()
            T.position(0.0, -0.5, 0.0) { Zone.cube([15.0, 0.5, 15.0]) { Collidable.static() } }
            let control = subway_control_state({ host = true doors = [] cameras = 0 monitors = 0 })
            let train = T {}
            control.root
            train
            let start = [0.0, 0.0, -3.0]
            let squad = subway_mitten_raiders({
                layout = subway_loop_layout() control = control host = true
                spawn_spots = [start, start, start, start]
                train = { root = train } respawn_seconds = 11.0 ragdoll_deaths = true
                hostiles = fn() -> any { return [] }
            })
            squad.root
            control.add_mitten()
            let gun = laser({ name = "raider_test_laser" length = 10.0 })
            let events = T { name = "raider_test_events" }
            let health = Text { name = "raider_test_health" "" }
            let shield = Text { name = "raider_test_shield" "" }
            T { events health shield }
            on(events, "DataEvent", fn(event) {
                let raider = squad.train_target(0)
                if event == "Pistol" || event == "Plasma" {
                    let c = raider.center()
                    let aim = { translation = [c[0], c[1], c[2] + 2.0]
                        rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] }
                    if event == "Pistol" { gun.launch({ pose = aim on_hit = squad.pistol_hit }) }
                    else { launch_plasma_bolt({ pose = aim on_hit = squad.plasma_hit }) }
                }
                if event == "Kill" {
                    raider.npc.root.set_translation([0.0, 3.0, -3.0], "world")
                    raider.npc.velocity.reset()
                    let c = [0.0, 3.96, -3.0]
                    squad.rocket_splash(c)
                    squad.rocket_splash(c)
                }
                if event == "Read" {
                    health.set_text("" + raider.health_fraction())
                    shield.set_text("" + raider.shield_integrity())
                }
            })
            "#,
            "examples/_ttc_raider_damage_test.mms",
        )
        .unwrap();
    let events = named(&scene.world, "raider_test_events");
    let send = |scene: &mut Universe, name: &str| {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: name.into(),
                payload: None,
            },
        );
        advance(scene, &clock);
    };
    let mut uploader = Uploader::default();
    let mut ready = |scene: &mut Universe| {
        let avatar = named(&scene.world, "subway_mitten_0_avatar");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !scene
            .world
            .get_component_by_id_as::<AvatarControlComponent>(avatar)
            .unwrap()
            .capsule_ready
        {
            assert!(Instant::now() < deadline, "raider capsule did not initialize");
            advance(scene, &clock);
            scene.systems.prepare_render(
                &mut scene.world,
                &mut scene.visuals,
                &mut scene.render_assets,
                &mut uploader,
                &mut scene.command_queue,
            );
        }
        for _ in 0..30 {
            advance(scene, &clock);
        }
        avatar
    };
    let read = |scene: &mut Universe, name| {
        send(scene, "Read");
        scene
            .world
            .get_component_by_id_as::<TextComponent>(named(&scene.world, name))
            .unwrap()
            .text
            .parse::<f32>()
            .unwrap()
    };
    let fire = |scene: &mut Universe, weapon| {
        send(scene, weapon);
        for _ in 0..50 {
            advance(scene, &clock);
        }
        read(scene, "raider_test_shield")
    };

    let first = ready(&mut scene);
    assert_eq!(read(&mut scene, "raider_test_shield"), 100.0);
    assert!(fire(&mut scene, "Pistol") < 100.0);
    send(&mut scene, "Kill");
    let head = named(&scene.world, "subway_mitten_0_head_target");
    for _ in 0..1050 {
        advance(&mut scene, &clock);
    }
    assert_eq!(read(&mut scene, "raider_test_health"), 0.0);
    let ragdoll = scene
        .world
        .all_components()
        .find_map(|id| scene.world.get_component_by_id_as::<RagdollComponent>(id))
        .expect("the raider should ragdoll on death");
    assert!(ragdoll.frozen, "{:?}", ragdoll.diagnostic);
    let head_y = TransformSystem::world_position(&scene.world, head).unwrap()[1];
    assert!(head_y < 0.5, "raider head settled at {head_y} m");

    for _ in 0..310 {
        advance(&mut scene, &clock);
    }
    assert_ne!(ready(&mut scene), first, "respawn should replace the old rig");
    assert_eq!(read(&mut scene, "raider_test_health"), 1.0);
    assert_eq!(read(&mut scene, "raider_test_shield"), 100.0);
    let after_pistol = fire(&mut scene, "Pistol");
    assert!(after_pistol < 100.0);
    assert_eq!(fire(&mut scene, "Plasma"), after_pistol - 20.0);
    wait_for_material_compilation(&scene.visuals);
}

#[test]
fn lethal_bullet_impacts_a_local_player_ragdoll() {
    let (mut scene, clock, mut uploader) = impact_scene(true);
    let ragdoll = shoot_before_death(&mut scene, &clock, &mut uploader);
    let component = scene
        .world
        .get_component_by_id_as::<RagdollComponent>(ragdoll)
        .unwrap();
    assert!(
        component.velocity[0] > 0.01,
        "lethal shot: {:?}",
        component.velocity
    );
}

/// The capsule hangs from the falling head: its contacts used to push the
/// player's root up out of the floor for as long as the body moved.
#[test]
fn a_falling_players_root_waits_where_they_stood() {
    let (mut scene, clock, mut uploader) = impact_scene(true);
    let root = named(&scene.world, "raider_root");
    let height = |scene: &Universe| TransformSystem::world_position(&scene.world, root).unwrap()[1];
    let standing = height(&scene);
    let ragdoll = shoot_before_death(&mut scene, &clock, &mut uploader);
    for frame in 0..1000 {
        let status = scene
            .world
            .get_component_by_id_as::<RagdollComponent>(ragdoll)
            .unwrap();
        if status.frozen {
            return;
        }
        let y = height(&scene);
        assert!(
            (y - standing).abs() < 0.1,
            "frame {frame}: root went from {standing} m to {y} m"
        );
        advance(&mut scene, &clock);
    }
    panic!("ragdoll did not freeze");
}

/// A player's fallen body collides as a crawling one. Getting up used to put
/// the standing capsule back at the crawling height, half in the floor, which
/// lifted the player into the air for good.
#[test]
fn a_player_who_gets_up_stands_on_the_floor() {
    let (mut scene, clock, mut uploader) = impact_scene(true);
    let root = named(&scene.world, "raider_root");
    let avatar = named(&scene.world, "raider_avatar");
    let height = |scene: &Universe| TransformSystem::world_position(&scene.world, root).unwrap()[1];
    let crawling = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<AvatarControlComponent>(avatar)
            .unwrap()
            .capsule_crawling
    };
    let standing = height(&scene);
    let ragdoll = shoot_before_death(&mut scene, &clock, &mut uploader);
    let frozen = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<RagdollComponent>(ragdoll)
            .unwrap()
            .frozen
    };
    for _ in 0..1000 {
        if frozen(&scene) {
            break;
        }
        advance(&mut scene, &clock);
    }
    assert!(frozen(&scene), "ragdoll did not freeze");
    assert!(crawling(&scene), "the fallen body should use the crawling collider");
    let events = named(&scene.world, "ragdoll_test_events");
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: "Up".into(),
            payload: None,
        },
    );
    for _ in 0..180 {
        advance(&mut scene, &clock);
    }
    assert!(!crawling(&scene), "still crawling after getting up");
    let y = height(&scene);
    assert!((y - standing).abs() < 0.05, "stood at {standing} m, got up at {y} m");
}

#[test]
fn fallen_mitten_stays_on_the_floor_after_freezing() {
    let (mut scene, clock, mut uploader) = impact_scene(false);
    let avatar = named(&scene.world, "raider_avatar");
    let head = named(&scene.world, "raider_head_target");
    let events = named(&scene.world, "ragdoll_test_events");
    let capsule = scene
        .world
        .get_component_by_id_as::<AvatarControlComponent>(avatar)
        .unwrap()
        .capsule_transform_id
        .unwrap();
    let capsule_y = |scene: &Universe| {
        scene
            .world
            .get_component_by_id_as::<TransformComponent>(capsule)
            .unwrap()
            .transform
            .translation[1]
    };
    let standing_capsule_y = capsule_y(&scene);
    let ragdoll = shoot_before_death(&mut scene, &clock, &mut uploader);
    let head_y = |scene: &Universe| TransformSystem::world_position(&scene.world, head).unwrap()[1];
    let mut frozen_at = None;
    for _ in 0..1000 {
        advance(&mut scene, &clock);
        let status = scene
            .world
            .get_component_by_id_as::<RagdollComponent>(ragdoll)
            .unwrap();
        assert!(status.diagnostic.is_none(), "{:?}", status.diagnostic);
        if status.frozen {
            frozen_at = Some(head_y(&scene));
            break;
        }
    }
    let frozen_at = frozen_at.expect("ragdoll did not freeze");
    assert!(frozen_at < 0.4, "head never reached the floor: {frozen_at}");
    for _ in 0..120 {
        advance(&mut scene, &clock);
    }
    let after_handoff = head_y(&scene);
    assert!(
        (after_handoff - frozen_at).abs() < 0.03,
        "fallen head moved from {frozen_at} m to {after_handoff} m after freezing"
    );
    for (event, expected_speed) in [("Bullet", 0.01), ("Blast", 1.0)] {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: event.into(),
                payload: None,
            },
        );
        advance(&mut scene, &clock);
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            &mut uploader,
            &mut scene.command_queue,
        );
        advance(&mut scene, &clock);
        let status = scene
            .world
            .get_component_by_id_as::<RagdollComponent>(ragdoll)
            .unwrap();
        assert!(!status.frozen, "{event} left the ragdoll frozen");
        assert!(
            status.velocity[0] > expected_speed,
            "{event}: {:?}",
            status.velocity
        );
        scene
            .world
            .get_component_by_id_as_mut::<RagdollComponent>(ragdoll)
            .unwrap()
            .freeze();
        advance(&mut scene, &clock);
        assert!(
            scene
                .world
                .get_component_by_id_as::<RagdollComponent>(ragdoll)
                .unwrap()
                .frozen
        );
    }
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: "Up".into(),
            payload: None,
        },
    );
    for _ in 0..4 {
        advance(&mut scene, &clock);
    }
    assert!(scene.world.ids_of::<RagdollComponent>().next().is_none());
    assert_eq!(capsule_y(&scene), standing_capsule_y);
}

fn shoot_before_death(
    scene: &mut Universe,
    clock: &TestClock,
    uploader: &mut Uploader,
) -> ComponentId {
    let events = named(&scene.world, "ragdoll_test_events");
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: "Bullet".into(),
            payload: None,
        },
    );
    advance(scene, clock);
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        uploader,
        &mut scene.command_queue,
    );
    assert!(scene.world.ids_of::<RagdollComponent>().next().is_none());
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: "Down".into(),
            payload: None,
        },
    );
    for _ in 0..5 {
        advance(scene, clock);
    }
    scene.world.ids_of::<RagdollComponent>().next().unwrap()
}
