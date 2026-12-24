//! The rail step (docs/task/path-and-path-constraint.md): each fixed physics
//! step, before the carry, every enabled PathConstraint moves along its Path
//! by its command (leads first, then followers at their offsets) and poses
//! its nearest transform there, so riders aboard are carried by the motion
//! of the same step. Returns the transforms it moved, for the step's
//! transform batch.
use crate::engine::ecs::component::{
    PathComponent, PathConstraintComponent, QueryRootMode, TransformComponent, resolve_component_ref,
};
use crate::engine::ecs::system::path_samples::{PathSamples, frame_rotation};
use crate::engine::ecs::system::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::{ComponentId, World};
use crate::engine::transform::TransformTrs;
use crate::utils::math::{mat_to_quat, mat4_inverse, mat4_mul, quat_normalize, vec3_sub};
use std::sync::Arc;

pub(crate) fn step(world: &mut World, dt: f32) -> Vec<ComponentId> {
    let constraints: Vec<ComponentId> = world.ids_of::<PathConstraintComponent>().collect();
    if constraints.is_empty() {
        return Vec::new();
    }
    let mut moved = Vec::new();
    // Leads, then followers (which read their lead's new s).
    for pass in [false, true] {
        for &id in &constraints {
            let Some(constraint) = world
                .get_component_by_id_as::<PathConstraintComponent>(id)
                .filter(|c| c.enabled && c.follow.is_some() == pass)
                .cloned()
            else {
                continue;
            };
            let Some(path) = constraint
                .path
                .as_ref()
                .and_then(|source| resolve(world, id, source))
            else {
                continue;
            };
            let Some(samples) = world
                .get_component_by_id_as_mut::<PathComponent>(path)
                .map(|component| component.samples())
            else {
                continue;
            };
            let mut next = constraint.clone();
            if let Some((lead_source, offset)) = &constraint.follow {
                let Some(lead) = resolve(world, id, lead_source)
                    .and_then(|lead| world.get_component_by_id_as::<PathConstraintComponent>(lead))
                else {
                    continue;
                };
                next.s = (lead.s + offset).clamp(0.0, samples.length as f64);
                next.speed = lead.speed;
                next.direction = lead.direction;
            } else {
                next.advance(dt, samples.length as f64);
            }
            let s = next.s;
            let contacts = next.contacts.clone();
            if let Some(stored) = world.get_component_by_id_as_mut::<PathConstraintComponent>(id) {
                stored.s = next.s;
                stored.speed = next.speed;
                stored.direction = next.direction;
                stored.command = next.command;
                stored.arrived = next.arrived;
            }
            if let Some(transform) = pose(world, id, path, &samples, s, &contacts) {
                moved.push(transform);
            }
        }
    }
    moved
}

fn resolve(world: &World, owner: ComponentId, source: &crate::engine::ecs::component::ComponentRef) -> Option<ComponentId> {
    resolve_component_ref(world, source, Some(owner), QueryRootMode::ParentScope { levels_up: 1 })
}

/// Place the constraint's nearest transform (its origin `s` along the path)
/// so its contacts lie on the path: none, the path's frame at `s`; one, that
/// point on the path, facing along it; more, the first and last on the path,
/// facing from one to the other, the origin back along that line from their
/// middle by the middle's offset.
fn pose(
    world: &mut World,
    constraint: ComponentId,
    path: ComponentId,
    samples: &Arc<PathSamples>,
    s: f64,
    contacts: &[f32],
) -> Option<ComponentId> {
    let driven = nearest_ancestor_transform(world, world.parent_of(constraint)?)?;
    let s = s as f32;
    let back = |point: [f32; 3], rotation: [f32; 4], offset: f32| -> [f32; 3] {
        let forward = crate::utils::math::quat_rotate_vec3(rotation, [0.0, 0.0, 1.0]);
        std::array::from_fn(|k| point[k] - forward[k] * offset)
    };
    let (position, rotation) = match contacts {
        [] => samples.frame(s),
        [only] => {
            let (point, rotation) = samples.frame(s + only);
            (back(point, rotation, *only), rotation)
        }
        [first, .., last] => {
            let (rear, rear_rotation) = samples.frame(s + first);
            let (front, _) = samples.frame(s + last);
            let up = crate::utils::math::quat_rotate_vec3(rear_rotation, [0.0, 1.0, 0.0]);
            let rotation = frame_rotation(vec3_sub(front, rear), up, 0.0);
            let middle = std::array::from_fn(|k| (rear[k] + front[k]) * 0.5);
            (back(middle, rotation, (first + last) * 0.5), rotation)
        }
    };
    // From the path's frame to the driven transform's parent's.
    let path_world = nearest_ancestor_transform(world, path)
        .and_then(|frame| TransformSystem::world_model(world, frame))?;
    let parent_world = world
        .parent_of(driven)
        .and_then(|parent| nearest_ancestor_transform(world, parent))
        .and_then(|parent| TransformSystem::world_model(world, parent));
    let on_path = TransformTrs::new(position, rotation, [1.0; 3]).to_matrix().ok()?;
    let mut local = mat4_mul(path_world, on_path);
    if let Some(parent_world) = parent_world {
        local = mat4_mul(mat4_inverse(parent_world)?, local);
    }
    let translation = [local[3][0], local[3][1], local[3][2]];
    let rotation = quat_normalize(mat_to_quat(local));
    let transform = world.get_component_by_id_as_mut::<TransformComponent>(driven)?;
    if transform.transform.translation == translation && transform.transform.rotation == rotation {
        return None;
    }
    transform.transform.translation = translation;
    transform.transform.rotation = rotation;
    transform.transform.recompute_model();
    Some(driven)
}
