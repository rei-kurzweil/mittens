//! Fixed-step acceleration and sphere projectile impacts; no script polling.
use super::{TransformSystem, collidable_bvh::CollidableBvh, zone_query::ZoneSweepHit};
use crate::engine::ecs::component::{
    AccelerationComponent, CollisionShape, ProjectileImpactComponent, VelocityComponent,
    ZoneComponent,
};
use crate::engine::ecs::{ComponentId, World};

pub(super) fn accelerate(world: &World, velocity: ComponentId, linear: &mut [f32; 3], dt: f32) {
    let mut cursor = world.parent_of(velocity);
    while let Some(id) = cursor {
        if world
            .get_component_by_id_as::<VelocityComponent>(id)
            .is_some()
        {
            break;
        }
        if let Some(a) = world.get_component_by_id_as::<AccelerationComponent>(id) {
            let direction_length = a.local.iter().map(|v| v * v).sum::<f32>().sqrt();
            if direction_length > 0.0 {
                let direction = a.local.map(|v| v / direction_length);
                let along = (0..3).map(|i| linear[i] * direction[i]).sum::<f32>();
                let addition = (direction_length * dt).min((a.max_speed - along).max(0.0));
                for i in 0..3 {
                    linear[i] += direction[i] * addition;
                }
            }
        }
        cursor = world.parent_of(id);
    }
}

/// A projectile can be hit by others only this long after its first step, so
/// shots leaving side by side don't meet at the muzzle.
const TARGET_ARMING_SEC: f32 = 0.2;

/// A projectile others can hit (`ProjectileImpact.target`), noted as it flies.
#[derive(Debug)]
struct Flight {
    zone: ComponentId,
    age: f32,
}

/// The world centre and radius of the sphere other projectiles hit on
/// `zone`'s projectile, while it flies as a target.
fn target_sphere(world: &World, zone: ComponentId) -> Option<([f32; 3], f32)> {
    let definition = world.get_component_by_id_as::<ZoneComponent>(zone)?;
    if !definition.enabled {
        return None;
    }
    let radius = world
        .children_of(zone)
        .iter()
        .find_map(|&child| world.get_component_by_id_as::<ProjectileImpactComponent>(child))?
        .target_radius;
    if radius <= 0.0 {
        return None;
    }
    let frame = super::zone_query::resolve_zone_frame(world, zone, definition).ok()?;
    Some((TransformSystem::world_position(world, frame)?, radius))
}

/// The first contact of a sphere of `radius` moving from `start` by `delta`
/// with the point `center`.
fn sweep_to_point(
    moving: ComponentId,
    surface: ComponentId,
    start: [f32; 3],
    delta: [f32; 3],
    center: [f32; 3],
    radius: f32,
    target_radius: f32,
) -> Option<ZoneSweepHit> {
    let from: [f32; 3] = std::array::from_fn(|i| start[i] - center[i]);
    let dot = |a: [f32; 3], b: [f32; 3]| (0..3).map(|i| a[i] * b[i]).sum::<f32>();
    let reach = radius + target_radius;
    let outside = dot(from, from) - reach * reach;
    let fraction = if outside <= 0.0 {
        0.0
    } else {
        let a = dot(delta, delta);
        let b = dot(from, delta);
        let discriminant = b * b - a * outside;
        if a <= 1.0e-12 || b >= 0.0 || discriminant < 0.0 {
            return None;
        }
        (-b - discriminant.sqrt()) / a
    };
    if fraction > 1.0 {
        return None;
    }
    let at: [f32; 3] = std::array::from_fn(|i| start[i] + delta[i] * fraction);
    let away: [f32; 3] = std::array::from_fn(|i| at[i] - center[i]);
    let distance = dot(away, away).sqrt();
    let normal = if distance > 1.0e-6 {
        away.map(|v| v / distance)
    } else {
        [0.0, 1.0, 0.0]
    };
    Some(ZoneSweepHit {
        moving,
        surface,
        fraction,
        point: std::array::from_fn(|i| center[i] + normal[i] * target_radius.min(distance)),
        normal,
    })
}

/// The zone that makes `target`, a transform a Velocity drives, a projectile.
pub(super) fn impact_zone(world: &World, target: ComponentId) -> Option<ComponentId> {
    world.children_of(target).iter().copied().find(|&id| {
        world.get_component_by_id_as::<ZoneComponent>(id).is_some()
            && world.children_of(id).iter().any(|&child| {
                world
                    .get_component_by_id_as::<ProjectileImpactComponent>(child)
                    .is_some()
            })
    })
}

#[derive(Debug, Default)]
pub(super) struct ProjectileMotion {
    /// Shared with the generic swept-zone producer: one draining consumer.
    pub(super) index: CollidableBvh,
    stack: Vec<usize>,
    candidates: Vec<usize>,
    flights: Vec<Flight>,
}
impl ProjectileMotion {
    /// Note a projectile others can hit, or age it by this step.
    fn note_flight(&mut self, zone: ComponentId, elapsed: f32) {
        match self.flights.iter_mut().find(|flight| flight.zone == zone) {
            Some(flight) => flight.age += elapsed,
            None => self.flights.push(Flight { zone, age: 0.0 }),
        }
    }

    /// The nearest contact with another projectile's target sphere.
    fn sweep_flights(
        &mut self,
        world: &World,
        zone: ComponentId,
        start: [f32; 3],
        delta: [f32; 3],
        radius: f32,
    ) -> Option<ZoneSweepHit> {
        self.flights
            .retain(|flight| target_sphere(world, flight.zone).is_some());
        let mut best: Option<ZoneSweepHit> = None;
        for flight in &self.flights {
            if flight.zone == zone || flight.age < TARGET_ARMING_SEC {
                continue;
            }
            let Some((center, target_radius)) = target_sphere(world, flight.zone) else {
                continue;
            };
            if let Some(hit) =
                sweep_to_point(zone, flight.zone, start, delta, center, radius, target_radius)
                && best.as_ref().is_none_or(|b| hit.fraction < b.fraction)
            {
                best = Some(hit);
            }
        }
        best
    }

    pub fn sweep(
        &mut self,
        world: &World,
        target: ComponentId,
        delta: [f32; 3],
        elapsed: f32,
    ) -> Option<(ComponentId, ZoneSweepHit)> {
        let zone = impact_zone(world, target)?;
        let definition = world.get_component_by_id_as::<ZoneComponent>(zone)?;
        if !definition.enabled {
            return None;
        }
        let CollisionShape::Sphere { radius } = definition.shape else {
            return None;
        };
        let frame = super::zone_query::resolve_zone_frame(world, zone, definition).ok()?;
        let matrix = TransformSystem::world_model(world, frame)?;
        let start = TransformSystem::world_position(world, frame)?;
        let scale = (0..3)
            .map(|axis| {
                (0..3)
                    .map(|i| matrix[axis][i] * matrix[axis][i])
                    .sum::<f32>()
                    .sqrt()
            })
            .fold(0.0f32, f32::max);
        let radius = radius * scale;
        let end = std::array::from_fn(|i| start[i] + delta[i]);
        if target_sphere(world, zone).is_some() {
            self.note_flight(zone, elapsed);
        }
        self.index.sync(world);
        self.index.query(
            std::array::from_fn(|i| start[i].min(end[i]) - radius),
            std::array::from_fn(|i| start[i].max(end[i]) + radius),
            &mut self.stack,
            &mut self.candidates,
        );
        let mut best = self.sweep_flights(world, zone, start, delta, radius);
        for &index in &self.candidates {
            let surface = self.index.surface(index);
            let mut cursor = Some(surface.zone);
            let mut own = false;
            while let Some(id) = cursor {
                if id == target {
                    own = true;
                    break;
                }
                cursor = world.parent_of(id);
            }
            if own {
                continue;
            }
            if let Some(hit) = surface.sphere_sweep(zone, start, end, radius) {
                if best.as_ref().is_none_or(|b| hit.fraction < b.fraction) {
                    best = Some(hit);
                }
            }
        }
        best.map(|hit| (zone, hit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{CollidableComponent, TransformComponent};
    fn wall(world: &mut World, z: f32) -> ComponentId {
        let frame = world.add_component(TransformComponent::new().with_position(0.0, 0.0, z));
        let t = world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap();
        t.transform.set_matrix_world(t.transform.model);
        let zone = world.add_component(ZoneComponent::cube([1.0, 1.0, 0.01]));
        let solid = world.add_component(CollidableComponent::static_());
        world.add_child(frame, zone).unwrap();
        world.add_child(zone, solid).unwrap();
        zone
    }
    #[test]
    fn rocket_native_sphere_sweep_finds_nearest_thin_wall_initial_overlap_and_miss() {
        let mut world = World::default();
        let target = world.add_component(TransformComponent::new());
        let zone = world.add_component(ZoneComponent::sphere(0.05));
        let marker = world.add_component(ProjectileImpactComponent::default());
        world.add_child(target, zone).unwrap();
        world.add_child(zone, marker).unwrap();
        wall(&mut world, -4.0);
        let near = wall(&mut world, -2.0);
        let mut motion = ProjectileMotion::default();
        let (_, hit) = motion.sweep(&world, target, [0.0, 0.0, -10.0], 0.02).unwrap();
        assert_eq!(hit.surface, near);
        assert!((hit.fraction - 0.194).abs() < 1e-4, "{hit:?}");
        assert!(hit.normal[2] > 0.99);
        assert!(motion.sweep(&world, target, [10.0, 0.0, 0.0], 0.02).is_none());
        wall(&mut world, 0.0);
        assert_eq!(
            motion
                .sweep(&world, target, [0.0, 0.0, -10.0], 0.02)
                .unwrap()
                .1
                .fraction,
            0.0
        );
    }
    fn projectile(world: &mut World, position: [f32; 3], target_radius: f32) -> (ComponentId, ComponentId) {
        let frame = world.add_component(
            TransformComponent::new().with_position(position[0], position[1], position[2]),
        );
        let t = world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap();
        t.transform.set_matrix_world(t.transform.model);
        let zone = world.add_component(ZoneComponent::sphere(0.05));
        let marker = world.add_component(ProjectileImpactComponent { target_radius });
        world.add_child(frame, zone).unwrap();
        world.add_child(zone, marker).unwrap();
        (frame, zone)
    }
    #[test]
    fn a_flying_target_is_hit_within_its_radius_once_armed() {
        let mut world = World::default();
        let (rocket, rocket_zone) = projectile(&mut world, [0.2, 0.0, -2.0], 0.175);
        let (bolt, _) = projectile(&mut world, [0.0; 3], 0.0);
        let ahead = [0.0, 0.0, -4.0];
        let mut motion = ProjectileMotion::default();
        // The rocket's first step: not armed yet.
        assert!(motion.sweep(&world, rocket, [0.0, 0.0, 0.1], 0.1).is_none());
        assert!(motion.sweep(&world, bolt, ahead, 0.1).is_none());
        for _ in 0..3 {
            motion.sweep(&world, rocket, [0.0, 0.0, 0.1], 0.1);
        }
        let (_, hit) = motion.sweep(&world, bolt, ahead, 0.1).unwrap();
        assert_eq!(hit.surface, rocket_zone);
        assert!((0.45..0.5).contains(&hit.fraction), "{hit:?}");
        // Outside its radius, or behind it: a miss.
        assert!(motion.sweep(&world, bolt, [4.0, 0.0, -4.0], 0.1).is_none());
        assert!(motion.sweep(&world, bolt, [0.0, 0.0, 4.0], 0.1).is_none());
        // The bolt isn't a target.
        assert!(motion.sweep(&world, rocket, [0.0, 0.0, 4.0], 0.1).is_none());
        // Gone once its zone is.
        world.remove_component_subtree(rocket).unwrap();
        assert!(motion.sweep(&world, bolt, ahead, 0.1).is_none());
    }
    #[test]
    fn rocket_native_acceleration_caps_projection_and_respects_nested_velocity_boundary() {
        let mut world = World::default();
        let provider = world.add_component(AccelerationComponent {
            local: [0.0, 0.0, -12.0],
            max_speed: 18.0,
            ..Default::default()
        });
        let velocity = world.add_component(VelocityComponent::new());
        let nested = world.add_component(VelocityComponent::new());
        world.add_child(provider, velocity).unwrap();
        world.add_child(velocity, nested).unwrap();
        let mut speed = [3.0, 0.0, -17.99];
        accelerate(&world, velocity, &mut speed, 1.0);
        assert_eq!(speed, [3.0, 0.0, -18.0]);
        accelerate(&world, nested, &mut speed, 1.0);
        assert_eq!(speed, [3.0, 0.0, -18.0]);
        let mut zero = [0.0; 3];
        accelerate(&world, nested, &mut zero, 1.0);
        assert_eq!(zero, [0.0; 3]);
    }
}
