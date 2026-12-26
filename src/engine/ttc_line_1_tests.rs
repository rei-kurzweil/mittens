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
