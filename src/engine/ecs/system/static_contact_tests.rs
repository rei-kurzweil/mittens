use super::*;
use crate::engine::ecs::component::{CollidableMode, CollisionShape};

fn add_zone(
    world: &mut World,
    center: [f32; 3],
    shape: CollisionShape,
    mode: CollidableMode,
) -> (ComponentId, ComponentId) {
    let frame = world
        .add_component(TransformComponent::new().with_position(center[0], center[1], center[2]));
    let transform = world
        .get_component_by_id_as_mut::<TransformComponent>(frame)
        .unwrap();
    transform.transform.set_matrix_world(transform.transform.model);
    let zone = world.add_component(ZoneComponent::new(shape));
    let collidable = world.add_component(match mode {
        CollidableMode::Static => CollidableComponent::static_(),
        CollidableMode::Obstacle => CollidableComponent::obstacle(),
        CollidableMode::Slide => CollidableComponent::slide(),
        CollidableMode::Sensor => CollidableComponent::sensor(),
    });
    world.add_child(frame, zone).unwrap();
    world.add_child(zone, collidable).unwrap();
    (frame, zone)
}

fn propagate(world: &mut World, target: ComponentId) {
    use crate::engine::ecs::system::{CameraSystem, LightSystem, TransformOperatorSystem};
    TransformSystem::new().transform_changed(
        world,
        &mut crate::engine::graphics::VisualWorld::default(),
        target,
        &mut TransformOperatorSystem::new(),
        &mut CameraSystem::new(),
        &mut LightSystem::new(),
    );
}

#[test]
fn compound_body_ignores_its_parts_and_accumulates_corner_corrections() {
    let mut world = World::default();
    let body = world.add_component(TransformComponent::new());
    for z in [-1.0, 1.0] {
        let (frame, zone) = add_zone(
            &mut world,
            [0.0, 0.0, z],
            CollisionShape::sphere_radius(0.5),
            CollidableMode::Slide,
        );
        world.add_child(body, frame).unwrap();
        let collider = world.children_of(zone)[0];
        *world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap() = CollidableComponent::slide().with_runtime_movement_target(Some(body));
    }
    let (own, _) = add_zone(
        &mut world,
        [0.0; 3],
        CollisionShape::cube_half_extents([2.0; 3]),
        CollidableMode::Static,
    );
    world.add_child(body, own).unwrap();
    propagate(&mut world, body);
    let mut system = StaticContactSystem::default();
    assert!(
        system.tick(&mut world).is_empty(),
        "a chassis must not collide with its own body panels"
    );
    add_zone(
        &mut world,
        [0.4, 0.0, -1.0],
        CollisionShape::cube_half_extents([0.1, 2.0, 0.6]),
        CollidableMode::Static,
    );
    add_zone(
        &mut world,
        [0.0, 0.0, 1.4],
        CollisionShape::cube_half_extents([2.0, 2.0, 0.1]),
        CollidableMode::Static,
    );
    system.tick(&mut world);
    let position = world
        .get_component_by_id_as::<TransformComponent>(body)
        .unwrap()
        .translation();
    assert!(
        (position[0] + 0.2).abs() < 1e-5 && (position[2] + 0.2).abs() < 1e-5,
        "each sphere's correction must preserve the other sphere's correction: {position:?}"
    );
    propagate(&mut world, body);
    assert!(
        system.tick(&mut world).is_empty(),
        "the resolved corner must remain stable"
    );
}

#[test]
fn owned_capsule_ignores_zones_elsewhere_on_its_movement_root() {
    // An avatar capsule's query owner is its AVC; a hitbox attached beside
    // the AVC under the same movement root is still part of the body.
    let mut world = World::default();
    let root = world.add_component(TransformComponent::new());
    let avatar = world.add_component(TransformComponent::new());
    world.add_child(root, avatar).unwrap();
    let (capsule, zone) = add_zone(
        &mut world,
        [0.0, 0.9, 0.0],
        CollisionShape::capsule_y(0.28, 0.6),
        CollidableMode::Slide,
    );
    world.add_child(avatar, capsule).unwrap();
    let collider = world.children_of(zone)[0];
    let mut slide = CollidableComponent::slide().with_runtime_movement_target(Some(root));
    slide.query_owner = Some(avatar);
    *world
        .get_component_by_id_as_mut::<CollidableComponent>(collider)
        .unwrap() = slide;
    // Like player_hitbox: read-only moving geometry, an obstacle for others.
    let (hitbox, hitbox_zone) = add_zone(
        &mut world,
        [0.0, 1.2, 0.0],
        CollisionShape::cube_half_extents([0.24, 0.5, 0.22]),
        CollidableMode::Slide,
    );
    let hitbox_collider = world.children_of(hitbox_zone)[0];
    world
        .get_component_by_id_as_mut::<CollidableComponent>(hitbox_collider)
        .unwrap()
        .response = CollisionResponse::ReadOnly;
    world.add_child(root, hitbox).unwrap();
    propagate(&mut world, root);
    let mut system = StaticContactSystem::default();
    assert!(
        system.tick(&mut world).is_empty(),
        "a capsule must not push its own rig away from its hitbox"
    );
    assert_eq!(
        world
            .get_component_by_id_as::<TransformComponent>(root)
            .unwrap()
            .translation(),
        [0.0; 3]
    );
}

#[test]
fn fixed_substeps_land_on_thin_floor_and_preserve_tangent_speed() {
    fn run(render_dt: f32, frames: usize, gravity: bool) -> ([f32; 3], [f32; 3]) {
        let mut world = World::default();
        add_zone(
            &mut world,
            [0.0, -0.01, 0.0],
            CollisionShape::cube_half_extents([5.0, 0.01, 5.0]),
            CollidableMode::Static,
        );
        let mut state = VelocityComponent::new();
        state
            .set_linear_local([1.0, if gravity { 0.0 } else { -120.0 }, 0.0])
            .unwrap();
        let owner = world.add_component(state);
        if gravity {
            let provider =
                world.add_component(crate::engine::ecs::component::GravityComponent::new());
            world.add_child(provider, owner).unwrap();
        }
        let (target, _) = add_zone(
            &mut world,
            [0.0, 1.0, 0.0],
            CollisionShape::capsule_y(0.25, 0.6),
            CollidableMode::Slide,
        );
        world.add_child(owner, target).unwrap();
        propagate(&mut world, target);
        let mut contact = StaticContactSystem::default();
        contact.tick(&mut world);
        let mut velocity = VelocitySystem::default();
        let mut emit = crate::engine::ecs::RxWorld::default();
        for _ in 0..frames {
            for _ in 0..velocity.take_steps(render_dt) {
                velocity.step(&mut world, &mut emit);
                propagate(&mut world, target);
                for changed in contact.tick(&mut world) {
                    propagate(&mut world, changed);
                }
            }
        }
        (
            TransformSystem::world_position(&world, target).unwrap(),
            world
                .get_component_by_id_as::<VelocityComponent>(owner)
                .unwrap()
                .linear_local_mps,
        )
    }
    let (position, speed) = run(1.0 / 60.0, 30, false);
    assert!((position[1] - 0.85).abs() < 1.0e-4);
    assert!((position[0] - 0.5).abs() < 1.0e-4);
    assert_eq!(speed, [1.0, 0.0, 0.0]);
    let (other_position, other_speed) = run(1.0 / 120.0, 60, false);
    for axis in 0..3 {
        assert!((position[axis] - other_position[axis]).abs() < 1.0e-5);
    }
    assert_eq!(speed, other_speed);
    let (fallen, resting) = run(1.0 / 60.0, 60, true);
    assert!((fallen[1] - 0.85).abs() < 1.0e-4);
    assert_eq!(resting, [1.0, 0.0, 0.0]);
    let (other, other_resting) = run(1.0 / 120.0, 120, true);
    for axis in 0..3 {
        assert!((fallen[axis] - other[axis]).abs() < 1.0e-5);
    }
    assert_eq!(resting, other_resting);
}

#[test]
fn scaled_demo_cube_lands_and_falls_again_after_support_removal() {
    use crate::engine::ecs::component::GravityComponent;
    let mut world = World::default();
    let (floor_frame, floor_zone) = add_zone(
        &mut world,
        [0.0, -0.2, 0.0],
        CollisionShape::cube_half_extents([0.5; 3]),
        CollidableMode::Static,
    );
    world
        .get_component_by_id_as_mut::<TransformComponent>(floor_frame)
        .unwrap()
        .transform
        .scale = [10.0, 0.4, 10.0];
    let floor = world
        .get_component_by_id_as_mut::<TransformComponent>(floor_frame)
        .unwrap();
    floor.transform.recompute_model();
    propagate(&mut world, floor_frame);
    let gravity = world.add_component(GravityComponent::new().with_coefficient(0.5));
    let owner = world.add_component(VelocityComponent::new());
    let (target, _) = add_zone(
        &mut world,
        [0.0, 2.0, 0.0],
        CollisionShape::cube_half_extents([0.5; 3]),
        CollidableMode::Slide,
    );
    let cube = world
        .get_component_by_id_as_mut::<TransformComponent>(target)
        .unwrap();
    cube.transform.scale = [0.5; 3];
    cube.transform.recompute_model();
    world.add_child(gravity, owner).unwrap();
    world.add_child(owner, target).unwrap();
    propagate(&mut world, target);
    let mut contact = StaticContactSystem::default();
    contact.tick(&mut world);
    let mut velocity = VelocitySystem::default();
    let mut emit = crate::engine::ecs::RxWorld::default();
    for _ in 0..240 {
        velocity.step(&mut world, &mut emit);
        propagate(&mut world, target);
        for changed in contact.tick(&mut world) {
            propagate(&mut world, changed);
        }
    }
    assert!((TransformSystem::world_position(&world, target).unwrap()[1] - 0.25).abs() < 1.0e-5);
    assert_eq!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .linear_local_mps,
        [0.0; 3]
    );
    assert!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .grounded
    );
    world
        .get_component_by_id_as_mut::<ZoneComponent>(floor_zone)
        .unwrap()
        .enabled = false;
    velocity.step(&mut world, &mut emit);
    propagate(&mut world, target);
    assert!(contact.tick(&mut world).is_empty());
    assert!(
        !world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .grounded
    );
    assert!(TransformSystem::world_position(&world, target).unwrap()[1] < 0.25);
    assert!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .linear_local_mps[1]
            < 0.0
    );
}

#[test]
fn contact_never_clears_an_unrelated_ancestor_velocity() {
    let mut world = World::default();
    let mut state = VelocityComponent::new();
    state.set_linear_local([0.0, -3.0, 0.0]).unwrap();
    let owner = world.add_component(state);
    let driven = world.add_component(TransformComponent::new());
    let proxy = world.add_component(TransformComponent::new());
    world.add_child(owner, driven).unwrap();
    world.add_child(driven, proxy).unwrap();
    remove_inward_velocity(&mut world, proxy, [0.0, 1.0, 0.0]);
    assert_eq!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .linear_local_mps,
        [0.0, -3.0, 0.0]
    );
    remove_inward_velocity(&mut world, driven, [0.0, 1.0, 0.0]);
    assert_eq!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .linear_local_mps,
        [0.0; 3]
    );
}

#[test]
fn capsule_separates_from_floor_without_blocking_tangent_motion() {
    let mut world = World::default();
    let (_floor_frame, _floor) = add_zone(
        &mut world,
        [0.0, -0.05, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.05, 5.0]),
        CollidableMode::Static,
    );
    let (mover, _zone) = add_zone(
        &mut world,
        [1.0, 0.7, 0.0],
        CollisionShape::capsule_y(0.25, 0.6),
        CollidableMode::Slide,
    );
    let changed = StaticContactSystem::default().tick(&mut world);
    assert_eq!(changed, vec![mover]);
    let local = world
        .get_component_by_id_as::<TransformComponent>(mover)
        .unwrap()
        .transform
        .translation;
    assert!((local[1] - 0.85).abs() < 1.0e-4);
    assert_eq!(local[0], 1.0);
}

#[test]
fn capsule_resolves_floor_and_box_side_in_one_step() {
    let mut world = World::default();
    add_zone(
        &mut world,
        [0.0, -0.05, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.05, 5.0]),
        CollidableMode::Static,
    );
    add_zone(
        &mut world,
        [0.0, 0.4, 0.0],
        CollisionShape::cube_half_extents([0.425, 0.4, 0.425]),
        CollidableMode::Static,
    );
    let (mover, _) = add_zone(
        &mut world,
        [0.6, 0.8, 0.2],
        CollisionShape::capsule_y(0.28, 0.57),
        CollidableMode::Slide,
    );
    let mut system = StaticContactSystem::default();
    assert_eq!(system.tick(&mut world), vec![mover]);
    let position = world
        .get_component_by_id_as::<TransformComponent>(mover)
        .unwrap()
        .transform
        .translation;
    assert!((position[0] - 0.705).abs() < 1.0e-4);
    assert!((position[1] - 0.85).abs() < 1.0e-4);
    assert_eq!(position[2], 0.2);
    assert_eq!(system.non_convergences, 0);
}

#[test]
fn capsule_crossing_thin_floor_is_caught() {
    let mut world = World::default();
    let (_floor_frame, _floor) = add_zone(
        &mut world,
        [0.0, -0.01, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.01, 5.0]),
        CollidableMode::Static,
    );
    let (mover, _zone) = add_zone(
        &mut world,
        [0.0, 1.0, 0.0],
        CollisionShape::capsule_y(0.25, 0.6),
        CollidableMode::Slide,
    );
    let mut system = StaticContactSystem::default();
    assert!(system.tick(&mut world).is_empty());
    let transform = world
        .get_component_by_id_as_mut::<TransformComponent>(mover)
        .unwrap();
    transform.transform.translation[1] = -1.0;
    transform.transform.recompute_model();
    transform.transform.set_matrix_world(transform.transform.model);
    assert_eq!(system.tick(&mut world), vec![mover]);
    let local = world
        .get_component_by_id_as::<TransformComponent>(mover)
        .unwrap()
        .transform
        .translation;
    assert!((local[1] - 0.85).abs() < 1.0e-4);
}

#[test]
fn offset_capsule_corrects_explicit_root() {
    let mut world = World::default();
    add_zone(
        &mut world,
        [0.0, -0.05, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.05, 5.0]),
        CollidableMode::Static,
    );
    let root = world.add_component(TransformComponent::new());
    let (proxy, zone) = add_zone(
        &mut world,
        [0.0, 0.7, 0.0],
        CollisionShape::capsule_y(0.25, 0.6),
        CollidableMode::Slide,
    );
    world.add_child(root, proxy).unwrap();
    let collidable = world.children_of(zone)[0];
    *world
        .get_component_by_id_as_mut::<CollidableComponent>(collidable)
        .unwrap() = CollidableComponent::slide().with_runtime_movement_target(Some(root));
    assert_eq!(StaticContactSystem::default().tick(&mut world), vec![root]);
    assert!(
        (world
            .get_component_by_id_as::<TransformComponent>(root)
            .unwrap()
            .transform
            .translation[1]
            - 0.15)
            .abs()
            < 1.0e-4
    );
    assert_eq!(
        world
            .get_component_by_id_as::<TransformComponent>(proxy)
            .unwrap()
            .transform
            .translation[1],
        0.7
    );
}
#[test]
fn yawed_stage_has_real_box_contacts_and_catches_fast_capsule_falls() {
    let mut world = World::default();
    let (floor, _) = add_zone(
        &mut world,
        [0.0; 3],
        CollisionShape::cube_half_extents([2.0, 0.1, 0.3]),
        CollidableMode::Static,
    );
    let t = world
        .get_component_by_id_as_mut::<TransformComponent>(floor)
        .unwrap();
    t.transform.rotation = TransformComponent::new()
        .with_rotation_euler(0.0, std::f32::consts::FRAC_PI_4, 0.0)
        .transform
        .rotation;
    t.transform.recompute_model();
    t.transform.set_matrix_world(t.transform.model);
    let (target, _) = add_zone(
        &mut world,
        [1.0, 0.9, 1.0],
        CollisionShape::capsule_y(0.25, 0.75),
        CollidableMode::Slide,
    );
    let mut system = StaticContactSystem::default();
    assert!(
        system.tick(&mut world).is_empty(),
        "a corner of the world AABB is outside the yawed box"
    );
    let t = world
        .get_component_by_id_as_mut::<TransformComponent>(target)
        .unwrap();
    t.transform.translation = [1.0, 0.9, -1.0];
    t.transform.recompute_model();
    t.transform.set_matrix_world(t.transform.model);
    assert_eq!(system.tick(&mut world), vec![target]);
    assert!(
        (world
            .get_component_by_id_as::<TransformComponent>(target)
            .unwrap()
            .transform
            .translation[1]
            - 1.1)
            .abs()
            < 1.0e-5
    );
    let t = world
        .get_component_by_id_as_mut::<TransformComponent>(target)
        .unwrap();
    t.transform.translation[1] = -3.0;
    t.transform.recompute_model();
    t.transform.set_matrix_world(t.transform.model);
    assert_eq!(system.tick(&mut world), vec![target]);
    assert!(
        (world
            .get_component_by_id_as::<TransformComponent>(target)
            .unwrap()
            .transform
            .translation[1]
            - 1.1)
            .abs()
            < 1.0e-5
    );
}
#[test]
fn authored_surface_friction_stops_edge_drift_at_the_same_fixed_step_across_render_rates() {
    fn run(mu: f32, render_dt: f32, frames: usize, with_floor: bool) -> ([f32; 3], [f32; 3]) {
        let mut world = World::default();
        if with_floor {
            let (_, floor_zone) = add_zone(
                &mut world,
                [0.0, -0.01, 0.0],
                CollisionShape::cube_half_extents([20.0, 0.01, 20.0]),
                CollidableMode::Static,
            );
            let surface = world.children_of(floor_zone)[0];
            let collidable = world
                .get_component_by_id_as_mut::<CollidableComponent>(surface)
                .unwrap();
            *collidable = collidable.clone().with_friction(mu).unwrap();
        }
        let owner = world.add_component(VelocityComponent::new());
        let gravity = world.add_component(crate::engine::ecs::component::GravityComponent::new());
        world.add_child(gravity, owner).unwrap();
        let (target, _) = add_zone(
            &mut world,
            [0.0, 1.0, 0.0],
            CollisionShape::capsule_y(0.25, 0.75),
            CollidableMode::Slide,
        );
        world.add_child(owner, target).unwrap();
        // Model the edge-contact projection implicated in the bug: an
        // oblique normal converts vertical falling speed into lateral speed.
        world
            .get_component_by_id_as_mut::<VelocityComponent>(owner)
            .unwrap()
            .set_linear_local([0.0, -4.0, 0.0])
            .unwrap();
        resolve_contact_velocity(&mut world, target, [1.0, 1.0, 0.0], 0.0);
        assert!(
            (world
                .get_component_by_id_as::<VelocityComponent>(owner)
                .unwrap()
                .linear_local_mps[0]
                - 2.0)
                .abs()
                < 1.0e-5
        );
        let mounts = super::super::AttachmentSystem::default();
        let mut contact = StaticContactSystem::default();
        let mut velocity = VelocitySystem::default();
        let mut emit = crate::engine::ecs::RxWorld::default();
        propagate(&mut world, target);
        for _ in 0..frames {
            for changed in contact.tick_excluding(&mut world, &mounts) {
                propagate(&mut world, changed);
            }
            for _ in 0..velocity.take_steps(render_dt) {
                velocity.step(&mut world, &mut emit);
                propagate(&mut world, target);
                for changed in contact.tick_substep(&mut world, &mounts) {
                    propagate(&mut world, changed);
                }
            }
            for changed in contact.tick_excluding(&mut world, &mounts) {
                propagate(&mut world, changed);
            }
        }
        (
            TransformSystem::world_position(&world, target).unwrap(),
            world
                .get_component_by_id_as::<VelocityComponent>(owner)
                .unwrap()
                .linear_local_mps,
        )
    }
    let (position, speed) = run(0.8, 1.0 / 60.0, 60, true);
    assert!(
        speed.iter().all(|v| v.abs() < 1.0e-5),
        "friction must stop grounded drift: {speed:?}"
    );
    assert!(
        position[0] < 0.5,
        "drift should settle near the landing: {position:?}"
    );
    for (dt, frames) in [(1.0 / 120.0, 120), (1.0 / 240.0, 240)] {
        let (other, other_speed) = run(0.8, dt, frames, true);
        for axis in 0..3 {
            assert!((position[axis] - other[axis]).abs() < 1.0e-5);
        }
        assert_eq!(speed, other_speed);
    }
    let (_, speed) = run(0.0, 1.0 / 60.0, 60, true);
    assert!(
        (speed[0] - 2.0).abs() < 1.0e-5,
        "zero friction must retain intentional tangent speed"
    );
    let (_, speed) = run(0.8, 1.0 / 60.0, 60, false);
    assert!(
        (speed[0] - 2.0).abs() < 1.0e-5,
        "there is no hidden airborne drag"
    );
}

#[test]
fn friction_uses_surface_normal_impulse_without_reversing_tangent_speed() {
    let mut world = World::default();
    let owner = world.add_component(VelocityComponent::new());
    let (target, _) = add_zone(
        &mut world,
        [0.0; 3],
        CollisionShape::capsule_y(0.25, 0.75),
        CollidableMode::Slide,
    );
    world.add_child(owner, target).unwrap();
    world
        .get_component_by_id_as_mut::<VelocityComponent>(owner)
        .unwrap()
        .set_linear_local([3.0, -2.0, 0.0])
        .unwrap();
    resolve_contact_velocity(&mut world, target, [0.0, 1.0, 0.0], 0.5);
    assert_eq!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .linear_local_mps,
        [2.0, 0.0, 0.0]
    );
    world
        .get_component_by_id_as_mut::<VelocityComponent>(owner)
        .unwrap()
        .set_linear_local([0.1, -2.0, 0.0])
        .unwrap();
    resolve_contact_velocity(&mut world, target, [0.0, 1.0, 0.0], 0.5);
    assert_eq!(
        world
            .get_component_by_id_as::<VelocityComponent>(owner)
            .unwrap()
            .linear_local_mps,
        [0.0; 3]
    );
}
#[derive(Default)]
struct ScanContact {
    previous_centers: HashMap<ComponentId, [f32; 3]>,
    candidate_pairs: u64,
    narrow_phase_tests: u64,
    correction_iterations: u64,
    non_convergences: u64,
}
impl ScanContact {
    fn tick_contacts(
        &mut self,
        world: &mut World,
        mounts: &super::super::AttachmentSystem,
        apply_friction: bool,
    ) -> Vec<ComponentId> {
        self.candidate_pairs = 0;
        self.narrow_phase_tests = 0;
        self.correction_iterations = 0;
        let collidables: Vec<_> = world
            .all_components()
            .filter_map(|id| {
                let c = world.get_component_by_id_as::<CollidableComponent>(id)?;
                let zone = world.parent_of(id)?;
                (c.enabled
                    && world
                        .get_component_by_id_as::<ZoneComponent>(zone)
                        .is_some_and(|z| z.enabled))
                .then_some((id, zone, c.mode, c.friction))
            })
            .collect();
        let live_movers: HashSet<_> = collidables
            .iter()
            .filter(|(_, _, mode, _)| *mode == CollidableMode::Slide)
            .map(|(_, zone, _, _)| *zone)
            .collect();
        self.previous_centers
            .retain(|zone, _| live_movers.contains(zone));
        let statics: Vec<_> = collidables
            .iter()
            .filter(|(_, _, mode, _)| *mode == CollidableMode::Static)
            .map(|(_, zone, _, friction)| (*zone, *friction))
            .collect();
        let mut changed = Vec::new();
        for (collidable_id, moving, mode, _) in collidables {
            if mode != CollidableMode::Slide {
                continue;
            }
            let Some((center, shape)) = zone_world_shape(world, moving) else {
                continue;
            };
            let previous = self
                .previous_centers
                .insert(moving, center)
                .unwrap_or(center);
            let Some(target) = movement_target(world, collidable_id, moving) else {
                continue;
            };
            if mounts.is_movement_root_mounted(world, target) {
                self.previous_centers.remove(&moving);
                continue;
            }
            let mut desired_center = center;
            for iteration in 0..6 {
                let mut corrected = false;
                for &(surface, friction) in &statics {
                    if surface == moving {
                        continue;
                    }
                    let Some((static_center, static_shape)) = surface_world_shape(world, surface)
                    else {
                        continue;
                    };
                    let (moving_min, moving_max) = shape_aabb(desired_center, shape);
                    let (previous_min, previous_max) = shape_aabb(previous, shape);
                    let (static_min, static_max) = shape_aabb(static_center, static_shape);
                    self.candidate_pairs += 1;
                    if !(0..3).all(|axis| {
                        moving_min[axis].min(previous_min[axis]) <= static_max[axis]
                            && static_min[axis] <= moving_max[axis].max(previous_max[axis])
                    }) {
                        continue;
                    }
                    self.narrow_phase_tests += 1;
                    let sweep = if iteration == 0 {
                        zone_query::sweep_capsule_floor(world, moving, surface, previous)
                            .ok()
                            .flatten()
                    } else {
                        None
                    };
                    let displacement = if let Some(hit) = sweep {
                        let half_height = match shape {
                            crate::engine::ecs::component::CollisionShape::CapsuleY {
                                radius,
                                half_segment,
                            } => radius + half_segment,
                            _ => 0.0,
                        };
                        [
                            0.0,
                            (hit.point[1] + half_height - desired_center[1]).max(0.0),
                            0.0,
                        ]
                    } else {
                        surface_translation(world, surface, desired_center, shape)
                            .unwrap_or([0.0; 3])
                    };
                    if displacement.iter().all(|v| v.abs() < 1.0e-6) {
                        continue;
                    }
                    resolve_contact_velocity(
                        world,
                        target,
                        displacement,
                        if apply_friction { friction } else { 0.0 },
                    );
                    for axis in 0..3 {
                        desired_center[axis] += displacement[axis];
                    }
                    corrected = true;
                    self.correction_iterations += 1;
                }
                if !corrected {
                    break;
                }
            }
            if statics.iter().any(|&(surface, _)| {
                surface != moving
                    && surface_world_shape(world, surface).is_some_and(|_| {
                        surface_translation(world, surface, desired_center, shape).is_some_and(
                            |displacement| displacement.iter().any(|v| v.abs() >= 1.0e-6),
                        )
                    })
            }) {
                self.non_convergences += 1;
            }
            let displacement: [f32; 3] = std::array::from_fn(|i| desired_center[i] - center[i]);
            if displacement.iter().all(|v| v.abs() < 1.0e-6) {
                continue;
            }
            let Some(target_world) = TransformSystem::world_position(world, target) else {
                continue;
            };
            let desired = std::array::from_fn(|i| target_world[i] + displacement[i]);
            let local = world_to_local(world, target, desired);
            if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(target) {
                t.transform.translation = local;
                t.transform.recompute_model();
                changed.push(target);
                self.previous_centers.insert(moving, desired_center);
            }
        }
        changed
    }
}

fn dense_fixture(count: usize) -> (World, ComponentId, ComponentId) {
    let mut world = World::default();
    add_zone(
        &mut world,
        [0.0, -0.5, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.5, 5.0]),
        CollidableMode::Static,
    );
    for i in 0..count {
        add_zone(
            &mut world,
            [20.0 + (i % 64) as f32 * 3.0, 0.0, (i / 64) as f32 * 3.0],
            CollisionShape::cube_half_extents([0.5; 3]),
            CollidableMode::Static,
        );
    }
    let (target, zone) = add_zone(
        &mut world,
        [0.0, 0.8, 0.0],
        CollisionShape::capsule_y(0.25, 0.75),
        CollidableMode::Slide,
    );
    (world, target, zone)
}

#[test]
fn indexed_contact_matches_original_scan_with_multiple_movers_and_edits() {
    let (mut indexed_world, indexed_target, _) = dense_fixture(256);
    let (mut scan_world, scan_target, _) = dense_fixture(256);
    let mut indexed = StaticContactSystem::default();
    let mut scan = ScanContact::default();
    let mounts = super::super::AttachmentSystem::default();
    for frame in 0..30 {
        for (world, target) in [
            (&mut indexed_world, indexed_target),
            (&mut scan_world, scan_target),
        ] {
            let transform = world
                .get_component_by_id_as_mut::<TransformComponent>(target)
                .unwrap();
            transform.transform.translation = [frame as f32 * 0.02, 0.8, 0.0];
            transform.transform.recompute_model();
            propagate(world, target);
            if frame == 10 {
                add_zone(
                    world,
                    [0.4, 0.5, 0.0],
                    CollisionShape::cube_half_extents([0.1, 0.5, 1.0]),
                    CollidableMode::Static,
                );
                add_zone(
                    world,
                    [-1.0, 0.7, 0.0],
                    CollisionShape::sphere_radius(0.3),
                    CollidableMode::Slide,
                );
            }
        }
        let indexed_changed = indexed.tick(&mut indexed_world);
        let scan_changed = scan.tick_contacts(&mut scan_world, &mounts, false);
        assert_eq!(indexed_changed, scan_changed, "writers at frame {frame}");
        for id in indexed_changed {
            let a = indexed_world
                .get_component_by_id_as::<TransformComponent>(id)
                .unwrap()
                .transform
                .translation;
            let b = scan_world
                .get_component_by_id_as::<TransformComponent>(id)
                .unwrap()
                .transform
                .translation;
            for axis in 0..3 {
                assert!(
                    (a[axis] - b[axis]).abs() < 1.0e-5,
                    "frame={frame}: {a:?} != {b:?}"
                );
            }
        }
        assert_eq!(indexed.non_convergences, scan.non_convergences);
    }
}

#[test]
fn corrections_discover_neighbors_outside_initial_bounds() {
    let mut world = World::default();
    // First box lifts the sphere; that exposes the ceiling outside its original bounds.
    add_zone(
        &mut world,
        [0.0, -0.5, 0.0],
        CollisionShape::cube_half_extents([2.0, 0.5, 2.0]),
        CollidableMode::Static,
    );
    add_zone(
        &mut world,
        [0.0, 0.45, 0.0],
        CollisionShape::cube_half_extents([2.0, 0.05, 2.0]),
        CollidableMode::Static,
    );
    add_zone(
        &mut world,
        [0.0, 0.05, 0.0],
        CollisionShape::sphere_radius(0.2),
        CollidableMode::Slide,
    );
    let mut indexed = StaticContactSystem::default();
    indexed.tick(&mut world);
    // The gap is exactly the diameter: resolving both surfaces yields a tangent pose.
    assert!(indexed.correction_iterations >= 1);
    assert_eq!(indexed.non_convergences, 0);
    assert!(
        indexed.narrow_phase_tests >= 3,
        "both neighbors must be visited"
    );
}

#[test]
fn distant_collidables_do_not_increase_exact_contact_tests() {
    let (mut small, _, _) = dense_fixture(0);
    let (mut dense, _, _) = dense_fixture(2048);
    let mut small_contact = StaticContactSystem::default();
    let mut dense_contact = StaticContactSystem::default();
    small_contact.tick(&mut small);
    dense_contact.tick(&mut dense);
    assert_eq!(
        small_contact.narrow_phase_tests,
        dense_contact.narrow_phase_tests
    );
    assert!(dense_contact.candidate_pairs < 10);
    assert!(dense_contact.bvh_node_visits < 150);
    let rebuilds = dense_contact.broad_phase.rebuilds;
    dense_contact.tick(&mut dense);
    assert_eq!(dense_contact.broad_phase.rebuilds, rebuilds);
}

#[test]
#[ignore = "manual baseline/indexed contact timing"]
fn profile_original_scan_against_retained_bvh() {
    let (mut indexed_world, _, _) = dense_fixture(4096);
    let (mut scan_world, _, _) = dense_fixture(4096);
    let mut indexed = StaticContactSystem::default();
    let mut scan = ScanContact::default();
    let mounts = super::super::AttachmentSystem::default();
    let started = Instant::now();
    indexed.tick(&mut indexed_world);
    let initial_indexed = started.elapsed();
    let started = Instant::now();
    scan.tick_contacts(&mut scan_world, &mounts, false);
    let initial_scan = started.elapsed();
    let started = Instant::now();
    for _ in 0..120 {
        indexed.tick(&mut indexed_world);
    }
    let indexed_time = started.elapsed();
    let started = Instant::now();
    for _ in 0..120 {
        scan.tick_contacts(&mut scan_world, &mounts, false);
    }
    let scan_time = started.elapsed();
    eprintln!(
        "contact benchmark debug={} statics=4097 movers=1 passes=120 first_scan_ms={:.3} first_indexed_ms={:.3} steady_scan_ms={:.4} steady_indexed_ms={:.4} scan_candidates={} indexed_candidates={} indexed_exact_tests={}",
        cfg!(debug_assertions),
        initial_scan.as_secs_f64() * 1000.0,
        initial_indexed.as_secs_f64() * 1000.0,
        scan_time.as_secs_f64() * 1000.0 / 120.0,
        indexed_time.as_secs_f64() * 1000.0 / 120.0,
        scan.candidate_pairs,
        indexed.candidate_pairs,
        indexed.narrow_phase_tests
    );
    assert!(indexed.candidate_pairs < scan.candidate_pairs);
}

#[path = "static_contact_read_only_tests.rs"]
mod read_only;

#[test]
fn horizontal_correction_never_moves_the_target_vertically() {
    // A sphere sunk into a thin floor beside a wall: a normal mover is pushed
    // out of the floor, a horizontal-only mover is pushed only off the wall.
    for horizontal in [false, true] {
        let mut world = World::default();
        add_zone(
            &mut world,
            [0.0, -0.05, 0.0],
            CollisionShape::cube_half_extents([5.0, 0.05, 5.0]),
            CollidableMode::Static,
        );
        add_zone(
            &mut world,
            [0.6, 0.5, 0.0],
            CollisionShape::cube_half_extents([0.2, 0.5, 2.0]),
            CollidableMode::Static,
        );
        let (mover, zone) = add_zone(
            &mut world,
            [0.25, -0.02, 0.0],
            CollisionShape::sphere_radius(0.2),
            CollidableMode::Slide,
        );
        let collider = world.children_of(zone)[0];
        world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap()
            .horizontal_correction = horizontal;
        StaticContactSystem::default().tick(&mut world);
        let local = world
            .get_component_by_id_as::<TransformComponent>(mover)
            .unwrap()
            .transform
            .translation;
        if horizontal {
            assert_eq!(local[1], -0.02, "no vertical push: {local:?}");
            assert!(local[0] < 0.25, "still pushed off the wall: {local:?}");
        } else {
            assert!(
                local[1] > 0.1,
                "a normal mover is lifted out of the floor: {local:?}"
            );
        }
    }
}

/// A vehicle-like frame at `origin` with a CollisionContext beneath it.
fn context_frame(
    world: &mut World,
    origin: [f32; 3],
    passthrough: bool,
) -> (ComponentId, ComponentId) {
    let vehicle = world
        .add_component(TransformComponent::new().with_position(origin[0], origin[1], origin[2]));
    let context =
        world.add_component(CollisionContextComponent::new().passthrough(passthrough));
    world.add_child(vehicle, context).unwrap();
    (vehicle, context)
}

fn translation(world: &World, id: ComponentId) -> [f32; 3] {
    world
        .get_component_by_id_as::<TransformComponent>(id)
        .unwrap()
        .translation()
}

fn move_to(world: &mut World, id: ComponentId, position: [f32; 3]) {
    let transform = world
        .get_component_by_id_as_mut::<TransformComponent>(id)
        .unwrap();
    transform.transform.translation = position;
    transform.transform.recompute_model();
    propagate(world, id);
}

#[test]
fn context_zones_collide_only_with_movers_pointed_at_them() {
    let mut world = World::default();
    let (vehicle, context) = context_frame(&mut world, [10.0, 0.0, 0.0], false);
    let (wall, _) = add_zone(
        &mut world,
        [0.0, 1.0, 0.0],
        CollisionShape::cube_half_extents([0.5, 1.0, 0.5]),
        CollidableMode::Static,
    );
    world.add_child(context, wall).unwrap();
    propagate(&mut world, vehicle);
    let start = [10.2, 1.0, 0.0];
    let (mover, _) = add_zone(
        &mut world,
        start,
        CollisionShape::Sphere { radius: 0.3 },
        CollidableMode::Slide,
    );
    let mut system = StaticContactSystem::default();

    // The interior wall is not in the world: a pedestrian overlapping it stays put.
    system.tick(&mut world);
    assert_eq!(translation(&world, mover), start);

    // Pointing the mover at the context (an id change) makes the wall solid.
    system.set_outbound_context(mover, Some(context));
    assert!(!system.tick(&mut world).is_empty());
    assert_ne!(translation(&world, mover), start);

    // And pointing it back at the world makes it pass through again.
    move_to(&mut world, mover, start);
    system.set_outbound_context(mover, None);
    system.tick(&mut world);
    assert_eq!(translation(&world, mover), start);
}

#[test]
fn passthrough_collides_with_the_world_but_not_the_vehicles_own_exterior() {
    let mut world = World::default();
    let (vehicle, context) = context_frame(&mut world, [30.0, 0.0, 0.0], true);
    // The hull is part of the vehicle but outside its context.
    let (hull, _) = add_zone(
        &mut world,
        [0.0, 1.0, 0.0],
        CollisionShape::cube_half_extents([0.5, 1.0, 0.5]),
        CollidableMode::Static,
    );
    world.add_child(vehicle, hull).unwrap();
    propagate(&mut world, vehicle);
    add_zone(
        &mut world,
        [20.0, 1.0, 0.0],
        CollisionShape::cube_half_extents([0.5, 1.0, 0.5]),
        CollidableMode::Static,
    );
    let add_mover = |world: &mut World, position: [f32; 3]| {
        add_zone(
            world,
            position,
            CollisionShape::Sphere { radius: 0.3 },
            CollidableMode::Slide,
        )
        .0
    };
    let by_world_wall = add_mover(&mut world, [20.2, 1.0, 0.0]);
    let by_own_hull = add_mover(&mut world, [30.2, 1.0, 0.0]);
    let pedestrian_by_hull = add_mover(&mut world, [30.2, 1.0, 0.0]);
    let mut system = StaticContactSystem::default();
    system.set_outbound_context(by_world_wall, Some(context));
    system.set_outbound_context(by_own_hull, Some(context));
    system.tick(&mut world);
    assert_ne!(
        translation(&world, by_world_wall),
        [20.2, 1.0, 0.0],
        "passthrough still collides with the world"
    );
    assert_eq!(
        translation(&world, by_own_hull),
        [30.2, 1.0, 0.0],
        "a rider ignores its own vehicle's exterior"
    );
    assert_ne!(
        translation(&world, pedestrian_by_hull),
        [30.2, 1.0, 0.0],
        "everyone else still hits the hull"
    );
}

#[test]
fn a_mover_carried_with_its_context_is_not_corrected_by_the_vehicles_motion() {
    let mut world = World::default();
    let (vehicle, context) = context_frame(&mut world, [10.0, 0.0, 0.0], false);
    let (floor, _) = add_zone(
        &mut world,
        [0.0, -0.1, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.1, 5.0]),
        CollidableMode::Static,
    );
    world.add_child(context, floor).unwrap();
    // A wall just ahead of the mover, across its world-space path below.
    let (wall, _) = add_zone(
        &mut world,
        [1.5, 1.0, 0.0],
        CollisionShape::cube_half_extents([0.5, 1.0, 2.0]),
        CollidableMode::Static,
    );
    world.add_child(context, wall).unwrap();
    propagate(&mut world, vehicle);
    let (mover, _) = add_zone(
        &mut world,
        [10.5, 0.31, 0.0],
        CollisionShape::Sphere { radius: 0.3 },
        CollidableMode::Slide,
    );
    let mut system = StaticContactSystem::default();
    system.set_outbound_context(mover, Some(context));
    system.tick(&mut world);
    assert_eq!(translation(&world, mover), [10.5, 0.31, 0.0]);

    // The vehicle and its rider move 3 m back together. The wall (local x 1
    // to 2) is now at world x 8 to 9, right across the rider's world-space
    // path from 10.5 to 7.5; relative to the vehicle the rider did not move,
    // so nothing corrects it.
    move_to(&mut world, vehicle, [7.0, 0.0, 0.0]);
    move_to(&mut world, mover, [7.5, 0.31, 0.0]);
    system.tick(&mut world);
    let position = translation(&world, mover);
    assert!(
        (0..3).all(|i| (position[i] - [7.5, 0.31, 0.0][i]).abs() < 1.0e-4),
        "{position:?}"
    );
}

#[test]
fn a_rider_boarding_sunk_into_its_decks_floor_settles_onto_it() {
    use crate::engine::ecs::system::CarryContact;
    let mut world = World::default();
    let (vehicle, context) = context_frame(&mut world, [10.0, 0.0, 0.0], false);
    // A thin deck floor, top at 0.
    let (floor, _) = add_zone(
        &mut world,
        [0.0, -0.1, 0.0],
        CollisionShape::cube_half_extents([5.0, 0.1, 5.0]),
        CollidableMode::Static,
    );
    world.add_child(context, floor).unwrap();
    propagate(&mut world, vehicle);
    let capsule = CollisionShape::capsule_y(0.25, 0.6);
    let board = |system: &mut StaticContactSystem, root: ComponentId| {
        system.apply_carry(CarryContact {
            root,
            context: Some(context),
            vehicle: Some(vehicle),
        });
    };

    // Boarding with its bottom 0.3 m into the floor (deeper than the slab's
    // middle), it comes up onto the top.
    let (sunk, _) = add_zone(&mut world, [10.0, 0.55, 0.0], capsule, CollidableMode::Slide);
    let mut system = StaticContactSystem::default();
    board(&mut system, sunk);
    system.tick(&mut world);
    let position = translation(&world, sunk);
    assert!((position[1] - 0.85).abs() < 1.0e-4, "{position:?}");

    // One standing a little above the floor is not pulled down onto it.
    let (above, _) = add_zone(&mut world, [12.0, 0.95, 0.0], capsule, CollidableMode::Slide);
    board(&mut system, above);
    system.tick(&mut world);
    assert_eq!(translation(&world, above), [12.0, 0.95, 0.0]);
}

/// Where a capsule (radius 0.25, half segment 0.6) at `from` ends after one
/// stick move to `to`, among boxes given as (center, half extents).
fn fly(boxes: &[([f32; 3], [f32; 3])], from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let mut world = World::default();
    for &(center, half) in boxes {
        add_zone(
            &mut world,
            center,
            CollisionShape::cube_half_extents(half),
            CollidableMode::Static,
        );
    }
    let (mover, _) = add_zone(
        &mut world,
        from,
        CollisionShape::capsule_y(0.25, 0.6),
        CollidableMode::Slide,
    );
    let mounts = super::super::AttachmentSystem::default();
    let mut system = StaticContactSystem::default();
    system.tick(&mut world);
    move_to(&mut world, mover, to);
    system.tick_locomotion(&mut world, &mounts);
    translation(&world, mover)
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0e-3)
}

#[test]
fn a_fast_move_stops_at_thin_walls_and_ceilings_and_slides_along_them() {
    let wall = ([0.0, 0.0, 0.0], [0.05, 5.0, 5.0]);
    let across = ([0.0, 0.0, 0.0], [5.0, 5.0, 0.05]);
    let ceiling = ([0.0, 3.0, 0.0], [5.0, 0.05, 5.0]);
    let head_on = fly(&[wall], [-1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
    assert!(near(head_on, [-0.3, 0.0, 0.0]), "{head_on:?}");
    let up = fly(&[ceiling], [0.0, 1.5, 0.0], [0.0, 5.0, 0.0]);
    assert!(near(up, [0.0, 2.1, 0.0]), "{up:?}");
    let sliding = fly(&[wall], [-1.0, 0.0, 0.0], [1.0, 0.0, 1.5]);
    assert!(near(sliding, [-0.3, 0.0, 1.5]), "{sliding:?}");
    let corner = fly(&[wall, across], [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0]);
    assert!(near(corner, [-0.3, 0.0, -0.3]), "{corner:?}");
    let clear = fly(&[wall], [-1.0, 0.0, 0.0], [-1.0, 0.0, 3.0]);
    assert!(near(clear, [-1.0, 0.0, 3.0]), "{clear:?}");
}

#[test]
fn a_scripted_jump_is_not_stopped_by_the_wall_between() {
    let mut world = World::default();
    add_zone(
        &mut world,
        [0.0; 3],
        CollisionShape::cube_half_extents([0.05, 5.0, 5.0]),
        CollidableMode::Static,
    );
    let (mover, _) = add_zone(
        &mut world,
        [-1.0, 0.0, 0.0],
        CollisionShape::capsule_y(0.25, 0.6),
        CollidableMode::Slide,
    );
    let mut system = StaticContactSystem::default();
    system.tick(&mut world);
    move_to(&mut world, mover, [1.0, 0.0, 0.0]);
    system.tick(&mut world);
    assert_eq!(translation(&world, mover), [1.0, 0.0, 0.0]);
}
