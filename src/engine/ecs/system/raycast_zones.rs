//! Zones as raycast targets. A Zone with a direct `Raycastable` child is hit by
//! pointer and RayCast rays against its analytic shape, with no renderable or
//! visual instance behind it (docs/task/raycastable-zones.md).
use super::*;
use crate::engine::ecs::component::{CollisionShape, ZoneComponent};

impl RayCastSystem {
    /// Track `zone` as a raycast target while it has an enabled direct
    /// `Raycastable` child. Casts check this again, so a stale entry only
    /// costs a lookup until the next `prune_raycastable_zones`.
    pub(crate) fn notify_zone_raycastable(&mut self, world: &World, zone: ComponentId) {
        if zone_raycastable(world, zone).is_some() {
            self.raycastable_zones.insert(zone);
        } else {
            self.raycastable_zones.remove(&zone);
        }
    }

    /// Drop zones that were removed from the world.
    pub(super) fn prune_raycastable_zones(&mut self, world: &World) {
        if !self.raycastable_zones.is_empty() {
            self.raycastable_zones
                .retain(|&zone| world.get_component_record(zone).is_some());
        }
    }

    /// Add hits on raycastable zones to `hits` and re-sort them with the
    /// renderable hits (priority, then distance).
    pub(super) fn cast_against_zones(
        &self,
        world: &World,
        origin: [f32; 3],
        dir: [f32; 3],
        min_distance: f32,
        max_distance: f32,
        hits: &mut Vec<(ComponentId, f32)>,
    ) {
        if self.raycastable_zones.is_empty() {
            return;
        }
        let before = hits.len();
        for &zone in &self.raycastable_zones {
            if zone_raycastable(world, zone).is_none() {
                continue;
            }
            let Ok((shape, frame)) = crate::engine::ecs::system::zone_query::zone_shape_frame(world, zone) else {
                continue;
            };
            let Some(inverse) = math::mat4_inverse(frame) else {
                continue;
            };
            // An affine map keeps the ray parameter, so a local hit at t is
            // the world hit at t.
            let local_origin = Self::mat4_mul_vec4(inverse, [origin[0], origin[1], origin[2], 1.0]);
            let local_dir = Self::mat4_mul_vec4(inverse, [dir[0], dir[1], dir[2], 0.0]);
            let Some(t) = ray_shape(
                shape,
                [local_origin[0], local_origin[1], local_origin[2]],
                [local_dir[0], local_dir[1], local_dir[2]],
            ) else {
                continue;
            };
            if Self::distance_in_interval(t, min_distance, max_distance) {
                hits.push((zone, t));
            }
        }
        if hits.len() > before {
            Self::sort_hits_by_priority(world, hits);
        }
    }
}

/// The enabled `Raycastable` directly under `zone`. Raycastables on ancestors
/// do not make a zone hittable; zones opt in one by one.
fn zone_raycastable(world: &World, zone: ComponentId) -> Option<RaycastableComponent> {
    world.get_component_by_id_as::<ZoneComponent>(zone)?;
    world
        .children_of(zone)
        .iter()
        .find_map(|&child| world.get_component_by_id_as::<RaycastableComponent>(child))
        .copied()
        .filter(|marker| marker.enable)
}

/// Nearest non-negative ray parameter where the ray meets the shape's
/// surface. From inside, that is the exit point, as for a mesh hit.
fn ray_shape(shape: CollisionShape, origin: [f32; 3], dir: [f32; 3]) -> Option<f32> {
    match shape {
        CollisionShape::Cube { half_extents } => ray_box(origin, dir, half_extents),
        CollisionShape::Sphere { radius } => ray_sphere(origin, dir, [0.0; 3], radius),
        CollisionShape::CapsuleY {
            radius,
            half_segment,
        } => ray_capsule_y(origin, dir, radius, half_segment),
    }
}

fn first_non_negative(roots: impl IntoIterator<Item = f32>) -> Option<f32> {
    roots
        .into_iter()
        .filter(|t| t.is_finite() && *t >= 0.0)
        .min_by(f32::total_cmp)
}

fn ray_box(origin: [f32; 3], dir: [f32; 3], half: [f32; 3]) -> Option<f32> {
    let mut enter = f32::NEG_INFINITY;
    let mut exit = f32::INFINITY;
    for axis in 0..3 {
        if dir[axis].abs() < 1.0e-12 {
            if origin[axis].abs() > half[axis] {
                return None;
            }
            continue;
        }
        let a = (-half[axis] - origin[axis]) / dir[axis];
        let b = (half[axis] - origin[axis]) / dir[axis];
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
    }
    if enter > exit {
        return None;
    }
    first_non_negative([enter, exit])
}

/// Both roots of the ray/sphere quadratic, or none.
fn sphere_roots(origin: [f32; 3], dir: [f32; 3], center: [f32; 3], radius: f32) -> Option<[f32; 2]> {
    let o = math::vec3_sub(origin, center);
    let a = math::vec3_dot(dir, dir);
    if a <= 0.0 {
        return None;
    }
    let b = math::vec3_dot(o, dir);
    let c = math::vec3_dot(o, o) - radius * radius;
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let s = disc.sqrt();
    Some([(-b - s) / a, (-b + s) / a])
}

fn ray_sphere(origin: [f32; 3], dir: [f32; 3], center: [f32; 3], radius: f32) -> Option<f32> {
    first_non_negative(sphere_roots(origin, dir, center, radius)?)
}

fn ray_capsule_y(origin: [f32; 3], dir: [f32; 3], radius: f32, half: f32) -> Option<f32> {
    let mut roots = Vec::with_capacity(6);
    // Side: the infinite cylinder x² + z² = r², kept where |y| <= half.
    let a = dir[0] * dir[0] + dir[2] * dir[2];
    if a > 1.0e-12 {
        let b = origin[0] * dir[0] + origin[2] * dir[2];
        let c = origin[0] * origin[0] + origin[2] * origin[2] - radius * radius;
        let disc = b * b - a * c;
        if disc >= 0.0 {
            let s = disc.sqrt();
            for t in [(-b - s) / a, (-b + s) / a] {
                if (origin[1] + t * dir[1]).abs() <= half {
                    roots.push(t);
                }
            }
        }
    }
    // Caps: each hemisphere keeps the roots on its own side of the segment end.
    for end in [half, -half] {
        if let Some(cap) = sphere_roots(origin, dir, [0.0, end, 0.0], radius) {
            for t in cap {
                let y = origin[1] + t * dir[1];
                if (end >= 0.0 && y >= end) || (end < 0.0 && y <= end) {
                    roots.push(t);
                }
            }
        }
    }
    first_non_negative(roots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{RenderableComponent, TransformComponent};

    fn close(a: f32, b: f32) {
        assert!((a - b).abs() < 1.0e-4, "{a} != {b}");
    }

    #[test]
    fn analytic_shapes_report_entry_from_outside_and_exit_from_inside() {
        let down = [0.0, 0.0, -1.0];
        close(ray_box([0.0, 0.0, 5.0], down, [0.5; 3]).unwrap(), 4.5);
        close(ray_box([0.0, 0.0, 0.0], down, [0.5; 3]).unwrap(), 0.5);
        assert!(ray_box([2.0, 0.0, 5.0], down, [0.5; 3]).is_none());
        close(ray_sphere([0.0, 0.0, 5.0], down, [0.0; 3], 1.0).unwrap(), 4.0);
        close(ray_sphere([0.0; 3], down, [0.0; 3], 1.0).unwrap(), 1.0);
        // Capsule: side from the front, cap from above, miss beside it.
        close(ray_capsule_y([0.0, 0.0, 5.0], down, 0.5, 1.0).unwrap(), 4.5);
        close(ray_capsule_y([0.0, 5.0, 0.0], [0.0, -1.0, 0.0], 0.5, 1.0).unwrap(), 3.5);
        assert!(ray_capsule_y([2.0, 0.0, 5.0], down, 0.5, 1.0).is_none());
        // Behind the ray: no hit.
        assert!(ray_box([0.0, 0.0, -5.0], down, [0.5; 3]).is_none());
    }

    #[test]
    fn a_zone_with_a_raycastable_child_is_hit_in_its_scaled_frame_without_a_renderable() {
        let mut world = World::default();
        let frame = world.add_component(
            TransformComponent::new()
                .with_position(0.0, 0.0, -3.0)
                .with_scale(2.0, 2.0, 2.0),
        );
        let transform = world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap();
        transform.transform.set_matrix_world(transform.transform.model);
        let zone = world.add_component(ZoneComponent::cube([0.5, 0.5, 0.5]));
        world.add_child(frame, zone).unwrap();
        let mut raycasts = RayCastSystem::default();
        // Without a Raycastable child the zone is not a target.
        raycasts.notify_zone_raycastable(&world, zone);
        let mut hits = Vec::new();
        raycasts.cast_against_zones(&world, [0.0; 3], [0.0, 0.0, -1.0], 0.0, 10.0, &mut hits);
        assert!(hits.is_empty());

        let marker = world.add_component(RaycastableComponent::enabled());
        world.add_child(zone, marker).unwrap();
        raycasts.notify_zone_raycastable(&world, zone);
        raycasts.cast_against_zones(&world, [0.0; 3], [0.0, 0.0, -1.0], 0.0, 10.0, &mut hits);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, zone);
        // Scaled by 2: the near face is at z = -2.
        close(hits[0].1, 2.0);
        assert!(
            world
                .children_of(zone)
                .iter()
                .all(|&c| world.get_component_by_id_as::<RenderableComponent>(c).is_none())
        );

        // Out of range and disabled zones are skipped.
        hits.clear();
        raycasts.cast_against_zones(&world, [0.0; 3], [0.0, 0.0, -1.0], 0.0, 1.5, &mut hits);
        assert!(hits.is_empty());
        world.get_component_by_id_as_mut::<ZoneComponent>(zone).unwrap().enabled = false;
        raycasts.cast_against_zones(&world, [0.0; 3], [0.0, 0.0, -1.0], 0.0, 10.0, &mut hits);
        assert!(hits.is_empty());
    }
}
