use super::{Universe, click, labelled, pump_settings_callbacks};
use crate::engine::ecs::component::{
    AmbientLightComponent, CollidableComponent, TransformComponent,
};
use crate::engine::ecs::system::{TransformSystem, static_contact_system::StaticContactSystem};
use crate::engine::ecs::{
    CommandQueue, ComponentId, EventSignal, IntentValue, Signal, SignalEmitter, World,
};

fn translation(scene: &Universe, id: ComponentId) -> [f32; 3] {
    scene
        .get_component_by_id_as::<TransformComponent>(id)
        .unwrap()
        .translation()
}

#[test]
fn ttc_override_slider_brakes_through_neutral_to_reverse() {
    use crate::engine::ecs::component::{PathConstraintComponent, SliderComponent};

    let source = concat!(
        include_str!("../../assets/components/ttc_line_1_route.mms"),
        r#"
        let frame = T { name = "override_test_frame" }
        let track = Path.spacing(0.5) { points([[0.0, 0.0, 0.0], [0.0, 0.0, 240.0]]) }
        frame
        frame.attach(track)
        line_1_train("override_test", frame, [
            { d = 20.0 left = false right = true label = "Union" },
            { d = 220.0 left = true right = false label = "Finch" }
        ], track, 120.0, null, true).root
        "#
    );
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(source, "assets/components/_ttc_override_test.mms")
        .unwrap();
    crate::scripting::display_car_tests::wait_for_material_compilation(&scene.visuals);
    let slider = labelled(&scene, "override_test_engineer_console_throttle");
    let slider_def = scene.get_component_by_id_as::<SliderComponent>(slider).unwrap();
    assert_eq!((slider_def.min(), slider_def.value(), slider_def.max()), (-1.0, 0.0, 1.0));
    labelled(&scene, "override_test_engineer_console_throttle_neutral");
    let button = labelled(&scene, "override_test_engineer_console_override");
    click(&mut scene, button);

    let rail = labelled(&scene, "override_test_train_rail");
    let tick = |scene: &mut Universe| {
        scene.command_queue.push_event(
            ComponentId::default(),
            EventSignal::FrameTick { dt_sec: 0.1 },
        );
        pump_settings_callbacks(scene);
        crate::engine::ecs::system::path_constraint_system::step(&mut scene.world, 0.1);
        let rail = scene.get_component_by_id_as::<PathConstraintComponent>(rail).unwrap();
        (rail.s, rail.speed * rail.direction)
    };
    let throttle = |scene: &mut Universe, value| {
        scene.command_queue.push_event(slider, EventSignal::SliderChanged { slider, value });
        pump_settings_callbacks(scene);
    };
    assert_eq!(tick(&mut scene), (120.0, 0.0));
    throttle(&mut scene, 0.5);
    for _ in 0..20 {
        tick(&mut scene);
    }
    let (position, forward) = tick(&mut scene);
    assert!(position > 120.0 && forward > 0.0);

    throttle(&mut scene, -0.5);
    let (braking_position, braking) = tick(&mut scene);
    assert!(braking_position > position && braking > 0.0 && braking < forward);
    assert!((0..40).any(|_| tick(&mut scene).1 < 0.0));
    throttle(&mut scene, 0.0);
    assert!((0..40).any(|_| tick(&mut scene).1 == 0.0));
    let stopped = tick(&mut scene);
    assert_eq!(tick(&mut scene), stopped);
}

#[test]
fn ttc_concourse_rocket_supply_waits_for_the_player() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { concourse_rockets } from "../assets/components/ttc/concourse_rockets.mms"
            let player = T { name = "supply_test_player" }
            let frame = T { name = "supply_test_frame" }
            T { player frame }
            concourse_rockets({
                concourse = { frame = frame region = [[0.0, 7.5, 0.0], [5.0, 1.7, 5.0], 0.0]
                    supply_at = [-4.4, 6.0, 0.0] }
                player = player pointers = [] grips = [] socket = null rank = 1.0 mounts = null
                can_fire = null on_explosion = null
            })
            "#,
            "examples/_ttc_concourse_supply_test.mms",
        )
        .unwrap();
    let trigger = labelled(&scene, "ttc_union_concourse_supply_trigger");
    let player = labelled(&scene, "supply_test_player");
    let other = labelled(&scene, "supply_test_frame");
    let enter = |scene: &mut Universe, movement_target| {
        scene.command_queue.push_event(
            trigger,
            EventSignal::ZoneEntered {
                zone: trigger,
                other_zone: ComponentId::default(),
                collidable: ComponentId::default(),
                movement_target,
                movement_target_offset: [0.0; 3],
            },
        );
        pump_settings_callbacks(scene);
    };
    let supply_count = |scene: &Universe, name: &str| {
        scene
            .world
            .all_components()
            .filter(|&id| scene.world.component_label(id).is_some_and(|label| label.ends_with(name)))
            .count()
    };
    assert_eq!(supply_count(&scene, "_rocket_supply"), 0);
    enter(&mut scene, other);
    assert_eq!(supply_count(&scene, "_rocket_supply"), 0);
    enter(&mut scene, player);
    crate::scripting::display_car_tests::wait_for_material_compilation(&scene.visuals);
    assert_eq!(supply_count(&scene, "_rocket_crate"), 1);
    for i in 0..2 {
        assert_eq!(supply_count(&scene, &format!("_launcher_{i}_grip")), 1);
        for j in 0..5 {
            assert_eq!(supply_count(&scene, &format!("_round_{i}_{j}_stock")), 1);
        }
    }
    enter(&mut scene, player);
    assert_eq!(supply_count(&scene, "_rocket_supply"), 1);
}

#[test]
fn ttc_train_contact_scales_damage_and_truck_blast_with_speed() {
    use crate::engine::ecs::component::TextComponent;

    for (speed, z, rockets) in [
        (0.0, 5.1, 0.0),
        (10.4, 5.1, 1.0),
        (20.8, 5.1, 2.0),
        (-10.4, -5.1, 1.0),
        (10.4, 0.0, 0.5),
        (20.8, 0.0, 1.0),
    ] {
        let mut scene = Universe::new(World::default());
        let source = format!(
            r#"
            import {{ train_strikes }} from "../assets/components/trains/train_strikes.mms"
            let car = T {{}}
            let player = Text {{ name = "player_damage" "0" }}
            let npc = Text {{ name = "npc_damage" "0" }}
            let shield = Text {{ name = "shield_damage" "0" }}
            car
            T {{ player npc shield }}
            let train = {{ cars = [{{ root = car length = 10.0 width = 2.0 floor_top = 1.0 roof_top = 3.0 }}]
                max_speed = 20.8 velocity = fn() -> f32 {{ return {speed} }}
                following = fn() -> bool {{ return false }} }}
            let strikes = train_strikes({{ name = "test_strikes" socket = null train = train }})
            strikes.add_player(fn() -> vec3 {{ return [0.0, 0.0, {z}] }},
                fn(points: f32) {{ player.set_text("" + points) }})
            strikes.add_trucks({{ slot_count = 1 truck_pose = fn(index: f32) -> any {{
                return {{ translation = [0.0, 0.0, {z}] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] }}
            }} }})
            let raider = {{ alive = fn() -> bool {{ return true }}
                center = fn() -> vec3 {{ return [0.0, 0.96, {z}] }}
                shield_integrity = fn() -> f32 {{ return 150.0 }}
                take_damage = fn(points: f32, integrity: f32) {{
                    npc.set_text("" + points)
                    shield.set_text("" + integrity)
                }} }}
            let squad = {{ train_target = fn(index: f32) -> any {{
                if index == 2 {{ return raider }}
                return null
            }} }}
            strikes.add_raiders(fn() -> any {{ return squad }})
            "#
        );
        scene
            .load_mms_source_at_path(&source, "examples/_ttc_strike_test.mms")
            .unwrap();
        scene.command_queue.push_event(
            ComponentId::default(),
            EventSignal::FrameTick { dt_sec: 1.0 / 60.0 },
        );
        pump_settings_callbacks(&mut scene);
        crate::scripting::display_car_tests::wait_for_material_compilation(&scene.visuals);

        let read_damage = |name| {
            scene
                .world
                .get_component_by_id_as::<TextComponent>(labelled(&scene, name))
                .unwrap()
                .text
                .parse::<f32>()
                .unwrap()
        };
        let near = |actual: f32, expected: f32| {
            assert!(
                (actual - expected).abs() < 0.001,
                "{speed} m/s at z={z}: {actual} vs {expected}"
            );
        };
        near(read_damage("player_damage"), 6.0 * rockets);
        near(read_damage("npc_damage"), 5.88 * rockets);
        near(read_damage("shield_damage"), 60.0 * rockets);

        let impacts = scene.world.take_queued_damage();
        if rockets == 0.0 {
            assert!(impacts.is_empty());
        } else {
            assert_eq!(impacts.len(), 1);
            near(impacts[0].amount, 9.6 * rockets);
            let blast = impacts[0].blast.unwrap();
            near(blast.speed, 7.0 * rockets);
            near(blast.spin, 4.0 * rockets);
        }
    }
}

#[test]
fn ttc_line_1_serves_every_platform_in_both_directions() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
        import { ttc_line_1 } from "../assets/components/ttc_line_1_route.mms"
        let ambient = AL.rgb(0.22, 0.21, 0.20) { name = "test_line_ambient" }
        ambient
        ttc_line_1({ name = "test_line" ambient = ambient }).root
        "#,
            "examples/_ttc_route_test.mms",
        )
        .unwrap();
    crate::scripting::display_car_tests::wait_for_material_compilation(&scene.visuals);

    let graph = labelled(&scene, "test_line_rooms");
    let eglinton = labelled(&scene, "test_line_eglinton_room");
    let outdoor = labelled(&scene, "test_line_north_tunnel_10_room");
    let sky = labelled(&scene, "test_line_davisville_trench_night_sky");
    let ambient = labelled(&scene, "test_line_ambient");
    assert!(scene.world.render_hidden_roots().any(|id| id == sky));
    for (from, to, rgb) in [
        (eglinton, outdoor, [0.20, 0.29, 0.46]),
        (outdoor, eglinton, [0.22, 0.21, 0.20]),
    ] {
        scene.command_queue.push_event(
            graph,
            EventSignal::RoomChanged {
                graph,
                from: Some(from),
                to,
            },
        );
        pump_settings_callbacks(&mut scene);
        assert_eq!(
            scene.world.render_hidden_roots().any(|id| id == sky),
            to != outdoor
        );
        assert_eq!(
            scene
                .get_component_by_id_as::<AmbientLightComponent>(ambient)
                .unwrap()
                .rgb,
            rgb
        );
    }

    let east = labelled(&scene, "test_line_union_station_east");
    let west = labelled(&scene, "test_line_union_station_west");
    let mut room_system = crate::engine::ecs::system::room_system::RoomSystem::default();
    let mut room_events = CommandQueue::new();
    for (point, hidden) in [
        ([8.0, 1.6, 0.0], [false, true]),
        ([1.0, 1.6, 53.0], [false, false]),
        ([0.0, 1.6, 0.0], [true, false]),
        ([-1.0, 1.6, -53.0], [false, false]),
    ] {
        room_system.tick(&mut scene.world, Some(point), 0.0, &mut room_events);
        assert_eq!(
            [east, west].map(|id| scene.world.room_hidden_under(id)),
            hidden,
            "{point:?}"
        );
    }

    // (station, outer track index, left platform, right platform)
    let stations = [
        ("union", 1, false, true),
        ("king", 1, false, true),
        ("queen", 1, false, true),
        ("tmu", 1, false, true),
        ("college", 1, false, true),
        ("wellesley", 1, false, true),
        ("bloor_yonge", 1, false, true),
        ("rosedale", 1, false, true),
        ("summerhill", 1, false, true),
        ("st_clair", 1, false, true),
        ("davisville", 2, false, true),
        ("eglinton", 1, true, false),
        ("lawrence", 1, true, false),
        ("york_mills", 1, true, false),
        ("sheppard_yonge", 1, true, true),
        ("north_york_centre", 1, false, true),
        ("finch", 1, true, false),
    ];
    let train = labelled(&scene, "test_line_train_car_1");
    let left_leaf = labelled(&scene, "test_line_train_car_1_door_-1_-3.75_left");
    let right_leaf = labelled(&scene, "test_line_train_car_1_door_1_-3.75_left");
    let mut observed = [train, left_leaf, right_leaf].map(|id| translation(&scene, id));
    // The script opens the doors with transform intents and commands the
    // train's PathConstraint, which moves the car. Run just those two,
    // without updating the entire station scene for each simulated second.
    let mut tick = |scene: &mut Universe, dt_sec| {
        scene.systems.rx.begin_frame();
        scene.systems.rx.dispatch_event_handlers(
            &mut scene.world,
            &Signal::event(ComponentId::default(), EventSignal::FrameTick { dt_sec }),
        );
        let mut session = scene.runtime_spec_session.take().unwrap();
        let mut intents = Vec::new();
        let errors = session.service_callbacks_with_host(scene.mittens_host(&mut intents));
        scene.runtime_spec_session = Some(session);
        assert!(errors.is_empty(), "{errors:?}");
        for intent in intents {
            if let IntentValue::UpdateTransform {
                component_id,
                translation,
                ..
            } = intent
                && let Some(index) = [train, left_leaf, right_leaf]
                    .iter()
                    .position(|&id| id == component_id)
            {
                observed[index] = translation;
            }
        }
        crate::engine::ecs::system::path_constraint_system::step(&mut scene.world, dt_sec);
        observed[0] = translation(scene, train);
        observed
    };
    for &(station, track, left, right) in stations
        .iter()
        .chain(stations[..stations.len() - 1].iter().rev())
    {
        let track = labelled(
            &scene,
            &format!("test_line_{station}_station_track_{track}_electric_track_lod"),
        );
        let track = TransformSystem::world_model(&scene.world, track).unwrap()[3];
        // The longest gap is under 3 km at 20.8 m/s, after a 30 s stop.
        let mut poses = tick(&mut scene, 1.0);
        for _ in 0..300 {
            if poses[1][0] < -0.65 || poses[2][0] < -0.65 {
                break;
            }
            poses = tick(&mut scene, 1.0);
        }
        let [position, left_leaf, right_leaf] = poses;
        assert!(
            (position[0] - track[0]).abs() < 0.05 && (position[2] - track[2]).abs() < 0.05,
            "{station}: {position:?} vs {track:?}"
        );
        assert_eq!(left_leaf[0] < -0.65, left, "{station}: left");
        assert_eq!(right_leaf[0] < -0.65, right, "{station}: right");
        // They close again before it leaves.
        let mut closed = false;
        for _ in 0..40 {
            let [now, left_leaf, right_leaf] = tick(&mut scene, 1.0);
            assert_eq!(now, position, "{station}: left with its doors open");
            closed = left_leaf[0] == 0.0 && right_leaf[0] == 0.0;
            if closed {
                break;
            }
        }
        assert!(closed, "{station}: doors stayed open");
    }
}

#[test]
fn ttc_closed_doors_contact_both_inside_and_outside_the_car() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
        import { subway_car } from "../assets/components/trains/subway_car.mms"
        let car = subway_car({ name = "test_car" doors = true })
        car.root
        let control = T { name = "open_doors" }
        control
        on(control, "Click", fn(event) {
            car.set_doors(-1.0, 1.0)
            car.set_doors(1.0, 1.0)
        })
        T.position(-1.6, 1.4, 3.75) {
            name = "outside_left"
            Zone.sphere(0.18) { Collidable.slide().response("read_only") {} }
        }
        T.position(1.6, 1.4, 3.75) {
            name = "outside_right"
            Zone.sphere(0.18) { Collidable.slide().response("read_only") {} }
        }
        T.position(-1.3, 1.4, 3.75) {
            name = "inside_left"
            Zone.sphere(0.18) { Collidable.slide().response("read_only") {} }
        }
        T.position(1.3, 1.4, 3.75) {
            name = "inside_right"
            Zone.sphere(0.18) { Collidable.slide().response("read_only") {} }
        }
        "#,
            "examples/_ttc_door_test.mms",
        )
        .unwrap();
    crate::scripting::display_car_tests::wait_for_material_compilation(&scene.visuals);

    let deck = labelled(&scene, "test_car_deck_context");
    let probes = [
        "outside_left",
        "outside_right",
        "inside_left",
        "inside_right",
    ]
    .map(|name| labelled(&scene, name));
    let zones = probes.map(|probe| scene.world.find_component(probe, "Zone").unwrap());
    for zone in zones {
        let collider = scene.world.find_component(zone, "Collidable").unwrap();
        scene
            .world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap()
            .mover_only = true;
    }
    let mut contacts = StaticContactSystem::default();
    for &probe in &probes[2..] {
        contacts.set_outbound_context(probe, Some(deck));
    }
    let query_contacts = |contacts: &mut StaticContactSystem, scene: &mut Universe| {
        contacts.tick(&mut scene.world);
        probes.map(|probe| {
            let zone = scene.world.find_component(probe, "Zone").unwrap();
            contacts
                .contacts()
                .iter()
                .any(|contact| contact.zone == zone)
        })
    };
    assert_eq!(query_contacts(&mut contacts, &mut scene), [true; 4]);
    let control = labelled(&scene, "open_doors");
    click(&mut scene, control);
    for side in [-1, 1] {
        let leaf = labelled(&scene, &format!("test_car_door_{side}_3.75_left"));
        assert!(translation(&scene, leaf)[0] < -0.65, "leaf on side {side}");
    }
    assert_eq!(query_contacts(&mut contacts, &mut scene), [false; 4]);
}
