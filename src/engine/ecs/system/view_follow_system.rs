//! Places each ViewFollow's transform at its source as seen from your eyes:
//! the source's world pose carried by the view offset (the XR third-person
//! view's frame relative to the tracked first-person frame, from the last
//! rendered frame), or on the source without one.
use super::TransformSystem;
use crate::engine::ecs::component::{QueryRootMode, ViewFollowComponent, resolve_component_ref};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformTrs;
use crate::utils::math::{mat4_inverse, mat4_mul};

#[derive(Debug, Default)]
pub struct ViewFollowSystem;

impl ViewFollowSystem {
    /// `offset`: world (third-person view) from world (first-person), or None.
    pub fn tick(&mut self, world: &mut World, emit: &mut dyn SignalEmitter, offset: Option<[[f32; 4]; 4]>) {
        let ids: Vec<ComponentId> = world.view_follow_ids().collect();
        if ids.is_empty() {
            return;
        }
        let revision = world.query_revision();
        for id in ids {
            let Some(owner) = world.parent_of(id) else {
                continue;
            };
            let Some(source) = resolve(world, id, revision) else {
                continue;
            };
            let Some(source_world) = TransformSystem::world_model(world, source) else {
                continue;
            };
            let desired = offset.map_or(source_world, |m| mat4_mul(m, source_world));
            let parent_world = world
                .parent_of(owner)
                .and_then(|parent| TransformSystem::world_model(world, parent));
            let local = match parent_world {
                Some(parent) => match mat4_inverse(parent) {
                    Some(inverse) => mat4_mul(inverse, desired),
                    None => continue,
                },
                None => desired,
            };
            let Ok(trs) = TransformTrs::from_matrix(local) else {
                continue;
            };
            emit.push_intent_now(
                owner,
                IntentValue::UpdateTransform {
                    component_id: owner,
                    translation: trs.translation,
                    rotation_quat_xyzw: trs.rotation_quat_xyzw,
                    scale: trs.scale,
                },
            );
        }
    }
}

fn resolve(world: &mut World, id: ComponentId, revision: u64) -> Option<ComponentId> {
    let follow = world.get_component_by_id_as::<ViewFollowComponent>(id)?;
    if let Some((at, resolved)) = follow.resolved {
        if at == revision {
            return resolved;
        }
    }
    let reference = follow.source.clone();
    let resolved = resolve_component_ref(world, &reference, Some(id), QueryRootMode::WorldRoot);
    if let Some(follow) = world.get_component_by_id_as_mut::<ViewFollowComponent>(id) {
        follow.resolved = Some((revision, resolved));
    }
    resolved
}
