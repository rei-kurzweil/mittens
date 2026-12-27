use crate::engine::Universe;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};

fn load(source: &str, path: &str) -> Universe {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(source, path).unwrap();
    scene
}

fn named(scene: &Universe, label: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

fn update(scene: &mut Universe, frames: usize) {
    for _ in 0..frames {
        scene.update(1.0 / 60.0, &Default::default());
    }
}

#[test]
fn subway_headset_releases_to_the_current_player_xr_camera_on_b_and_y() {
    use crate::engine::ecs::component::{CameraXRComponent, ControllerHand, XrButtonControl};
    let mut scene = load(r#"
        import { remote_headset } from "../assets/components/control_room/remote_headset.mms"
        let avatar = CXR.on() { name = "test_avatar_xr" }
        let replacement = CXR.off() { name = "test_replacement_xr" }
        let turret = CXR.off() { name = "test_turret_xr" }
        let eye = T.position(10.0, 3.0, 0.0) { turret }
        T { avatar replacement eye }
        let state = { head = null camera = avatar }
        let scope = remote_headset({ name = "test_scope" head_target = fn() { return state.head }
            player_view = fn() { return state.camera }
            unit_for = fn(index) { return { label = "Turret" feed_index = index camera = {
                view = turret eye = eye set_manual = fn(active) {} fire_start = fn() {} fire_end = fn() {}
            } } }
        })
        state.head = scope.headset
        let socket = scope.socket(0)
        let root = scope.root
        T { root socket }
        let event_source = T { name = "test_switch_avatar_xr" }
        event_source
        on(event_source, "DataEvent", fn(event) { state.camera = replacement })
        "#, "examples/_subway_headset_release_test.mms");
    update(&mut scene, 3);
    let avatar = named(&scene, "test_avatar_xr");
    let replacement = named(&scene, "test_replacement_xr");
    let turret = named(&scene, "test_turret_xr");
    let headset = named(&scene, "test_scope_headset");
    let plug = named(&scene, "test_scope_plug");
    let socket = named(&scene, "test_scope_socket_0");
    scene.command_queue.push_event(socket, EventSignal::ZoneDropped {
        zone: socket, other_zone: None, pointer: plug, target: plug,
    });
    for (button, expected) in [(XrButtonControl::ButtonB, avatar), (XrButtonControl::ButtonY, replacement)] {
        scene.command_queue.push_event(headset, EventSignal::DataEvent {
            name: "EquipmentAdded:equipment_head".into(), payload: None,
        });
        update(&mut scene, 4);
        assert_eq!(scene.visuals.active_xr_camera(), Some(turret));
        if expected == replacement {
            scene.command_queue.push_event(named(&scene, "test_switch_avatar_xr"), EventSignal::DataEvent {
                name: "Switch".into(), payload: None,
            });
            update(&mut scene, 2);
        }
        scene.command_queue.push_event(headset, EventSignal::XrButtonDown {
            source_component: headset, hand: ControllerHand::Right, control: button, value: 1.0,
        });
        update(&mut scene, 4);
        assert_eq!(scene.visuals.active_xr_camera(), Some(expected));
        assert!(!scene.world.get_component_by_id_as::<CameraXRComponent>(turret).unwrap().enabled);
    }
}

#[test]
fn a_moving_train_hurts_in_front_and_under_but_not_beside_on_top_or_inside() {
    use crate::engine::ecs::component::TextComponent;
    let mut scene = load(r#"
        import { subway_loop_train } from "../assets/components/trains/subway_loop_train.mms"
        import { train_strikes } from "../assets/components/trains/train_strikes.mms"
        let train = subway_loop_train({ name = "test_train" cars = 1 dwell = 0.0
            line = { length = 80.0 station = 15.0 rail_y = 0.0 point = fn(s) { return [0.0, s, 0.0] } } })
        train.root
        let strikes = train_strikes({ name = "test_strikes" socket = null train = train.motion })
        // The car reaches from z = 7.5 to 22.5, and pulls away toward +Z.
        let spots = [["front", [0.0, 0.0, 23.0]], ["under", [0.0, 0.0, 15.0]], ["roof", [0.0, 3.55, 23.0]],
            ["side", [2.0, 0.0, 23.0]], ["beside", [1.8, 0.0, 15.0]], ["inside", [0.0, 1.08, 15.0]], ["behind", [0.0, 0.0, 7.0]]]
        fn stand(name, at) {
            let text = Text { name = name + "_strike" "clear" }
            strikes.add_player(fn() { return at }, fn(points) { text.set_text("" + points) })
            return T { text }
        }
        for spot in spots { stand(spot[0], spot[1]) }
        "#, "examples/_subway_train_front_test.mms");
    update(&mut scene, 100);
    let read = |name: &str| {
        let id = named(&scene, &format!("{name}_strike"));
        scene.world.get_component_by_id_as::<TextComponent>(id).unwrap().text.clone()
    };
    assert_eq!(read("front"), "12", "two rockets");
    assert_eq!(read("under"), "6", "one rocket");
    for safe in ["roof", "side", "beside", "inside", "behind"] {
        assert_eq!(read(safe), "clear", "{safe}");
    }
}

/// The car's walls are in its RaycastContext, not the world index: rays from
/// outside still hit them, and follow the car when it moves.
#[test]
fn subway_car_walls_are_ray_targets_wherever_the_car_is() {
    use crate::engine::ecs::component::TransformComponent;
    let mut scene = load(
        r#"
        import { subway_car } from "../assets/components/trains/subway_car.mms"
        let car = subway_car({ name = "ray_car" light = false })
        car.root
        "#,
        "examples/_subway_car_ray_test.mms",
    );
    update(&mut scene, 4);
    let car = named(&scene, "ray_car");
    let structure = named(&scene, "ray_car_structure");
    // Across the car's side, at knee height above the floor.
    let hits = |scene: &Universe, z: f32| {
        let mut parts = 0;
        for (target, ..) in scene.systems.bvh.raycast_target_candidates_in(
            &scene.world,
            [6.0, 1.5, z],
            [-1.0, 0.0, 0.0],
            6.0,
        ) {
            let mut above = scene.world.parent_of(target);
            while let Some(id) = above {
                if id == structure {
                    parts += 1;
                    break;
                }
                above = scene.world.parent_of(id);
            }
        }
        parts
    };
    assert!(hits(&scene, 0.0) > 0, "the parked car's wall");
    let transform = scene.world.get_component_by_id_as_mut::<TransformComponent>(car).unwrap();
    transform.transform.translation = [0.0, 0.0, 100.0];
    transform.transform.recompute_model();
    scene.systems.transform_changed(&mut scene.world, &mut scene.visuals, car);
    update(&mut scene, 2);
    assert!(hits(&scene, 100.0) > 0, "the wall where the car went");
    assert_eq!(hits(&scene, 0.0), 0, "nothing left where it was");
}

#[test]
fn subway_machine_pistol_ray_carves_a_pillar_in_a_combined_batch() {
    use crate::engine::ecs::system::world_raycast::raycast;
    let mut scene = load(r#"
        import { destroyable_boxes } from "../assets/components/destroyable_boxes.mms"
        import { laser } from "../assets/components/laser.mms"
        import { apply_machine_pistol_impact, machine_pistol_facing } from "../assets/components/weapons/ship_machine_pistol.mms"
        destroyable_boxes("pillars", [
            { position = [0.0, 0.0, -3.0] size = [0.5, 2.0, 0.5] },
            { position = [2.0, 0.0, -3.0] size = [0.5, 2.0, 0.5] },
        ], [0.42, 0.43, 0.45], null, null, 1.0)
        let beam = laser({ length = 8.0 })
        beam.root
        let events = T { name = "test_pistol_shot" }
        events
        on(events, "DataEvent", fn(event) {
            beam.launch({ pose = events.world_trs() damage = 3.0 on_hit = fn(hit) {
                apply_machine_pistol_impact(hit.hit_point, hit.damage, machine_pistol_facing(hit))
            } })
        })
        "#, "examples/_subway_pillar_pistol_test.mms");
    let mut uploader = super::rocket_motion_tests::Uploader::default();
    let mut tick = |scene: &mut Universe| {
        update(scene, 1);
        scene.systems.prepare_render(
            &mut scene.world, &mut scene.visuals, &mut scene.render_assets, &mut uploader, &mut scene.command_queue,
        );
    };
    for _ in 0..3 { tick(&mut scene); }
    let cast = |world: &World, x| raycast(world, [x, 0.03, 0.0], [0.0, 0.0, -1.0], 6.0).unwrap();
    assert!(cast(&scene.world, 0.0) < 2.76);
    let events = named(&scene, "test_pistol_shot");
    for _ in 0..3 {
        scene.command_queue.push_event(events, EventSignal::DataEvent { name: "Fire".into(), payload: None });
        for _ in 0..5 { tick(&mut scene); }
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while cast(&scene.world, 0.0) < 2.78 && std::time::Instant::now() < deadline {
        tick(&mut scene);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(cast(&scene.world, 0.0) >= 2.78, "pistol hits should indent the pillar face");
    assert!(cast(&scene.world, 2.0) < 2.76, "the adjacent pillar should stay intact");
}

/// A player flying up meets the sloped ceilings: a flare's, and the bevel
/// over a platform's edge.
#[test]
fn subway_sloped_ceilings_are_solid() {
    use crate::engine::ecs::system::world_raycast::raycast;
    let mut scene = load(r#"
        import { subway_station_flare } from "../assets/components/subway_station_flare.mms"
        import { subway_station_platform } from "../assets/components/subway_station_platform.mms"
        let flare = subway_station_flare({ name = "flare" length = 60.0 opening_half = 6.0 track_x = 4.6 })
        flare.root
        let station = subway_station_platform({ name = "station" length = 60.0 layout = "side" })
        T.position(100.0, 0.0, 0.0) { station.root }
        "#, "examples/_subway_ceiling_test.mms");
    update(&mut scene, 2);
    let up = |x: f32, z: f32| raycast(&scene.world, [x, 1.0, z], [0.0, 1.0, 0.0], 6.0);
    // From 2.97 at the tunnel to 3.47 at the station, in 5 cm steps.
    for z in [1.0, 27.0, 59.0] {
        let height = 1.0 + up(0.0, z).expect("the flare's ceiling");
        let drawn = 2.97 + 0.5 * z / 60.0;
        assert!((-0.01..=0.06).contains(&(height - drawn)), "{height} at {z}, drawn at {drawn}");
    }
    // Just in from the platform's edge (3.5 m from the middle).
    for x in [3.6, 4.2, 4.8] {
        let height = 1.0 + up(100.0 + x, 0.0).expect("the bevel over the platform's edge");
        assert!((3.4..4.4).contains(&height), "{height} at {x}");
    }
}

/// Union's and Bloor-Yonge's stairs load whichever way they climb and open,
/// and their steps turn into a ramp from afar.
#[test]
fn subway_stairs_draw_a_ramp_from_afar_in_place_of_their_steps() {
    let mut scene = load(r#"
        import { union_stairs } from "../assets/components/ttc/union_stairs.mms"
        import { platform_concrete_surface } from "../assets/components/materials/subway_platform_surfaces.mms"
        let concrete = platform_concrete_surface("middle", 3.0)
        let up = union_stairs({ name = "up" center_x = 0.0 start_z = 0.0 direction = 1.0 width = 2.4 concrete = concrete open_end = true })
        let back = union_stairs({ name = "back" center_x = 0.0 start_z = 0.0 direction = -1.0 width = 1.7 concrete = concrete open_top = true })
        up
        back
        "#, "examples/_subway_stairs_lod_test.mms");
    update(&mut scene, 1);
    let mut drawn_from = |z: f32| {
        scene.systems.lod.tick(&mut scene.world, Some([0.0, 1.6, z]));
        ["up_steps", "up_ramp", "back_steps", "back_ramp"]
            .map(|name| !scene.world.render_hidden_under(named(&scene, name)))
    };
    assert_eq!(drawn_from(0.0), [true, false, true, false]);
    assert_eq!(drawn_from(60.0), [false, true, false, true]);
}

#[test]
fn wrist_inventory_restores_scale_after_native_grab_and_frees_the_cell() {
    let mut scene = load(
        r#"
        import { inventory_grid } from "../assets/components/ui/inventory_grid.mms"
        let grid = inventory_grid("wrist", 0.06, [0.0], 0.072)
        let grid_root = grid.root
        T { grid_root Zone.sphere(0.1).receive_drops(0) {} }
        T.position(3.0, 0.0, 0.0) { name = "hand" Pointer { name = "hand_pointer" } }
        let item = T.scale(0.2, 0.3, 0.4) { name = "item" Grabbable {} R.cube() }
        item
        let events = T { name = "storage_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Put" { grid.place(item, item.world_trs().scale, fn() {}) }
        })
        "#,
        "examples/_wrist_inventory_grid_test.mms",
    );
    update(&mut scene, 2);
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        &mut super::rocket_motion_tests::Uploader::default(),
        &mut scene.command_queue,
    );
    update(&mut scene, 2);
    let item = named(&scene, "item");
    let events = named(&scene, "storage_events");
    let pointer = named(&scene, "hand_pointer");
    let renderable = scene.world.find_component(item, "renderable").unwrap();
    let hand = named(&scene, "hand");
    for _ in 0..2 {
        scene.command_queue.push_event(
            events,
            EventSignal::DataEvent {
                name: "Put".into(),
                payload: None,
            },
        );
        update(&mut scene, 3);
        assert_eq!(
            scene.world.parent_of(item),
            Some(named(&scene, "wrist_cell_0"))
        );
        let fitted = TransformSystem::world_trs(&scene.world, item).unwrap();
        assert!(fitted.scale[0] < 0.1, "{fitted:?}");
        scene.command_queue.push_event(
            renderable,
            EventSignal::GrabStart {
                target: item,
                pointer,
                raycaster: pointer,
                renderable,
                ray_origin_world: [3.0, 0.0, 1.0],
                ray_dir_world: [0.0, 0.0, -1.0],
            },
        );
        update(&mut scene, 15);
        assert_eq!(scene.world.parent_of(item), Some(hand));
        let pose = TransformSystem::world_trs(&scene.world, item).unwrap();
        assert!(
            pose.scale
                .into_iter()
                .zip([0.2, 0.3, 0.4])
                .all(|(a, b)| (a - b).abs() < 1e-4),
            "{pose:?}"
        );
        scene.command_queue.push_event(
            item,
            EventSignal::GrabEnd {
                pointer,
                target: item,
            },
        );
        update(&mut scene, 2);
        assert!(scene.world.parent_of(item).is_none());
    }
}

#[test]
fn raider_console_actions_take_one_second_each_and_follow_desk_order() {
    let mut scene = load(
        r#"
        import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
        import { mitten_control_room } from "../assets/components/characters/mitten_behaviors/control_room.mms"
        let control = subway_control_state({ host = true doors = [] cameras = 3 monitors = 2 })
        let a = T { name = "desk_a" }
        let b = T.position(3.0, 0.0, 0.0) { name = "desk_b" }
        let report_a = T { name = "report_a" }
        let report_b = T { name = "report_b" }
        let extra = T { name = "extra_camera" }
        extra
        let raider = T { name = "operator" }
        a b raider
        report_a report_b
        let behavior = mitten_control_room(control, fn() { return [a, b] }, fn(point) { return true })
        let slots = [{ aboard = false current = { root = a npc = { root = raider } alive = fn() { return true }
            center = fn() { return raider.world_trs().translation } } }]
        fn report(turret, marker) {
            let stage = 0.0
            if turret.attack_players { stage = stage + 1.0 }
            if !turret.attack_raiders { stage = stage + 2.0 }
            if turret.scanning { stage = stage + 4.0 }
            if turret.armed { stage = stage + 8.0 }
            marker.update_transform([stage, 0.0, 0.0])
        }
        on(world, "FrameTick", fn(event) {
            behavior.tick(slots, event.dt_sec)
            report(control.state.turrets[0], report_a)
            report(control.state.turrets[1], report_b)
            report(control.state.turrets[2], extra)
        })
        "#,
        "examples/_raider_console_sequence_test.mms",
    );
    let reports = [named(&scene, "report_a"), named(&scene, "report_b")];
    let read = |scene: &Universe, desk: usize| {
        TransformSystem::world_position(&scene.world, reports[desk]).unwrap()[0]
    };
    update(&mut scene, 30);
    assert_eq!(read(&scene, 0), 0.0);
    for state in [1.0, 3.0, 7.0, 15.0] {
        update(&mut scene, 62);
        assert_eq!(read(&scene, 0), state);
        assert_eq!(read(&scene, 1), 0.0);
    }
    let operator = named(&scene, "operator");
    scene.command_queue.push_intent_now(
        operator,
        crate::engine::ecs::IntentValue::PatchTransformTrs {
            component_id: operator,
            space: crate::engine::transform::TransformSpace::World,
            translation: Some([3.0, 0.0, 0.0]),
            rotation: None,
        },
    );
    update(&mut scene, 248);
    assert_eq!(read(&scene, 1), 15.0);
    update(&mut scene, 248);
    let extra = named(&scene, "extra_camera");
    assert_eq!(TransformSystem::world_position(&scene.world, extra).unwrap()[0], 15.0);
}

#[test]
fn gaussian_cloud_example_loads_and_crossing_has_a_continuous_grade() {
    use crate::engine::ecs::system::world_raycast::raycast;
    let clouds = load(
        include_str!("../../examples/gaussian-splat-clouds.mms"),
        "examples/gaussian-splat-clouds.mms",
    );
    named(&clouds, "gaussian_cloud_banks");

    let mut scene = load(
        r#"
        import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
        import { subway_loop_roads } from "../assets/components/towns/subway_loop_roads.mms"
        let roads = subway_loop_roads(subway_loop_layout(), fn() { return [0.0, 0.0] })
        roads.root
        "#,
        "examples/_subway_crossing_test.mms",
    );
    update(&mut scene, 2);
    let height = |x, z| 2.0 - raycast(&scene.world, [x, 2.0, z], [0.0, -1.0, 0.0], 3.0).unwrap();
    let heights = [
        height(120.0, 47.0),
        height(120.0, 45.8),
        height(120.0, 44.1),
        height(120.0, 43.5),
    ];
    assert!(
        heights.windows(2).all(|pair| pair[0] < pair[1]),
        "{heights:?}"
    );
    assert!((height(120.0, 42.0) - 0.54).abs() < 0.01);
    assert!(height(115.5, 42.0) < height(116.5, 42.0));
}

#[test]
fn subway_pickup_can_drive_over_the_crossing() {
    let mut scene = load(
        r#"
        import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
        import { subway_loop_roads } from "../assets/components/towns/subway_loop_roads.mms"
        import { pickup_truck } from "../assets/components/vehicles/pickup_truck.mms"
        let roads = subway_loop_roads(subway_loop_layout(), fn() { return [0.0, 0.0] })
        roads.root
        T.position(120.0, -0.5, 42.0).scale(20.0, 1.0, 42.0) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        let truck = pickup_truck(null, null, true, null)
        T.position(120.0, 0.1, 50.0) { truck }
        let events = T { name = "crossing_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Drive" { truck.set_control_input({ throttle = 0.65 }) }
        })
        "#,
        "examples/_subway_pickup_crossing.mms",
    );
    update(&mut scene, 45);
    let events = named(&scene, "crossing_events");
    let truck = named(&scene, "pickup_truck");
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: "Drive".into(),
            payload: None,
        },
    );
    for _ in 0..540 {
        update(&mut scene, 1);
        let [x, y, z] = TransformSystem::world_position(&scene.world, truck).unwrap();
        if z < 36.4 {
            assert!((x - 120.0).abs() < 1.0 && y >= -0.2, "{:?}", [x, y, z]);
            return;
        }
    }
    panic!(
        "truck stopped at {:?}",
        TransformSystem::world_position(&scene.world, truck).unwrap()
    );
}

#[test]
fn turret_sight_ignores_its_own_collision_and_prefers_visible_targets() {
    let mut scene = load(
        r#"
        import { surveillance_camera } from "../assets/components/control_room/surveillance_camera.mms"
        let targets = [{ point = [1.5, -0.28, -4.0] kind = "blocked" },
            { point = [-1.5, -0.28, -9.0] kind = "visible" }]
        let shots = T { name = "shots" }
        shots
        let camera = surveillance_camera({
            name = "test_camera" gun = "plasma" pitch = 0.0
            targets = fn() { return targets } in_area = fn(entry) { return true }
            on_shot = fn(entry) {
                if entry.kind == "visible" { shots.update_transform([1.0, 0.0, 0.0]) }
            }
        })
        camera.root
        let its_own_box = T.position(0.0, -0.28, -0.5) {
            Zone.cube([0.6, 0.5, 0.10]) { Collidable.static() }
        }
        camera.root.attach(its_own_box)
        T.position(0.8, -0.28, -2.0) {
            Zone.cube([0.35, 0.5, 0.2]) { Collidable.static() }
        }
        camera.set_armed(true)
        "#,
        "examples/_subway_turret_sight_test.mms",
    );
    let shots = named(&scene, "shots");
    update(&mut scene, 120);
    assert_eq!(
        TransformSystem::world_position(&scene.world, shots).unwrap()[0],
        1.0
    );
}

#[test]
fn all_three_armory_weapons_return_a_full_timer_after_release() {
    use super::rocket_motion_tests::{TestClock, advance};
    use std::sync::Arc;

    let mut scene = load(
        r##"
        import { ship_machine_pistol } from "../assets/components/weapons/ship_machine_pistol.mms"
        import { shared_sta_launcher } from "../assets/components/weapons/shared_sta_launcher.mms"
        import { plasma_rifle } from "../assets/components/weapons/plasma_rifle.mms"
        Clock.bpm(120.0)
        let socket = UdpSocket.bind("127.0.0.1:0") {}
        fn options(id) {
            return { socket = socket weapon_id = id rank = 1 return_when_taken = true
                restock_seconds = 1.0 restock_beats_per_second = 2.0
                left_pointer = "#unused_left" right_pointer = "#unused_right" }
        }
        let pistol = ship_machine_pistol("test_pistol", options("pistol"))
        let rifle = plasma_rifle("test_rifle", options("rifle"))
        let launcher = shared_sta_launcher("test_launcher", options("launcher"))
        let holder = T.position(5.0, 1.0, 2.0) { Pointer { name = "holder_pointer" } }
        holder pistol rifle.root launcher.root
        let pointer = holder.query("#holder_pointer")
        pistol.bind_pointer(pointer)
        rifle.bind_pointer(pointer)
        launcher.bind_pointer(pointer)
        let events = T { name = "armory_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event != "Take" { return }
            for item in [pistol.grip, rifle.grip, launcher.grip] { holder.attach(item) }
        })
        "##,
        "examples/_subway_all_weapon_returns.mms",
    );
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    let items = ["test_pistol_grip", "test_rifle_grip", "test_launcher_grip"]
        .map(|label| named(&scene, label));
    let parents = items.map(|item| scene.world.parent_of(item));
    let pointer = named(&scene, "holder_pointer");
    let holder = scene.world.parent_of(pointer);
    let events = named(&scene, "armory_events");
    scene.command_queue.push_event(
        events,
        EventSignal::DataEvent {
            name: "Take".into(),
            payload: None,
        },
    );
    for item in items {
        scene.command_queue.push_event(
            pointer,
            EventSignal::PointerGrabbed {
                pointer,
                target: item,
            },
        );
    }
    for _ in 0..180 {
        advance(&mut scene, &clock);
    }
    for item in items {
        assert_eq!(scene.world.parent_of(item), holder);
        scene.command_queue.push_event(
            pointer,
            EventSignal::PointerReleased {
                pointer,
                target: item,
            },
        );
    }
    // The timer came due while held; putting them down restarts it rather
    // than sending them home under the player's hand.
    for _ in 0..3 {
        advance(&mut scene, &clock);
    }
    for item in items {
        assert_eq!(scene.world.parent_of(item), holder);
    }
    for _ in 0..180 {
        advance(&mut scene, &clock);
    }
    assert_eq!(items.map(|item| scene.world.parent_of(item)), parents);
}

#[test]
fn raider_breaches_security_after_ten_rocket_impacts() {
    let mut scene = load(
        r#"
        import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
        import { security_door_attack } from "../assets/components/characters/mitten_behaviors/security_door.mms"
        import { blast_door } from "../assets/components/blast_door.mms"
        let control = subway_control_state({ host = true doors = [{ timed = false }, { timed = false }]
            cameras = 1 monitors = 1 })
        control.root
        let slab = blast_door({ name = "security" size = [1.5, 2.4, 0.5] slide = [1.55, 0.0, 0.0] })
        T.position(-0.15, 5.2, 0.0).rotation(0.0, -Math.pi / 2.0, 0.0) { slab.root }
        control.listen(fn(kind, i) {
            if kind == "door" && i == 1 {
                if control.state.doors[i].shut { slab.shut() } else { slab.open() }
            }
        })
        let report = T { name = "breach_report" }
        report
        let state = { now = 0.0 hits = 0 attack = null }
        fn flip(p) { return [-p[0], p[1] + 4.0, -p[2]] }
        state.attack = security_door_attack(control, { x = -3.5 depth = 7.0 z = 0.0 },
            { world_point = flip local_point = fn(p) { return [-p[0], p[1] - 4.0, -p[2]] } },
            { hit = fn(p, amount, rotation) {
                state.hits = state.hits + 1
                state.attack.impact(p)
                if state.hits == 10 { control.press_door(1) }
            } })
        state.attack.impact([-0.4, 5.2, 0.0])
        control.press_door(1)
        state.attack.impact([-0.4, 5.2, 1.0])
        on(world, "FrameTick", fn(event) {
            state.now = state.now + event.dt_sec
            if state.now < 1.5 { return }
            let order = state.attack.order([-7.0, 6.8, 0.0], state.now)
            let closed = 0.0
            if control.state.doors[1].shut { closed = 1.0 }
            let holding = 0.0
            if order { holding = 1.0 }
            report.update_transform([state.hits, closed, holding])
        })
        "#,
        "examples/_security_breach_test.mms",
    );
    let report = named(&scene, "breach_report");
    update(&mut scene, 27 * 60);
    assert_eq!(TransformSystem::world_position(&scene.world, report).unwrap(), [9., 1., 1.]);
    update(&mut scene, 6 * 60);
    assert_eq!(TransformSystem::world_position(&scene.world, report).unwrap(), [10., 0., 0.]);
}

#[test]
fn raider_walks_through_breached_door_and_operates_console() {
    let mut scene = load(
        r#"
        import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
        import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
        import { subway_mitten_raiders } from "../assets/components/towns/subway_mitten_raiders.mms"
        import { blast_door } from "../assets/components/blast_door.mms"
        let control = subway_control_state({ host = true doors = [{ timed = false }, { timed = false }]
            cameras = 1 monitors = 1 })
        control.root
        let slab = blast_door({ name = "security" size = [1.5, 2.4, 0.5] slide = [1.55, 0.0, 0.0] })
        T.position(-41.85, 1.2, -50.25).rotation(0.0, Math.pi / 2.0, 0.0) { slab.root }
        T.position(-40.0, -0.1, -50.25) { Zone.cube([16.0, 0.1, 6.0]) { Collidable.static() } }
        control.listen(fn(kind, i) {
            if kind == "door" && i == 1 {
                if control.state.doors[i].shut { slab.shut() } else { slab.open() }
            }
        })
        let desk = T.position(-47.0, 0.0, -50.25) {}
        desk
        let socket = UdpSocket.bind("127.0.0.1:0") {}
        socket
        let result = T { name = "console_result" }
        result
        let state = { group = null }
        let start = [-30.0, 0.0, -50.25]
        let group = subway_mitten_raiders({ layout = subway_loop_layout() control = control host = true socket = socket
            spawn_spots = [start, start, start, start] hostiles = fn() { return [] }
            console_approaches = fn() { return [desk] }
            breach_impacts = { hit = fn(point, amount, rotation) { state.group.rocket_splash(point) } } })
        state.group = group
        group.root
        control.press_door(1)
        for i in range(9) { group.rocket_splash([-41.6, 1.2, -50.25]) }
        control.add_mitten()
        on(world, "FrameTick", fn(event) {
            let pos = group.positions()[0]
            let done = 0.0
            let turret = control.state.turrets[0]
            if turret.armed && turret.scanning && turret.attack_players && !turret.attack_raiders { done = 1.0 }
            let open = 0.0
            if !control.state.doors[1].shut { open = 1.0 }
            result.update_transform([pos[0], open, done])
        })
        "#,
        "examples/_security_raid_test.mms",
    );
    let report = named(&scene, "console_result");
    for _ in 0..24 {
        update(&mut scene, 60);
        if TransformSystem::world_position(&scene.world, report).unwrap()[2] == 1.0 {
            return;
        }
    }
    panic!("raider x, door open, console done: {:?}", TransformSystem::world_position(&scene.world, report));
}
