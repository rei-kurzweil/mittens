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
