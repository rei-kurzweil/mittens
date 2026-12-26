mod station_routes;

use super::rocket_motion_tests::{TestClock, advance};
use crate::engine::Universe;
use crate::engine::ecs::system::world_raycast::raycast;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn named(scene: &Universe, name: &str) -> Option<ComponentId> {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(name))
}

fn load(source: &str, name: &str) -> Universe {
    let mut scene = Universe::new(World::default());
    scene.load_mms_source_at_path(source, name).unwrap();
    scene
}

fn wait_for(scene: &mut Universe, label: &str) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while named(scene, label).is_none() {
        assert!(Instant::now() < deadline, "missing {label}");
        scene.update(1.0 / 60.0, &Default::default());
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn radio_tower_builds_cabinets_and_a_walk_through_tower() {
    let mut scene = load(
        &include_str!("../../examples/radio-tower.mms").replace("morning = false", "morning = false view = \"desktop\""),
        "examples/radio-tower.mms",
    );
    scene.update(1.0 / 60.0, &Default::default());
    wait_for(&mut scene, "radio_tower_pool_facade");
    for side in ["east", "west"] {
        for item in [
            "weapon_cabinet",
            "ammo_cabinet",
            "sta_grip",
            "plasma_0_grip",
            "plasma_1_grip",
            "pistol_0_grip",
            "pistol_1_grip",
            "ammo_bullet_5_stock",
        ] {
            let label = format!("radio_{side}_{item}");
            assert!(named(&scene, &label).is_some(), "{label}");
        }
    }
    assert!(named(&scene, "radio_east_ammo_bullet_5").is_some());
    assert!(named(&scene, "radio_west_ammo_rocket_0").is_some());
    assert!(named(&scene, "radio_tower_passage_interior").is_none());
    assert!(named(&scene, "radio_tower_mast").is_some());
    assert!(named(&scene, "lilac_night_sky").is_some());
    assert!(named(&scene, "radio_tower_skyline").is_some());
    assert!(named(&scene, "radio_tower_line").is_some());
    assert!(named(&scene, "radio_tower_train_car_1").is_some());
    let shell = named(&scene, "radio_tower_station_shell").unwrap();
    let lower = named(&scene, "subway_lower_station").unwrap();
    let upper = named(&scene, "subway_upper_station").unwrap();
    let track = named(&scene, "radio_tower_line_inside").unwrap();
    let pool_facade = named(&scene, "radio_tower_pool_facade").unwrap();
    assert!(!scene.world.render_hidden_under(shell));
    let sky = named(&scene, "lilac_night_sky").unwrap();
    let exterior = named(&scene, "radio_tower_exterior").unwrap();
    assert!(scene.world.render_hidden_under(lower));
    assert!(scene.world.render_hidden_under(upper));
    assert!(scene.world.render_hidden_under(track));
    assert!(named(&scene, "radio_tower_upper_line").is_some());
    assert!(named(&scene, "radio_tower_beacon_line_1").is_none());
    assert!(named(&scene, "radio_tower_beacon_line_2").is_none());
    assert!(raycast(&scene.world, [-27.0, 3.7, 30.0], [1.0, 0.0, 0.0], 2.0).is_none());
    assert!(raycast(&scene.world, [-27.0, 3.7, 34.0], [1.0, 0.0, 0.0], 2.0).is_some());
    assert!(raycast(&scene.world, [-12.0, 11.0, 78.0], [0.0, 0.0, -1.0], 1.4).is_none());
    // The lower hall now has its own low roof, with open sky above the front.
    assert!(raycast(&scene.world, [0.0, 12.0, 24.0], [0.0, 0.0, 1.0], 10.0).is_none());
    assert!(raycast(&scene.world, [0.0, 12.0, 29.0], [0.0, -1.0, 0.0], 3.0).is_some());

    // The opening continues below the rooftop. The side walls and cabinet
    // backs remain solid even while their contents aren't loaded.
    assert!(raycast(&scene.world, [16.0, 2.4, 0.0], [1.0, 0.0, 0.0], 12.0).is_none());
    assert!(raycast(&scene.world, [16.0, 2.4, 2.3], [1.0, 0.0, 0.0], 3.0).is_some());
    assert!(raycast(&scene.world, [22.0, 5.0, -0.85], [1.0, 0.0, 0.0], 2.0).is_some());
    let player = named(&scene, "local_root").unwrap();
    let move_player = |scene: &mut Universe, translation| {
        scene.command_queue.push_intent_now(
            player,
            crate::engine::ecs::IntentValue::PatchTransformTrs {
                component_id: player,
                space: crate::engine::transform::TransformSpace::World,
                translation: Some(translation),
                rotation: None,
            },
        );
        for _ in 0..3 {
            scene.update(1.0 / 60.0, &Default::default());
        }
    };
    move_player(&mut scene, [16.0, 0.9, 0.0]);
    let interior = named(&scene, "radio_tower_passage_interior").unwrap();
    scene
        .systems
        .lod
        .tick(&mut scene.world, Some([4.5, 1.6, 0.0]));
    assert!(scene.world.render_hidden_under(interior));
    scene
        .systems
        .lod
        .tick(&mut scene.world, Some([16.0, 2.4, 0.0]));
    assert!(!scene.world.render_hidden_under(interior));

    move_player(&mut scene, [20.0, 4.02, 38.0]);
    assert!(scene.world.render_hidden_under(sky));
    assert!(scene.world.render_hidden_under(exterior));
    assert!(scene.world.render_hidden_under(named(&scene, "radio_tower_line_drawn").unwrap()));
    assert!(!scene.world.render_hidden_under(lower));
    assert!(!scene.world.render_hidden_under(track));
    assert!(scene.world.render_hidden_under(upper));
    move_player(&mut scene, [0.0, 11.05, 51.0]);
    assert!(!scene.world.render_hidden_under(upper));
    assert!(!scene.world.render_hidden_under(pool_facade));
    move_player(&mut scene, [16.0, 11.05, 64.0]);
    assert!(scene.world.render_hidden_under(pool_facade));
    move_player(&mut scene, [4.5, 0.02, 0.72]);
    assert!(!scene.world.render_hidden_under(sky));
    assert!(!scene.world.render_hidden_under(exterior));
    assert!(scene.world.render_hidden_under(lower));
    assert!(scene.world.render_hidden_under(upper));
    assert!(scene.world.render_hidden_under(track));
    assert!(!scene.world.render_hidden_under(shell));
    assert!(!scene.world.render_hidden_under(pool_facade));
}

#[test]
fn radio_morning_hides_the_sky_and_exterior_until_the_station_exit() {
    let mut scene = load(
        &include_str!("../../examples/radio-morning.mms").replace("morning = true", "morning = true view = \"desktop\""),
        "examples/radio-morning.mms",
    );
    wait_for(&mut scene, "radio_tower_pool_facade");
    let exterior = named(&scene, "radio_tower_exterior").unwrap();
    let sky = named(&scene, "sunrise_sky").unwrap();
    let player = named(&scene, "local_root").unwrap();
    let road = named(&scene, "radio_morning_road_deck").unwrap();
    let markings = named(&scene, "radio_morning_road_markings").unwrap();
    // The truck carries a machine-gun turret on its bed.
    assert!(named(&scene, "radio_truck_turret_machine_gun_model").is_some());
    // Three full-auto pistols on a rack drawn with the security room.
    let extras = named(&scene, "subway_security_room_extras").unwrap();
    let rack = named(&scene, "radio_security_pistol_rack").unwrap();
    assert_eq!(scene.world.parent_of(rack), Some(extras));
    for i in 0..3 {
        assert!(named(&scene, &format!("radio_security_pistol_{i}_grip")).is_some(), "missing pistol {i}");
    }
    // The deck, the climb, the parking lot and the halt's platform.
    for point in [[7.0, 1.0, 10.5], [-21.0, 1.5, 12.0], [-104.5, 4.5, 20.0], [-104.0, 5.0, 27.0]] {
        assert!(raycast(&scene.world, point, [0.0, -1.0, 0.0], 2.0).is_some(), "road gap at {point:?}");
    }
    assert!(named(&scene, "radio_morning_halt_platform").is_some());
    // Silver rounds by the spawn, and five shield power-ups: spawn, both
    // armories, the halt and the roofs block.
    let cabinet = named(&scene, "radio_spawn_rocket_cabinet").unwrap();
    let at = crate::engine::ecs::system::TransformSystem::world_position(&scene.world, cabinet).unwrap();
    assert!(at[0].abs() < 6.0 && at[2].abs() < 6.0, "spawn cabinet at {at:?}");
    assert!(named(&scene, "radio_spawn_sta_silver_round_0_0").is_some());
    for i in 0..5 {
        assert!(named(&scene, &format!("arena_power_up_holder_{i}")).is_some(), "missing shield power-up {i}");
    }
    assert!(named(&scene, "arena_power_up_holder_5").is_none());
    scene.systems.lod.tick(&mut scene.world, Some([80.0, 3.0, 0.0]));
    assert!(scene.world.render_hidden_under(markings));
    assert!(!scene.world.render_hidden_under(road));
    scene.systems.lod.tick(&mut scene.world, Some([3.0, 2.0, 10.5]));
    assert!(!scene.world.render_hidden_under(markings));
    let move_player = |scene: &mut Universe, translation| {
        scene.command_queue.push_intent_now(player, crate::engine::ecs::IntentValue::PatchTransformTrs {
            component_id: player,
            space: crate::engine::transform::TransformSpace::World,
            translation: Some(translation),
            rotation: None,
        });
        for _ in 0..3 { scene.update(1.0 / 60.0, &Default::default()); }
    };
    assert!(!scene.world.render_hidden_under(sky));
    move_player(&mut scene, [-28.0, 2.85, 30.0]);
    assert!(scene.world.render_hidden_under(sky));
    assert!(scene.world.render_hidden_under(exterior));
    assert!(scene.world.render_hidden_under(road));
    move_player(&mut scene, [-31.0, 2.85, 30.0]);
    assert!(!scene.world.render_hidden_under(sky));
    assert!(!scene.world.render_hidden_under(exterior));
    let paw = named(&scene, "subway_security_room_mitten_Add").unwrap();
    for _ in 0..3 {
        scene.command_queue.push_event(paw, EventSignal::Click {
            raycaster: paw, renderable: paw, hit_point: [0.; 3], screen_pos_px: None,
        });
    }
    wait_for(&mut scene, "subway_mitten_2_root");
    let first = named(&scene, "subway_mitten_0_root").unwrap();
    let third = named(&scene, "subway_mitten_2_root").unwrap();
    let position = |id| crate::engine::ecs::system::TransformSystem::world_position(&scene.world, id).unwrap();
    assert!(position(first)[2] > 7.0);
    assert!(position(third)[2] > 12.0);
}

#[test]
fn radio_morning_simple_has_less_by_the_spawn() {
    let mut scene = load(
        &include_str!("../../examples/radio-morning-simple.mms").replace("simple = true", "simple = true view = \"desktop\""),
        "examples/radio-morning-simple.mms",
    );
    wait_for(&mut scene, "radio_tower_pool_facade");
    let position = |scene: &Universe, name: &str| {
        let id = named(scene, name).unwrap_or_else(|| panic!("missing {name}"));
        crate::engine::ecs::system::TransformSystem::world_position(&scene.world, id).unwrap()
    };
    // The centre, the east block's passage and the one truss between them:
    // no tall blocks, no other ring blocks or trusses.
    assert!(named(&scene, "fountain_center").is_some());
    assert!(named(&scene, "radio_tower_mast").is_some());
    assert!(named(&scene, "fountain_truss_0").is_some());
    assert!(named(&scene, "fountain_truss_1").is_none());
    for i in 0..3 {
        assert!(named(&scene, &format!("fountain_tower_{i}")).is_none(), "tower {i} is still there");
    }
    for i in 1..6 {
        assert!(named(&scene, &format!("fountain_ring_{i}")).is_none(), "ring block {i} is still there");
    }
    // One weapon cabinet on the spawn platform (30 m south of the other
    // scenes'), one on the crossing's south arm, none on the blocks; the silver
    // rounds and the security room's rack stay.
    let spawn = position(&scene, "radio_spawn_weapon_cabinet");
    assert!(spawn[0].abs() < 10.0 && (spawn[2] + 30.0).abs() < 6.0 && spawn[1].abs() < 0.1, "spawn cabinet at {spawn:?}");
    let lowrise = position(&scene, "radio_lowrise_weapon_cabinet");
    assert!(lowrise[0] < -105.0 && lowrise[0] > -112.0 && lowrise[2] > -31.0 && lowrise[2] < -26.0 && lowrise[1] > 3.0,
        "low-rise cabinet at {lowrise:?}");
    assert!(raycast(&scene.world, [lowrise[0] + 0.6, lowrise[1] + 0.5, lowrise[2]], [0.0, -1.0, 0.0], 1.0).is_some(),
        "nothing under the low-rise cabinet");
    for gone in ["radio_east_weapon_cabinet", "radio_west_weapon_cabinet", "radio_east_ammo_cabinet", "radio_west_ammo_cabinet"] {
        assert!(named(&scene, gone).is_none(), "{gone} is still there");
    }
    assert!(named(&scene, "radio_spawn_rocket_cabinet").is_some());
    assert!(named(&scene, "radio_security_pistol_rack").is_some());
    let silo = named(&scene, "radio_silo_rocket_cabinet").unwrap();
    assert_eq!(scene.world.parent_of(silo), named(&scene, "subway_silo_view"));
    assert!((position(&scene, "radio_silo_rocket_cabinet")[1] - 2.512).abs() < 0.01);
    let lowrise_rockets = position(&scene, "radio_lowrise_rocket_cabinet");
    assert!((lowrise_rockets[0] - lowrise[0]).abs() < 0.01);
    assert!((lowrise_rockets[1] - lowrise[1]).abs() < 0.01);
    assert!(lowrise_rockets[2] < lowrise[2]);
    for cabinet in [silo, named(&scene, "radio_lowrise_rocket_cabinet").unwrap()] {
        let lod = scene.world.children_of(cabinet).iter().copied().find(|&child| {
            scene.world.get_component_by_id_as::<crate::engine::ecs::component::LodComponent>(child).is_some()
        }).unwrap();
        assert!(scene.world.children_of(lod).iter().copied().any(|child| {
            scene.world.get_component_by_id_as::<crate::engine::ecs::component::LodComponent>(child)
                .is_some_and(|level| level.level == Some(40.0))
        }));
    }
    // Shield power-ups: spawn, the passage block and the halt.
    for i in 0..3 {
        assert!(named(&scene, &format!("arena_power_up_holder_{i}")).is_some(), "missing shield power-up {i}");
    }
    assert!(named(&scene, "arena_power_up_holder_3").is_none());
    // The radio towers' beacons, moved west along the road, still south of it.
    let beacon = position(&scene, "radio_tower_beacon_near");
    assert!(beacon[0] < -60.0 && beacon[2] < -40.0, "near beacon at {beacon:?}");
}

#[test]
fn radio_morning_pickup_can_follow_the_road_to_the_halt() {
    use crate::engine::ecs::system::TransformSystem;
    let mut scene = load(r#"
        import { radio_morning_road } from "../assets/components/radio_morning_road.mms"
        import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
        import { subway_control_state } from "../assets/components/towns/subway_control_state.mms"
        import { subway_mitten_raiders } from "../assets/components/towns/subway_mitten_raiders.mms"
        import { sakura_pickup_fleet } from "../assets/components/vehicles/sakura_pickup_fleet.mms"
        import { radio_tower_layout } from "../assets/components/radio_tower_platforms.mms"
        let road = radio_morning_road({ track_z = 30.0 platform_top = 4.01 halt_x0 = -119.0 halt_x1 = -90.0 })
        road.root
        // The road passes between the north tower and the ring block beyond
        // it (Morning leaves out the trusses that crossed it).
        let platforms = radio_tower_layout(true)
        let tower = platforms.towers[1]
        let block = platforms.ring[4]
        T.position(tower.x, tower.top - tower.depth / 2.0, tower.z) {
            Zone.cube([tower.size / 2.0, tower.depth / 2.0, tower.size / 2.0]) { Collidable.static() }
        }
        T.position(block.x, block.top - block.depth / 2.0, block.z) {
            Zone.cube([block.size / 2.0, block.depth / 2.0, block.size / 2.0]) { Collidable.static() }
        }
        let socket = UdpSocket.bind("127.0.0.1:0") {}
        socket
        let fleet = sakura_pickup_fleet(socket, 1, null, 0.0, true, null, {
            slots = [{ x = road.parking[0] y = road.parking[1] z = road.parking[2] yaw = Math.pi / 2.0 }]
        })
        fleet.root
        let control = subway_control_state({ host = true doors = [] cameras = 0 monitors = 0 })
        control.root
        let raiders = subway_mitten_raiders({ layout = subway_loop_layout() control = control host = true socket = socket
            spawn_spots = road.spawns road = road pickups = fleet mitten_truck = 0 hostiles = fn() { return [] }
            march_frame = { approach = road.approach local_point = fn(point) { return point } world_point = fn(point) { return point } }
        })
        raiders.root
        control.add_mitten()
        control.add_mitten()
        control.add_mitten()
        "#, "examples/_radio_morning_road_test.mms");
    let truck = named(&scene, "pickup_truck").unwrap();
    let mut position = [0.; 3];
    for _ in 0..3000 {
        scene.update(1.0 / 30.0, &Default::default());
        position = TransformSystem::world_position(&scene.world, truck).unwrap();
        assert!(position[1] > -1.0, "the pickup left the road at {position:?}");
        // Parked in the halt's lot, by the platform.
        if position[0] < -100.0 && position[1] > 3.0 && position[2] > 18.0 {
            return;
        }
    }
    panic!("the pickup failed to reach the halt's lot: {position:?}");
}

#[test]
fn radio_morning_npc_routes_stay_on_flat_ground_and_trusses_clear_the_road() {
    let scene = load(
        r#"
        import { radio_tower_layout } from "../assets/components/radio_tower_platforms.mms"
        import { radio_tower_paths } from "../assets/components/radio_tower_paths.mms"
        let layout = radio_tower_layout(true)
        // The centre and the pickup deck beside it, at y 0.
        let ground = radio_tower_paths([[-10.0, 10.0, -6.0, 6.0], [2.0, 12.0, 5.9, 17.1]], 0.0, [[6.0, 0.0, 5.95]])
        // Pickup deck to the silver cabinet by the spawn: across the deck,
        // turning where it meets the centre.
        let cabinet = ground.plan([3.5, 0.0, 13.5], [-3.0, 0.0, -4.7])
        if cabinet && cabinet.count == 2 && cabinet.follow_height { T { name = "flat_to_cabinet" } }
        // On the centre: straight.
        let straight = ground.plan([4.5, 0.0, 0.7], [-3.0, 0.0, -4.7])
        if straight && straight.count == 1 { T { name = "straight_on_the_centre" } }
        // Up on the west block (its armory), or off the edge: no route.
        if !ground.plan([3.5, 0.0, 13.5], [-15.9, 2.0, 1.25]) { T { name = "no_raised_route" } }
        if !ground.plan([3.5, 0.0, 13.5], [-3.0, 0.0, 12.0]) { T { name = "no_route_off_the_edge" } }
        // No truss crosses the pickup road (west of the deck, z 9.8 to 14.2,
        // climbing from x -12 to -97.5, then north at x -104.5 to the lot)
        // with its underside (1.44 m below the walking surface) under 2.4 m
        // above the road.
        for walk in layout.walkways {
            for k in range(41) {
                let t = k / 40.0
                let x = walk.a[0] + (walk.b[0] - walk.a[0]) * t
                let y = walk.a[1] + (walk.b[1] - walk.a[1]) * t
                let z = walk.a[2] + (walk.b[2] - walk.a[2]) * t
                let road_y = Math.clamp((-12.0 - x) / 85.5, 0.0, 1.0) * 3.65
                let west = x < 2.0 && x > -98.0 && z > 9.8 - 0.72 && z < 14.2 + 0.72
                let north = x < -100.0 && x > -109.0 && z > 9.8 && z < 26.0
                if (west || north) && y - 1.44 < road_y + 2.4 {
                    T { name = "truss_over_road" }
                }
            }
        }
        "#,
        "examples/_radio_morning_paths_test.mms",
    );
    for label in ["flat_to_cabinet", "straight_on_the_centre", "no_raised_route", "no_route_off_the_edge"] {
        assert!(named(&scene, label).is_some(), "missing {label}");
    }
    assert!(named(&scene, "truss_over_road").is_none(), "a truss crosses the pickup road too low");
}

#[test]
fn radio_tower_stock_hands_shelved_rounds_to_npcs_and_restocks() {
    let mut scene = load(
        r##"
        import { shared_ammo_stock } from "../assets/components/network/shared_ammo_stock.mms"
        Clock.bpm(120.0)
        let stock = shared_ammo_stock(null, true, 1.0, 2.0)
        let shelf = T {
            T.position(1.0, 0.0, 0.0) { stock.add("npc_round", fn(name) { return T { name = name } }) }
            T.position(2.0, 0.0, 0.0) { stock.add("carried_round", fn(name) { return T { name = name } }) }
        }
        shelf
        let hand = T.position(20.0, 0.0, 0.0) {}
        hand
        let events = T { name = "stock_events" }
        events
        on(events, "DataEvent", fn(action) {
            if action == "Carry" { hand.attach(shelf.query("#carried_round")) }
            if action != "Take" { return }
            if stock.shelved("npc_round") { T { name = "was_shelved" } }
            let round = stock.take("npc_round")
            if round {
                hand.attach(round)
                T { name = "taken" }
            }
            if !stock.shelved("npc_round") && !stock.take("npc_round") { T { name = "slot_empty" } }
            if !stock.shelved("carried_round") && !stock.take("carried_round") { T { name = "carried_skipped" } }
        })
        "##,
        "examples/_radio_tower_npc_stock_test.mms",
    );
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    advance(&mut scene, &clock);
    signal(&mut scene, "Carry");
    advance(&mut scene, &clock);
    signal(&mut scene, "Take");
    advance(&mut scene, &clock);
    for label in ["was_shelved", "taken", "slot_empty", "carried_skipped"] {
        assert!(named(&scene, label).is_some(), "missing {label}");
    }
    for _ in 0..140 {
        advance(&mut scene, &clock);
    }
    assert!(named(&scene, "npc_round_restock_1").is_some());
    assert!(named(&scene, "carried_round_restock_1").is_none());
}

#[test]
fn radio_tower_roof_bakes_ao_inside_each_diagonal_falloff() {
    use super::rocket_motion_tests::Uploader;
    use crate::engine::graphics::primitives::CpuMeshHandle;

    let mut scene = load(
        r#"
        import { radio_tower_station_shell } from "../assets/components/radio_tower_station_shell.mms"
        import { subway_loop_layout } from "../assets/components/towns/subway_loop_layout.mms"
        let roof = { min = [-4.0, 0.0, -4.0] max = [4.0, 1.0, 4.0] }
        let tower = { min = [-1.0, 0.5, -1.0] max = [1.0, 3.0, 1.0] }
        let shell = radio_tower_station_shell({ lower = roof tunnel = tower volumes = [roof, tower] }, subway_loop_layout())
        shell.root
        on(shell.root, "DataEvent", fn(event) {
            if event == "VertexAoReady" { T { name = "shell_ao_ready" } }
        })
        "#,
        "examples/_radio_tower_ao_test.mms",
    );
    let first_combined = scene.render_assets.cpu_mesh_count();
    wait_for(&mut scene, "shell_ao_ready");
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        &mut Uploader::default(),
        &mut scene.command_queue,
    );
    let roof = named(&scene, "radio_tower_station_grass_roofs").unwrap();
    assert!(scene.world.children_of(roof).iter().any(|&child| scene.visuals.instance_handle_for_component(child).is_some()));
    let expected = 1.0 - std::f32::consts::FRAC_1_SQRT_2;
    for x in [-1.55, 1.55] {
        for z in [-1.55, 1.55] {
            let has_corner_sample = (first_combined..scene.render_assets.cpu_mesh_count())
                .filter_map(|index| scene.render_assets.cpu_mesh(CpuMeshHandle(index as u32)))
                .any(|mesh| {
                    mesh.vertices.iter().any(|vertex| {
                        let [vx, vy, vz] = vertex.pos;
                        (vx - x).abs() < 1e-4
                            && (vy - 1.0).abs() < 1e-4
                            && (vz - z).abs() < 1e-4
                            && (vertex.uv[0] - expected).abs() < 1e-4
                    })
                });
            assert!(has_corner_sample, "missing diagonal AO at ({x}, {z})");
        }
    }
}

#[test]
fn radio_tower_skyline_batches_geometry_and_pulses_light_and_halo_together() {
    use super::rocket_motion_tests::Uploader;
    use crate::engine::ecs::component::{ColorComponent, PointLightComponent, TransformComponent};

    let mut scene = load(
        r#"
        import { radio_tower_skyline } from "../assets/components/radio_tower_skyline.mms"
        Clock.bpm(120.0)
        radio_tower_skyline([-0.70, 0.38, 0.60])
        "#,
        "examples/_radio_tower_skyline_test.mms",
    );
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    advance(&mut scene, &clock);
    scene.systems.prepare_render(
        &mut scene.world,
        &mut scene.visuals,
        &mut scene.render_assets,
        &mut Uploader::default(),
        &mut scene.command_queue,
    );
    for label in [
        "radio_tower_skyline_steel_near",
        "radio_tower_skyline_steel_far",
        "radio_tower_skyline_steel_gantry",
        "radio_tower_skyline_concrete",
    ] {
        let batch = named(&scene, label).unwrap();
        assert!(scene.visuals.instance_handle_for_component(batch).is_some());
        assert!(scene.world.children_of(batch).iter().all(|&child| {
            scene
                .world
                .get_component_by_id_as::<TransformComponent>(child)
                .is_none()
        }));
    }

    let intensity = |scene: &Universe, tower| {
        let point = named(scene, &format!("radio_tower_beacon_light_{tower}")).unwrap();
        let color = named(scene, &format!("radio_tower_beacon_color_{tower}")).unwrap();
        let intensity = scene
            .world
            .get_component_by_id_as::<PointLightComponent>(point)
            .unwrap()
            .intensity;
        let alpha = scene
            .world
            .get_component_by_id_as::<ColorComponent>(color)
            .unwrap()
            .rgba[3];
        assert!((intensity - 5.0 * alpha).abs() < 1e-5);
        intensity
    };
    let mut last = 0.0;
    let mut flashes = 0;
    let mut saw_fade = false;
    let mut saw_only_far = false;
    for _ in 0..410 {
        advance(&mut scene, &clock);
        let near = intensity(&scene, "near");
        let far = intensity(&scene, "far");
        flashes += usize::from(near - last > 4.5);
        saw_fade |= near > 0.5 && near < 3.0;
        saw_only_far |= near == 0.0 && far > 1.0;
        last = near;
    }
    assert!(flashes >= 2, "expected a sharp flash in each cycle");
    assert!(saw_fade, "expected intermediate values during the fade");
    assert!(saw_only_far, "expected the two towers to flash separately");
    assert_eq!(scene.visuals.lights().len(), 2);
    assert!(
        scene
            .visuals
            .lights()
            .iter()
            .any(|light| light.intensity > 0.0)
    );
}

fn signal(scene: &mut Universe, name: &str) {
    scene.command_queue.push_event(
        named(scene, "stock_events").unwrap(),
        EventSignal::DataEvent {
            name: name.into(),
            payload: None,
        },
    );
}

#[test]
fn radio_tower_shelf_lod_keeps_pickup_identity_and_restock_progress() {
    let mut scene = load(
        r##"
        import { shared_ammo_stock } from "../assets/components/network/shared_ammo_stock.mms"
        Clock.bpm(120.0)
        let stock = shared_ammo_stock(null, true, 1.0, 2.0)
        let shelf = T {
            LOD.radius(0.0).hysteresis(0.0) {
                T {
                    stock.add("test_round", fn(name) { return T { name = name } })
                    stock.add("carried_round", fn(name) { return T { name = name } })
                }
                LOD.level(8.0) {}
            }
        }
        shelf
        let hand = T.position(20.0, 0.0, 0.0) {}
        hand
        let events = T { name = "stock_events" }
        events
        on(events, "DataEvent", fn(action) {
            if action == "Carry" { hand.attach(shelf.query("#carried_round")) }
            if action == "Consume" {
                let round = shelf.query("#test_round")
                round.on_consumed()
                round.remove_subtree()
            }
        })
        "##,
        "examples/_radio_tower_stock_test.mms",
    );
    let clock = Arc::new(TestClock::default());
    scene.systems.clock.set_driver(clock.clone());
    advance(&mut scene, &clock);
    let first = named(&scene, "test_round").unwrap();
    let carried = named(&scene, "carried_round").unwrap();
    let view = |scene: &mut Universe, x| {
        scene
            .systems
            .lod
            .tick(&mut scene.world, Some([x, 0.0, 0.0]));
    };
    view(&mut scene, 7.99);
    assert!(!scene.world.render_hidden_under(first));
    signal(&mut scene, "Carry");
    advance(&mut scene, &clock);
    view(&mut scene, 8.01);
    assert!(scene.world.render_hidden_under(first));
    assert!(!scene.world.render_hidden_under(carried));
    assert_eq!(named(&scene, "test_round"), Some(first));
    view(&mut scene, 7.99);
    assert!(!scene.world.render_hidden_under(first));

    signal(&mut scene, "Consume");
    for _ in 0..70 {
        advance(&mut scene, &clock);
        view(&mut scene, 8.01);
    }
    assert!(named(&scene, "test_round").is_none());
    assert!(named(&scene, "test_round_restock_1").is_none());
    for _ in 0..70 {
        advance(&mut scene, &clock);
        view(&mut scene, 8.01);
    }
    let restocked = named(&scene, "test_round_restock_1").unwrap();
    assert!(scene.world.render_hidden_under(restocked));
    view(&mut scene, 7.99);
    assert!(!scene.world.render_hidden_under(restocked));
    assert_eq!(named(&scene, "test_round_restock_1"), Some(restocked));
}

#[test]
fn radio_tower_shared_stock_updates_late_joined_peers_and_repeats_requests() {
    use std::{net::UdpSocket, time::Duration};
    let host_port = UdpSocket::bind("127.0.0.1:0").unwrap();
    let client_port = UdpSocket::bind("127.0.0.1:0").unwrap();
    let ports = [
        host_port.local_addr().unwrap(),
        client_port.local_addr().unwrap(),
    ];
    drop((host_port, client_port));
    let load_peer = |index: usize| {
        load(
            &r##"
            import { shared_ammo_stock } from "../assets/components/network/shared_ammo_stock.mms"
            Clock.bpm(120.0)
            let socket = UdpSocket.bind("LOCAL_ADDRESS") {}
            socket
            let stock = shared_ammo_stock(socket, IS_HOST, 2.0, 2.0)
            let rack = T {
                for i in range(7) { stock.add("test_round_" + i, fn(name) { return T { name = name } }) }
            }
            rack
            let group = T {}
            group
            stock.connect(group, "PEER_ADDRESS")
            let events = T { name = "stock_events" }
            events
            on(events, "DataEvent", fn(action) {
                let item = rack.query("[name='" + action + "']")
                if item {
                    item.on_consumed()
                    item.remove_subtree()
                }
            })
            on_global("FrameTick", fn(event) { stock.tick(event.dt_sec) })
            "##
            .replace("LOCAL_ADDRESS", &ports[index].to_string())
            .replace("PEER_ADDRESS", &ports[1 - index].to_string())
            .replace("IS_HOST", if index == 0 { "true" } else { "false" }),
            "examples/_radio_stock_network_test.mms",
        )
    };
    let clock = Arc::new(TestClock::default());
    let mut host = load_peer(0);
    host.systems.clock.set_driver(clock.clone());
    signal(&mut host, "test_round_0");
    advance(&mut host, &clock);
    let mut client = load_peer(1);
    client.systems.clock.set_driver(clock.clone());
    let tick = |host: &mut Universe, client: &mut Universe, frames| {
        for _ in 0..frames {
            advance(host, &clock);
            client.update(1.0 / 120.0, &Default::default());
            std::thread::sleep(Duration::from_millis(3));
        }
    };
    tick(&mut host, &mut client, 140);
    assert!(named(&client, "test_round_0").is_none());
    assert!(named(&client, "test_round_6").is_some());
    signal(&mut client, "test_round_5");
    signal(&mut client, "test_round_6");
    tick(&mut host, &mut client, 90);
    for name in ["test_round_5", "test_round_6"] {
        assert!(named(&host, name).is_none(), "{name}");
    }
    tick(&mut host, &mut client, 300);
    for name in [
        "test_round_0_restock_1",
        "test_round_5_restock_1",
        "test_round_6_restock_1",
    ] {
        assert!(named(&host, name).is_some(), "host {name}");
        assert!(named(&client, name).is_some(), "client {name}");
    }
}

#[test]
fn radio_tower_line_alternates_its_supports_and_runs_the_train_end_to_end() {
    use crate::engine::ecs::system::transform_system::TransformSystem;

    let mut scene = load(
        r#"
        import { radio_tower_line } from "../assets/components/radio_tower_line.mms"
        let line = radio_tower_line({ at = [-100.0, 2.5, 30.0] length = 200.0 })
        line.root
        line.train.root
        "#,
        "examples/_radio_tower_line_test.mms",
    );
    scene.update(1.0 / 60.0, &Default::default());
    let position = |scene: &Universe, name: &str| {
        TransformSystem::world_position(&scene.world, named(scene, name).unwrap()).unwrap()
    };

    // A support every 50 m, alternating sides of the track (z = 30), each
    // with its beacon high on the face toward the track.
    for k in 0..4 {
        let beacon = position(&scene, &format!("radio_tower_beacon_line_{k}"));
        assert!((beacon[0] - (-75.0 + 50.0 * k as f32)).abs() < 1e-3, "{k}: {beacon:?}");
        assert_eq!(beacon[2] < 30.0, k % 2 == 0, "{k}: {beacon:?}");
        assert!((beacon[2] - 30.0).abs() > 3.0 && (beacon[2] - 30.0).abs() < 5.0);
        assert!(beacon[1] > 10.0);
    }
    assert!(named(&scene, "radio_tower_beacon_line_4").is_none());
    // The bed is solid.
    assert!(raycast(&scene.world, [0.0, 5.0, 30.0], [0.0, -1.0, 0.0], 3.0).is_some());

    // The train waits at the west end on the rails, then runs east.
    let start = position(&scene, "radio_tower_train_car_0");
    assert!((start[1] - 3.06).abs() < 1e-3, "{start:?}");
    assert!((start[2] - 30.0).abs() < 1e-3, "{start:?}");
    assert!(start[0] < -70.0, "{start:?}");
    for _ in 0..12 * 60 {
        scene.update(1.0 / 60.0, &Default::default());
    }
    let later = position(&scene, "radio_tower_train_car_0");
    assert!(later[0] > start[0] + 5.0, "{start:?} -> {later:?}");
    assert!((later[1] - start[1]).abs() < 1e-3 && (later[2] - 30.0).abs() < 1e-3);
}

#[test]
fn radio_morning_train_stops_beside_the_halt_with_no_support_in_the_lot() {
    use crate::engine::ecs::system::transform_system::TransformSystem;

    // Radio Morning's lower line: from the halt at x -120, clear of supports
    // along it (radio_tower_station.mms). With no station the train starts
    // standing at its west end stop.
    let mut scene = load(
        r#"
        import { radio_tower_line } from "../assets/components/radio_tower_line.mms"
        let line = radio_tower_line({ at = [-120.0, 2.5, 30.0] length = 220.0 clear = [0.0, 36.0] })
        line.root
        line.train.root
        "#,
        "examples/_radio_morning_halt_line_test.mms",
    );
    scene.update(1.0 / 60.0, &Default::default());
    assert!(named(&scene, "radio_tower_beacon_line_0").is_none(), "a support stands by the halt");
    assert!(named(&scene, "radio_tower_beacon_line_1").is_some());
    // Both cars stand along the halt's platform (x -119 to -90).
    for car in ["radio_tower_train_car_0", "radio_tower_train_car_1"] {
        let p = TransformSystem::world_position(&scene.world, named(&scene, car).unwrap()).unwrap();
        assert!(p[0] > -115.0 && p[0] < -94.0, "{car}: {p:?}");
    }
}

#[test]
fn subway_car_draws_boxes_from_30_m_and_nothing_from_100_m() {
    let mut scene = load(
        r#"
        import { subway_car } from "../assets/components/trains/subway_car.mms"
        let car = subway_car({})
        car.root
        "#,
        "examples/_subway_car_lod_test.mms",
    );
    scene.update(1.0 / 60.0, &Default::default());
    let [shell, far, light] = ["subway_car_shell", "subway_car_far", "subway_car_light"]
        .map(|name| named(&scene, name).unwrap());
    let view_from = |scene: &mut Universe, x: f32| {
        scene.systems.lod.tick(&mut scene.world, Some([x, 1.5, 0.0]));
        [shell, far, light].map(|id| !scene.world.render_hidden_under(id))
    };
    assert_eq!(view_from(&mut scene, 5.0), [true, false, true]);
    assert_eq!(view_from(&mut scene, 50.0), [false, true, false]);
    assert_eq!(view_from(&mut scene, 150.0), [false, false, false]);
    assert_eq!(view_from(&mut scene, 5.0), [true, false, true]);
    // Drawing only: the walls still collide from afar.
    view_from(&mut scene, 150.0);
    assert!(raycast(&scene.world, [2.0, 1.45, 0.0], [-1.0, 0.0, 0.0], 0.8).is_some());
}
