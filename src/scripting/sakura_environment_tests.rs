use super::rocket_motion_tests::{TestClock, Uploader, advance};
use crate::engine::Universe;
use crate::engine::ecs::component::material::MaterialComponent;
use crate::engine::ecs::component::{
    CollidableComponent, CollidableMode, EmissiveComponent, PathGraphComponent, SliderComponent,
};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::climbing_system::climbable_owner_for_hit;
use crate::engine::ecs::system::external_xr_frame::ExternalXrFrame;
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, World};
use std::net::UdpSocket;
use std::sync::Arc;
use std::time::Duration;

fn load(source: &str) -> Universe {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(source, "examples/_sakura_environment_test.mms")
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

fn prepare(scene: &mut Universe) {
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        &mut Uploader::default(),
        &mut scene.command_queue,
    );
}

#[test]
fn sakura_towers_keep_xr_grip_surfaces_after_batching_and_pulse_their_beacons() {
    let mut scene = load(
        r#"
        import { sakura_twilight_street } from "../assets/components/buildings/sakura_twilight_street.mms"
        Clock.bpm(120)
        let material = Material(MaterialDefinition.anime())
        sakura_twilight_street(-18.0, 9.6, -0.4, material, material, material)
        T.position(151.35, -0.23, -22.23) {
            name = "tower_climber"
            InputXR.on() {
                T { CXR {} }
                XRHand(true, "Left", "GripAim") { T { Pointer {} } }
            }
        }
    "#,
    );
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    let tower = named(&scene, "sakura_twilight_radio_tower_1");
    let section = scene
        .world
        .find_component(tower, "#radio_tower_section_0")
        .unwrap();
    for index in 0..3 {
        let child = scene
            .world
            .find_component(tower, &format!("#radio_tower_section_{index}"))
            .unwrap();
        let collider = scene.world.find_component(child, "collidable").unwrap();
        assert_eq!(
            scene
                .world
                .get_component_by_id_as::<CollidableComponent>(collider)
                .unwrap()
                .mode,
            CollidableMode::Static,
        );
    }
    let pose = |y| openxr::Posef {
        position: openxr::Vector3f { x: 0.0, y, z: 0.0 },
        ..openxr::Posef::IDENTITY
    };
    let view = openxr::View {
        pose: pose(1.65),
        fov: openxr::Fovf {
            angle_left: -0.7,
            angle_right: 0.7,
            angle_up: 0.7,
            angle_down: -0.7,
        },
    };
    let mut frame = ExternalXrFrame {
        views: Some([view, view]),
        aim: [Some(pose(1.0)), None],
        grip: [Some(pose(1.0)), None],
        ..Default::default()
    };
    scene.systems.xr.set_external_frame(Some(frame));
    advance(&mut scene, &clock);
    prepare(&mut scene);
    advance(&mut scene, &clock);

    let hit = scene
        .systems
        .bvh
        .raycast_renderables([151.35, 1.0, -22.23], [0.0, 0.0, -1.0], 0.15)
        .unwrap();
    assert_eq!(climbable_owner_for_hit(&scene.world, hit.0), Some(section));
    let climber = named(&scene, "tower_climber");
    let start = TransformSystem::world_position(&scene.world, climber).unwrap()[1];
    frame.input.grip_pressed[0] = true;
    frame.input.grip_down[0] = true;
    scene.systems.xr.set_external_frame(Some(frame));
    advance(&mut scene, &clock);
    frame.input.grip_pressed[0] = false;
    frame.aim[0] = Some(pose(0.8));
    frame.grip[0] = Some(pose(0.8));
    scene.systems.xr.set_external_frame(Some(frame));
    advance(&mut scene, &clock);
    let moved = TransformSystem::world_position(&scene.world, climber).unwrap()[1];
    assert!(
        (moved - start - 0.2).abs() < 1e-4,
        "climber moved from {start} to {moved}"
    );

    let intensities = |scene: &Universe| {
        [0, 1, 2].map(|index| {
            let beacon = scene
                .world
                .find_component(tower, &format!("#radio_tower_beacon_{index}"))
                .unwrap();
            let glow = scene.world.find_component(beacon, "emissive").unwrap();
            scene
                .world
                .get_component_by_id_as::<EmissiveComponent>(glow)
                .unwrap()
                .intensity
        })
    };
    assert_eq!(intensities(&scene), [3.8; 3]);
    for _ in 0..49 {
        advance(&mut scene, &clock);
    }
    assert_eq!(intensities(&scene), [0.0; 3]);
    for _ in 0..210 {
        advance(&mut scene, &clock);
    }
    assert_eq!(intensities(&scene), [3.8; 3]);
}

const LIGHTING_FIXTURE: &str = r#"
    import { sakura_twilight_lighting } from "../assets/components/buildings/sakura_twilight_lighting.mms"
    let fixture_material = Material(MaterialDefinition.anime())
"#;

fn sky(scene: &Universe) -> &MaterialComponent {
    let surface = named(scene, "kawaii_twilight_sky_surface");
    let material = scene.world.find_component(surface, "material").unwrap();
    scene
        .world
        .get_component_by_id_as::<MaterialComponent>(material)
        .unwrap()
}

fn set_slider(scene: &mut Universe, value: f32) {
    let slider = named(scene, "sakura_twilight_time_slider");
    scene.command_queue.push_intent_now(
        slider,
        IntentValue::SliderSet {
            component_id: slider,
            value,
            emit_changed: true,
        },
    );
}

fn slider_value(scene: &Universe) -> f32 {
    scene
        .world
        .get_component_by_id_as::<SliderComponent>(named(scene, "sakura_twilight_time_slider"))
        .unwrap()
        .value()
}

fn tick(scene: &mut Universe) {
    scene.update(1.0 / 60.0, &Default::default());
}

#[test]
fn sakura_lighting_reaches_night_and_morning_and_restores_evening() {
    let mut scene = load(&format!(
        "{LIGHTING_FIXTURE}\n{}",
        r#"
        let lighting = sakura_twilight_lighting(1, fixture_material)
        lighting.world
        lighting.pedestal
    "#
    ));
    tick(&mut scene);
    let evening = sky(&scene).values.clone();
    assert_eq!(evening["low_color"], [0.93, 0.80, 0.66]);
    assert_eq!(evening["middle_color"], [0.68, 0.56, 0.84]);
    assert_eq!(evening["high_color"], [0.22, 0.17, 0.36]);
    assert_eq!(evening["moon_strength"], [1.2]);
    assert_eq!(scene.visuals.ambient_light(), [0.26, 0.24, 0.32]);
    assert_eq!(slider_value(&scene), 0.0);
    set_slider(&mut scene, -1.0);
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert_eq!(sky(&scene).values["low_color"], [0.035, 0.043, 0.085]);
    assert_eq!(sky(&scene).values["moon_strength"], [1.4]);
    assert_eq!(scene.visuals.ambient_light(), [0.055, 0.065, 0.12]);
    assert!(
        scene
            .visuals
            .lights()
            .iter()
            .any(|light| { light.color == [0.67, 0.77, 1.0] && light.intensity == 0.28 })
    );
    set_slider(&mut scene, 1.0);
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert_eq!(sky(&scene).values["moon_strength"], [0.0]);
    assert_eq!(scene.visuals.ambient_light(), [0.54, 0.58, 0.66]);
    assert!(
        scene
            .visuals
            .lights()
            .iter()
            .any(|light| { light.color == [1.0, 0.93, 0.78] && light.intensity == 1.8 })
    );
    set_slider(&mut scene, 0.0);
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert_eq!(sky(&scene).values, evening);
    assert_eq!(scene.visuals.ambient_light(), [0.26, 0.24, 0.32]);
    assert!(
        scene
            .visuals
            .lights()
            .iter()
            .any(|light| { light.color == [1.0, 0.86, 0.70] && light.intensity == 1.3 })
    );
}

#[test]
fn sakura_moonlit_slider_fades_horizon_and_ambient_toward_night() {
    let mut scene = load(&format!(
        "{LIGHTING_FIXTURE}\n{}",
        r#"
        let lighting = sakura_twilight_lighting(1, fixture_material, true, true)
        lighting.world
        lighting.pedestal
    "#
    ));
    tick(&mut scene);
    let evening = sky(&scene).values.clone();
    assert_eq!(evening["horizon_strength"], [0.38]);
    assert_eq!(evening["cloud_strength"], [0.0]);
    for (value, horizon, ambient) in [
        (-0.5, 0.19, [0.14375, 0.13625, 0.19]),
        (-1.0, 0.0, [0.0275, 0.0325, 0.06]),
        (1.0, 0.38, [0.54, 0.58, 0.66]),
    ] {
        set_slider(&mut scene, value);
        for _ in 0..3 {
            tick(&mut scene);
        }
        assert_eq!(sky(&scene).values["horizon_strength"], [horizon]);
        assert_eq!(scene.visuals.ambient_light(), ambient);
        if value == -1.0 {
            let lights = scene.visuals.lights();
            let moon = lights.iter().find(|light| light.intensity == 0.28).unwrap();
            assert_eq!(moon.position_ws, [-0.35, 0.34, -0.87]);
            assert!(lights.iter().any(|light| light.intensity == 0.03));
            assert_eq!(sky(&scene).values["moon_strength"], [1.4]);
        } else if value == 1.0 {
            assert_eq!(sky(&scene).values["moon_strength"], [0.25]);
        }
    }
    set_slider(&mut scene, 0.0);
    for _ in 0..3 {
        tick(&mut scene);
    }
    assert_eq!(sky(&scene).values, evening);
}

#[test]
fn sakura_squad_pedestals_add_four_and_board_the_truck_at_their_base() {
    let path = "examples/sakura-twilight-simpler.mms";
    let source = std::fs::read_to_string(path)
        .unwrap()
        .replace("AudioInput {}", "AudioInput { enabled(false) }");
    let mut scene = Universe::new(World::default());
    scene
        .systems
        .xr
        .set_external_frame(Some(Default::default()));
    scene.load_mms_source_at_path(&source, path).unwrap();
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    let graph = named(&scene, "sakura_twilight_mitten_paths");
    let graph = &mut scene
        .world
        .get_component_by_id_as_mut::<PathGraphComponent>(graph)
        .unwrap()
        .graph;
    let bridge = graph
        .route([-7.5, 3.2, -24.0], [-15.0, 3.2, -4.55])
        .unwrap()
        .unwrap();
    assert!(
        bridge
            .points
            .starts_with(&[[-7.5, 3.2, -11.0], [-15.0, 3.2, -11.0]]),
        "{bridge:?}"
    );
    let ramp = graph
        .route([-15.0, 3.2, -31.9], [-15.0, -0.23, -42.0])
        .unwrap()
        .unwrap();
    assert_eq!(ramp.points, [[-15.0, -0.23, -42.0]]);
    let cover = named(&scene, "sakura_twilight_bridge_cover");
    assert!(scene.world.find_component(cover, "destroyable").is_some());
    for roof in ["main", "row_0", "row_1", "pool_hall", "row_3"] {
        let lamp = named(&scene, &format!("sakura_twilight_{roof}_lamp"));
        assert_eq!(scene.world.find_all_components(lamp, "spot_light").len(), 1);
        named(&scene, &format!("sakura_twilight_{roof}_lamp_hinge"));
        named(&scene, &format!("sakura_twilight_{roof}_roof_fill"));
    }
    let press = |scene: &mut Universe, pedestal: &str| {
        let control = named(scene, pedestal);
        let button = scene.world.find_component(control, "#button_root").unwrap();
        scene.command_queue.push_event(
            button,
            EventSignal::Click {
                raycaster: button,
                renderable: button,
                hit_point: [0.0; 3],
                screen_pos_px: None,
            },
        );
        for _ in 0..4 {
            advance(scene, &clock);
        }
    };
    let pickup = named(&scene, "sakura_twilight_pickup");
    let truck = |scene: &Universe| scene.world.find_component(pickup, "#pickup_truck").unwrap();
    let position =
        |scene: &Universe, id| TransformSystem::world_position(&scene.world, id).unwrap();
    let car = truck(&scene);
    assert_eq!(position(&scene, car), [-10.0, -0.23, -15.0]);
    let add = "sakura_twilight_spawn_mitten_control";
    let remove = "sakura_twilight_remove_mitten_control";
    press(&mut scene, add);
    assert_eq!(
        position(&scene, named(&scene, "sakura_twilight_mitten_frame"))[1],
        3.2
    );
    for _ in 0..4 {
        press(&mut scene, add);
    }
    let driver = named(&scene, "sakura_twilight_mitten_2_frame");
    let gunner = named(&scene, "sakura_twilight_mitten_3_frame");
    named(&scene, "sakura_twilight_mitten_4_frame");
    assert!(
        !scene.world.all_components().any(|id| {
            scene.world.component_label(id) == Some("sakura_twilight_mitten_5_frame")
        })
    );
    let aboard = |scene: &Universe, occupant, label| {
        scene.world.find_component(truck(scene), label) == Some(occupant)
    };
    for _ in 0..180 {
        advance(&mut scene, &clock);
        if aboard(&scene, gunner, "#sakura_twilight_mitten_3_frame") {
            break;
        }
    }
    assert!(aboard(&scene, driver, "#sakura_twilight_mitten_2_frame"));
    assert!(aboard(&scene, gunner, "#sakura_twilight_mitten_3_frame"));
    for _ in 0..90 {
        advance(&mut scene, &clock);
    }
    let driven = position(&scene, car);
    assert!(
        (driven[0] + 10.0).abs() + (driven[2] + 15.0).abs() > 0.1,
        "{driven:?}"
    );
    scene.command_queue.push_intent_now(
        car,
        IntentValue::PatchTransformTrs {
            component_id: car,
            translation: Some([driven[0], 103.0, driven[2]]),
            rotation: None,
            space: crate::engine::transform::TransformSpace::World,
        },
    );
    let mut replacement = None;
    for _ in 0..30 {
        advance(&mut scene, &clock);
        replacement = scene
            .world
            .find_component(pickup, "#pickup_truck")
            .filter(|&truck| truck != car);
        if replacement.is_some() {
            break;
        }
    }
    let parked = position(&scene, replacement.unwrap());
    assert!((parked[0] + 10.0).abs() + (parked[2] + 15.0).abs() < 0.01);
    assert!(scene.world.get_component_record(driver).is_some());
    assert!(scene.world.get_component_record(gunner).is_some());
    for _ in 0..3 {
        press(&mut scene, remove);
    }
    assert!(scene.world.get_component_record(driver).is_none());
    assert!(scene.world.get_component_record(gunner).is_none());
    named(&scene, "sakura_twilight_mitten_frame");
    press(&mut scene, remove);
    assert!(
        !scene
            .world
            .all_components()
            .any(|id| { scene.world.component_label(id) == Some("sakura_twilight_mitten_frame") })
    );
}

#[test]
fn sakura_environment_udp_sends_late_join_state_and_slider_edits_in_both_directions() {
    fn peer(rank: u8, local: u16, remote: u16) -> Universe {
        load(&format!(
            r#"
            {LIGHTING_FIXTURE}
            let lighting = sakura_twilight_lighting({rank}, fixture_material)
            lighting.world
            lighting.pedestal
            let socket = UdpSocket.bind("127.0.0.1:{local}") {{}}
            socket
            let channels = T {{}}
            channels
            lighting.connect(socket, channels, "127.0.0.1:{remote}")
            on_global("FrameTick", fn(event) {{ lighting.send() }})
        "#
        ))
    }
    let ports = [0, 1].map(|_| UdpSocket::bind("127.0.0.1:0").unwrap());
    let [host_port, client_port] = ports
        .each_ref()
        .map(|socket| socket.local_addr().unwrap().port());
    drop(ports);
    let mut host = peer(1, host_port, client_port);
    set_slider(&mut host, 1.0);
    for _ in 0..10 {
        tick(&mut host);
    }
    let mut client = peer(2, client_port, host_port);
    let wait_for_value = |host: &mut Universe, client: &mut Universe, value: f32| {
        for _ in 0..250 {
            tick(host);
            tick(client);
            if (slider_value(host) - value).abs() < 1e-4
                && (slider_value(client) - value).abs() < 1e-4
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        panic!(
            "expected {value}, host={}, client={}",
            slider_value(host),
            slider_value(client)
        );
    };
    wait_for_value(&mut host, &mut client, 1.0_f32);
    assert_eq!(sky(&client).values["moon_strength"], [0.0]);
    set_slider(&mut client, 0.25);
    wait_for_value(&mut host, &mut client, 0.25);
    assert!((sky(&host).values["moon_strength"][0] - 0.9).abs() < 1e-4);
    set_slider(&mut host, -1.0);
    wait_for_value(&mut host, &mut client, -1.0);
    assert_eq!(sky(&client).values["moon_strength"], [1.4]);
}
