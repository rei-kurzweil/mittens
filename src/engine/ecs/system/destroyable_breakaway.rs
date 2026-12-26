//! Damage to fixtures whose geometry and collision must retire together.
use super::{SystemWorld, collision_geometry, zone_query};
use crate::engine::ecs::component::{
    CollisionShape, DamageComponent, DestroyableComponent, ZoneComponent,
};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::VisualWorld;
use crate::utils::math::mat4_identity;

const BOUNDS_ROLE: &str = "breakaway_bounds";

fn is_bounds(world: &World, id: ComponentId) -> bool {
    world
        .get_component_by_id_as::<ZoneComponent>(id)
        .is_some_and(|zone| zone.enabled && zone_query::zone_has_role(zone, BOUNDS_ROLE))
}

fn hit(world: &World, zone: ComponentId, damage: DamageComponent) -> bool {
    let Ok((shape, frame)) = zone_query::zone_shape_frame(world, zone) else {
        return false;
    };
    let (min, max) = collision_geometry::transformed_aabb(shape, frame);
    let distance_squared = (0..3)
        .map(|i| (damage.position[i] - damage.position[i].clamp(min[i], max[i])).powi(2))
        .sum::<f32>();
    if distance_squared > damage.radius * damage.radius {
        return false;
    }
    let mut impact_frame = mat4_identity();
    impact_frame[3][..3].copy_from_slice(&damage.position);
    collision_geometry::intersects_transformed(
        CollisionShape::sphere_radius(damage.radius),
        impact_frame,
        shape,
        frame,
    ) == Some(true)
}

pub(super) fn apply(
    systems: &mut SystemWorld,
    world: &mut World,
    visuals: &mut VisualWorld,
    owner: ComponentId,
    damage: DamageComponent,
) {
    let Some(fixture) = world.parent_of(owner) else {
        return;
    };
    if let Some(bounds) = world
        .children_of(fixture)
        .iter()
        .copied()
        .find(|&id| is_bounds(world, id))
        && !hit(world, bounds, damage)
    {
        return;
    }
    if !zone_query::zones_in_subtree(world, fixture, None)
        .into_iter()
        .any(|id| !is_bounds(world, id) && hit(world, id, damage))
    {
        return;
    }
    let marker = world
        .get_component_by_id_as_mut::<DestroyableComponent>(owner)
        .unwrap();
    marker.breakaway_damage += damage.carving();
    if marker.breakaway_damage >= marker.threshold {
        systems.remove_subtree_immediate(world, visuals, fixture);
    }
}
