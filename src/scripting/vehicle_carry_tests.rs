//! A rider standing on a moving deck follows it (tilting with it),
//! collides with its CollisionContext, and leaves level, with the deck's speed.
use super::rocket_motion_tests::{TestClock, advance};
use crate::engine::Universe;
use crate::engine::ecs::component::VelocityComponent;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use std::sync::Arc;

fn named(scene: &Universe, label: &str) -> ComponentId {
    scene
        .world
        .all_components()
        .find(|&id| scene.world.component_label(id) == Some(label))
        .unwrap_or_else(|| panic!("missing {label}"))
}

fn position(scene: &Universe, label: &str) -> [f32; 3] {
    TransformSystem::world_position(&scene.world, named(scene, label)).unwrap()
}

fn event(scene: &mut Universe, name: &str) {
    scene.command_queue.push_event(
        named(scene, "carry_test_events"),
        EventSignal::DataEvent {
            name: name.into(),
            payload: None,
        },
    );
}

fn step(scene: &mut Universe, clock: &TestClock, frames: usize) {
    for _ in 0..frames {
        advance(scene, clock);
    }
}

#[test]
fn a_rider_follows_a_moving_deck_and_leaves_with_its_speed() {
    let source = r#"
        let deck_floor = T.position(0.0, -0.1, 0.0).scale(6.0, 0.2, 4.0) {
            Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
        }
        let deck = CollisionContext { name = "carry_test_deck" deck_floor }
        let board = Zone.cube([3.0, 0.6, 2.0]) { name = "carry_test_board" }
        let stay = Zone.cube([3.6, 2.0, 2.6]) { name = "carry_test_stay" }
        let board_frame = T.position(0.0, 0.6, 0.0) { board }
        let stay_frame = T.position(0.0, 1.5, 0.0) { stay }
        let carrier = Mountable.carry().entry_zone(stay).auto_mount_zone(board).context(deck) {}
        let platform = T.position(0.0, 1.0, 0.0) {
            name = "carry_test_platform"
            deck board_frame stay_frame carrier
        }
        let platform_motion = Velocity { name = "carry_test_platform_velocity" platform }
        platform_motion

        let rider_root = T.position(0.5, 1.35, 0.0) {
            name = "carry_test_rider"
            Zone.sphere(0.3) { Collidable.slide() {} }
        }
        let rider_velocity = Velocity { name = "carry_test_rider_velocity" rider_root }
        let rider_gravity = Gravity { rider_velocity }
        rider_gravity
        let rider = Rider.anchor(rider_root).movement_root(rider_root) {}
        rider_root.attach(rider)

        let events = T { name = "carry_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Go" { platform_motion.translate([2.0, 0.0, 0.0]) }
            if event == "Tilt" { platform_motion.rotate([0.2, 0.0, 0.0]) }
            if event == "Level" { platform_motion.rotate([-0.2, 0.0, 0.0]) }
            if event == "Jump" { rider_velocity.translate([0.0, 3.0, 8.0]) }
        })
    "#;
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(source, "examples/_vehicle_carry_test.mms")
        .unwrap();

    // The deck's floor lives only in its CollisionContext; boarding points
    // the rider at it, so the rider lands on it instead of falling through.
    step(&mut scene, &clock, 30);
    let rider = named(&scene, "carry_test_rider");
    let deck = named(&scene, "carry_test_deck");
    assert_eq!(scene.systems.static_contact.outbound_context(rider), Some(deck));
    let landed = position(&scene, "carry_test_rider");
    assert!((landed[1] - 1.3).abs() < 0.05, "standing on the deck: {landed:?}");

    // Two seconds at 2 m/s: the rider keeps its spot on the deck.
    event(&mut scene, "Go");
    step(&mut scene, &clock, 240);
    let platform = position(&scene, "carry_test_platform");
    let carried = position(&scene, "carry_test_rider");
    assert!((platform[0] - 4.0).abs() < 0.1, "platform moved: {platform:?}");
    assert!(
        (carried[0] - platform[0] - 0.5).abs() < 0.05 && (carried[1] - 1.3).abs() < 0.05,
        "rider kept its spot: {carried:?} on {platform:?}"
    );

    // The deck pitches about 11 degrees while moving: the rider keeps its
    // spot in the deck's own coordinates and tilts with it.
    event(&mut scene, "Tilt");
    step(&mut scene, &clock, 120);
    event(&mut scene, "Level");
    step(&mut scene, &clock, 2);
    let platform_world =
        TransformSystem::world_model(&scene.world, named(&scene, "carry_test_platform")).unwrap();
    let carried = position(&scene, "carry_test_rider");
    let on_deck = crate::utils::math::mat4_mul_vec4(
        crate::utils::math::mat4_inverse(platform_world).unwrap(),
        [carried[0], carried[1], carried[2], 1.0],
    );
    assert!(
        (on_deck[0] - 0.5).abs() < 0.1 && (on_deck[1] - 0.3).abs() < 0.05 && on_deck[2].abs() < 0.1,
        "rider kept its spot on the tilted deck: {on_deck:?}"
    );
    let pitch = |label: &str| {
        let model = TransformSystem::world_model(&scene.world, named(&scene, label)).unwrap();
        model[1][2].atan2(model[1][1])
    };
    let deck_pitch = pitch("carry_test_platform");
    assert!(deck_pitch.abs() > 0.15, "the deck tilted: {deck_pitch}");
    assert!(
        (pitch("carry_test_rider") - deck_pitch).abs() < 0.02,
        "the rider tilts with it"
    );

    // Jumping off the side ends the carry with the deck's speed kept.
    event(&mut scene, "Jump");
    step(&mut scene, &clock, 60);
    assert_eq!(scene.systems.static_contact.outbound_context(rider), None);
    let velocity = scene
        .world
        .get_component_by_id_as::<VelocityComponent>(named(&scene, "carry_test_rider_velocity"))
        .unwrap()
        .linear_local_mps;
    assert!((velocity[0] - 2.0).abs() < 0.2, "kept the deck's speed: {velocity:?}");
    let rotation = scene
        .world
        .get_component_by_id_as::<crate::engine::ecs::component::TransformComponent>(rider)
        .unwrap()
        .transform
        .rotation;
    assert!(
        rotation[0].abs() < 1e-4 && rotation[2].abs() < 1e-4,
        "stepping off levels the rider: {rotation:?}"
    );
}

/// The same ride, two physics steps a frame, with the deck's contents held
/// until the last step (`CollisionContext.step_barrier`) and without.
#[test]
fn a_ride_is_the_same_with_and_without_a_step_barrier() {
    use crate::engine::ecs::system::transform_deferral::BARRIERS_OFF;
    let source = r#"
        let deck = CollisionContext.step_barrier(true) {
            name = "carry_test_deck"
            T.position(0.0, -0.1, 0.0).scale(6.0, 0.2, 4.0) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
            // A wall the rider walks into.
            T.position(1.5, 0.5, 0.0).scale(0.2, 1.0, 4.0) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} }
            }
            T.position(-1.0, 0.0, 0.0) { T.position(0.0, 0.5, 0.0) { name = "carry_test_crate" R.cube() } }
        }
        let board = Zone.cube([3.0, 0.6, 2.0])
        let stay = Zone.cube([3.6, 2.0, 2.6])
        let carrier = Mountable.carry().entry_zone(stay).auto_mount_zone(board).context(deck) {}
        let platform = T.position(0.0, 1.0, 0.0) {
            name = "carry_test_platform"
            deck
            T.position(0.0, 0.6, 0.0) { board }
            T.position(0.0, 1.5, 0.0) { stay }
            carrier
        }
        let platform_motion = Velocity { platform }
        platform_motion
        let rider_root = T.position(0.5, 1.35, 0.0) {
            name = "carry_test_rider"
            Zone.sphere(0.3) { Collidable.slide() {} }
        }
        let rider_velocity = Velocity { rider_root }
        Gravity { rider_velocity }
        let rider = Rider.anchor(rider_root).movement_root(rider_root) {}
        rider_root.attach(rider)
        let events = T { name = "carry_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Go" { platform_motion.translate([12.0, 0.0, 0.0]) }
            if event == "Turn" { platform_motion.rotate([0.0, 0.4, 0.0]) }
            if event == "Walk" { rider_velocity.translate([1.5, 0.0, 0.0]) }
        })
    "#;
    let ride = |off: bool| {
        BARRIERS_OFF.with(|flag| flag.set(off));
        let clock = Arc::new(TestClock::default());
        let mut scene = Universe::new(World::default());
        scene.systems.clock.set_driver(clock.clone());
        scene
            .load_mms_source_at_path(source, "examples/_vehicle_carry_test.mms")
            .unwrap();
        let mut path = Vec::new();
        for frame in 0..180 {
            match frame {
                20 => event(&mut scene, "Go"),
                60 => event(&mut scene, "Turn"),
                90 => event(&mut scene, "Walk"),
                _ => {}
            }
            clock.advance_frames(2);
            scene.update(2.0 / 120.0, &Default::default());
            path.push(
                ["carry_test_platform", "carry_test_rider", "carry_test_crate"]
                    .map(|label| position(&scene, label)),
            );
        }
        let rider = named(&scene, "carry_test_rider");
        assert_eq!(
            scene.systems.static_contact.outbound_context(rider),
            Some(named(&scene, "carry_test_deck")),
            "still aboard"
        );
        BARRIERS_OFF.with(|flag| flag.set(false));
        path
    };
    let (held, full) = (ride(false), ride(true));
    assert!(full.last().unwrap()[0][0] > 10.0, "the platform moved");
    for (frame, (a, b)) in held.iter().zip(&full).enumerate() {
        for (a, b) in a.iter().zip(b) {
            assert!(
                (0..3).all(|i| (a[i] - b[i]).abs() < 1e-3),
                "frame {frame}: {a:?} with the barrier, {b:?} without"
            );
        }
    }
}

#[test]
fn a_rider_dropping_onto_a_subway_car_roof_rides_it() {
    let source = r#"
        import { subway_car } from "../assets/components/trains/subway_car.mms"
        let car = subway_car({ light = false })
        let car_motion = Velocity { name = "carry_test_car_velocity" car.root }
        car_motion

        let rider_root = T.position(0.5, 5.0, 2.0) {
            name = "carry_test_rider"
            Zone.sphere(0.3) { Collidable.slide() {} }
        }
        let rider_velocity = Velocity { rider_root }
        let rider_gravity = Gravity { rider_velocity }
        rider_gravity
        let rider = Rider.anchor(rider_root).movement_root(rider_root) {}
        rider_root.attach(rider)

        let events = T { name = "carry_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Go" { car_motion.translate([0.0, 0.0, 3.0]) }
        })
    "#;
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(source, "examples/_subway_roof_carry_test.mms")
        .unwrap();

    // The roof exists only in the car's deck; its roof board catches the
    // rider above it, so they land on the roof instead of dropping inside.
    step(&mut scene, &clock, 120);
    let rider = named(&scene, "carry_test_rider");
    let deck = named(&scene, "subway_car_deck_context");
    assert_eq!(scene.systems.static_contact.outbound_context(rider), Some(deck));
    let landed = position(&scene, "carry_test_rider");
    assert!((landed[1] - 3.85).abs() < 0.05, "standing on the roof: {landed:?}");

    // Two seconds at 3 m/s along the car: the rider keeps its spot on top.
    event(&mut scene, "Go");
    step(&mut scene, &clock, 240);
    let car = position(&scene, "subway_car");
    let carried = position(&scene, "carry_test_rider");
    assert!((car[2] - 6.0).abs() < 0.15, "the car moved: {car:?}");
    assert!(
        (carried[2] - car[2] - 2.0).abs() < 0.05 && (carried[1] - 3.85).abs() < 0.05,
        "rider kept its spot on the roof: {carried:?} on {car:?}"
    );
}

/// Both bodies hang under a turned, moved parent, as a parked truck does.
#[test]
fn a_fall_respawn_leaves_a_fleets_truck_and_lands_the_rest_in_its_area() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { fall_respawn } from "../assets/components/fall_respawn.mms"
            XR.off()
            fall_respawn("test_fall", { min_x = 3.0 max_x = 6.0 min_z = -1.0 max_z = 1.0 }, 0.0, 25.0)
            fn body(name: str) -> any {
                let root = T { name = name }
                let sphere = Zone.sphere(0.5) { Collidable.slide().movement_target(root) {} }
                root.attach(sphere)
                let frame = T.position(40.0, 0.0, 10.0).rotation(0.0, -1.5707963, 0.0) { root }
                frame
                return root
            }
            let truck = body("fallen_truck")
            truck.own_respawn = true
            let walker = body("fallen_walker")
            let events = T { name = "carry_test_events" }
            events
            on(events, "DataEvent", fn(event) {
                truck.set_translation([60.0, -30.0, 0.0], "world")
                walker.set_translation([80.0, -30.0, 0.0], "world")
            })
            "#,
            "examples/_fall_respawn_test.mms",
        )
        .unwrap();
    let clock = TestClock::default();
    step(&mut scene, &clock, 5);
    event(&mut scene, "Fall");
    step(&mut scene, &clock, 10);
    let truck = position(&scene, "fallen_truck");
    assert!((truck[1] + 30.0).abs() < 0.01, "the truck was moved to {truck:?}");
    let [x, y, z] = position(&scene, "fallen_walker");
    assert!(
        (3.0..=6.0).contains(&x) && (y - 1.0).abs() < 0.01 && (-1.0..=1.0).contains(&z),
        "landed at {:?}",
        [x, y, z]
    );
}

/// A peer at the wheel or in the bed is a hitbox inside the truck's own
/// slide spheres here: nothing pushes the truck away from them.
#[test]
fn a_peers_hitbox_aboard_leaves_the_truck_alone() {
    let mut scene = Universe::new(World::default());
    scene
        .load_mms_source_at_path(
            r#"
            import { pickup_sliding_colliders } from "../assets/components/vehicles/pickup_sliding_colliders.mms"
            import { player_hitbox } from "../assets/components/characters/player_hitbox.mms"
            XR.off()
            let truck = T { name = "boarded_truck" }
            truck.attach(pickup_sliding_colliders(truck))
            truck
            let passenger = player_hitbox("passenger_hit_zone")
            T.position(0.33, 1.78, 0.30) { passenger.root }
            let in_bed = player_hitbox("bed_hit_zone")
            T.position(0.2, 2.1, 1.7) { in_bed.root }
            "#,
            "examples/_boarded_truck_test.mms",
        )
        .unwrap();
    step(&mut scene, &TestClock::default(), 30);
    let truck = position(&scene, "boarded_truck");
    assert!(truck.iter().all(|v| v.abs() < 1e-4), "the truck was pushed to {truck:?}");
}

/// A deck a peer drives moves by its MotionBlend once a frame, two physics
/// steps here: a rider landing on it at its speed stays where they landed,
/// and keeps that place every frame.
#[test]
fn a_rider_lands_and_stays_put_on_a_deck_a_blend_moves() {
    let source = r#"
        let deck = CollisionContext {
            T.position(0.0, -0.1, 0.0).scale(8.0, 0.2, 4.0) {
                Zone.cube([0.5, 0.5, 0.5]) { Collidable.static().friction(0.85) {} }
            }
        }
        let board = Zone.cube([4.0, 0.6, 2.0])
        let stay = Zone.cube([4.6, 2.0, 2.6])
        let carrier = Mountable.carry().entry_zone(stay).auto_mount_zone(board).context(deck) {}
        let blend = MotionBlend.over(0.075).snap(4.0).settle(0.15) {}
        let platform = T.position(0.0, 1.0, 0.0) {
            name = "carry_test_platform"
            deck
            T.position(0.0, 0.6, 0.0) { board }
            T.position(0.0, 1.5, 0.0) { stay }
            carrier
            blend
        }
        platform
        let rider_root = T.position(0.5, 4.0, 0.0) {
            name = "carry_test_rider"
            Zone.sphere(0.3) { Collidable.slide() {} }
        }
        let rider_velocity = Velocity { rider_root }
        Gravity { rider_velocity }
        let rider = Rider.anchor(rider_root).movement_root(rider_root) {}
        rider_root.attach(rider)
        rider_velocity.translate([5.0, 0.0, 0.0])
        let state = { x = 0.0 }
        on_global("FrameTick", fn(event) {
            state.x = state.x + 5.0 * event.dt_sec
            blend.correct({ translation = [state.x, 1.0, 0.0] rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0]
                linear = [5.0, 0.0, 0.0] acceleration = [0.0, 0.0, 0.0] angular = [0.0, 0.0, 0.0] })
        })
    "#;
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(source, "examples/_blended_carry_test.mms")
        .unwrap();
    let mut offsets = Vec::new();
    for _ in 0..150 {
        clock.advance_frames(2);
        scene.update(2.0 / 120.0, &Default::default());
        let (deck, rider) = (
            position(&scene, "carry_test_platform"),
            position(&scene, "carry_test_rider"),
        );
        offsets.push([rider[0] - deck[0], rider[1] - deck[1]]);
    }
    assert!(position(&scene, "carry_test_platform")[0] > 8.0, "the deck moved");
    let last = offsets[149];
    assert!((last[1] - 0.3).abs() < 0.05, "standing on the deck: {last:?}");
    // In the air just before landing (a 2.7 m drop: about 45 frames).
    let falling = offsets[30];
    assert!(
        (last[0] - falling[0]).abs() < 0.5,
        "thrown along the deck: {falling:?} -> {last:?}"
    );
    for pair in offsets[100..].windows(2) {
        assert!(
            (pair[1][0] - pair[0][0]).abs() < 5e-3,
            "shakes on the deck: {pair:?}"
        );
    }
}

/// A rider in a moving subway car sits on one of its seats, rides there, and
/// stands up in the car again without being thrown toward its back.
#[test]
fn a_subway_rider_sits_down_and_stands_up_in_the_moving_car() {
    let source = r#"
        import { subway_car } from "../assets/components/trains/subway_car.mms"
        let car = subway_car({ name = "seat_test_car" light = false })
        let platform_motion = Velocity { car.root }
        platform_motion
        let rider_eyes = T.position(0.0, 1.2, 0.0) { name = "carry_test_eyes" }
        let rider_root = T.position(0.0, 1.5, 5.0) {
            name = "carry_test_rider"
            Zone.sphere(0.3) { Collidable.slide() {} }
            rider_eyes
        }
        let rider_velocity = Velocity { name = "carry_test_rider_velocity" rider_root }
        let rider_gravity = Gravity { rider_velocity }
        rider_gravity
        let rider = Rider.anchor(rider_eyes).movement_root(rider_root) {}
        rider_root.attach(rider)
        let events = T { name = "carry_test_events" }
        events
        on(events, "DataEvent", fn(event) {
            if event == "Go" { platform_motion.translate([0.0, 0.0, 4.0]) }
        })
    "#;
    let clock = Arc::new(TestClock::default());
    let mut scene = Universe::new(World::default());
    scene.systems.clock.set_driver(clock.clone());
    scene
        .load_mms_source_at_path(source, "examples/_subway_seat_test.mms")
        .unwrap();
    step(&mut scene, &clock, 30);
    event(&mut scene, "Go");
    step(&mut scene, &clock, 60);
    let rider = named(&scene, "carry_test_rider");
    let eyes = named(&scene, "carry_test_eyes");
    let deck = named(&scene, "seat_test_car_deck_context");
    assert_eq!(scene.systems.static_contact.outbound_context(rider), Some(deck));

    // Two seats either side of each of four spots along both walls.
    let at = position(&scene, "carry_test_rider");
    let mut grips: Vec<_> = scene
        .world
        .all_components()
        .filter(|&id| {
            scene
                .world
                .component_label(id)
                .is_some_and(|label| label.starts_with("seat_test_car_seat_") && label.ends_with("_grip"))
        })
        .collect();
    assert_eq!(grips.len(), 16);
    let distance = |id: &ComponentId| {
        let seat = scene.world.parent_of(*id).unwrap();
        let p = TransformSystem::world_position(&scene.world, seat).unwrap();
        (0..3).map(|i| (p[i] - at[i]).powi(2)).sum::<f32>()
    };
    grips.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
    let seat = scene.world.parent_of(grips[0]).unwrap();
    assert!(
        !scene.systems.attachment.try_mount_from_hit(
            &mut scene.world,
            eyes,
            grips[15],
            &mut scene.command_queue,
        ),
        "the far end of the car is out of reach"
    );
    assert!(scene.systems.attachment.try_mount_from_hit(
        &mut scene.world,
        eyes,
        grips[0],
        &mut scene.command_queue,
    ));
    let from_seat = |scene: &Universe| {
        let p = position(scene, "carry_test_eyes");
        let s = TransformSystem::world_position(&scene.world, seat).unwrap();
        [p[0] - s[0], p[1] - s[1], p[2] - s[2]]
    };
    step(&mut scene, &clock, 60);
    let sat = from_seat(&scene);
    assert!((sat[1] - 0.67).abs() < 0.05 && sat[2].abs() < 0.15, "eyes over the seat: {sat:?}");
    assert_eq!(scene.systems.static_contact.outbound_context(rider), None);

    assert!(scene.systems.attachment.try_dismount_for_pointer(
        &mut scene.world,
        eyes,
        &mut scene.command_queue,
    ));
    step(&mut scene, &clock, 60);
    assert_eq!(scene.systems.static_contact.outbound_context(rider), Some(deck));
    let stood = from_seat(&scene);
    assert!(stood[2].abs() < 0.2, "slid along the car after standing up: {stood:?}");
}
