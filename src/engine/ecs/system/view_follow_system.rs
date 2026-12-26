//! Places each ViewFollow's transform at its source as seen from your eyes:
//! the source's world pose carried by the view offset (the XR third-person
//! view's frame relative to the tracked first-person frame, from the last
//! rendered frame), or on the source without one.
use super::TransformSystem;
use crate::engine::ecs::component::{
    ComponentRef, QueryRootMode, ViewFollowComponent, parse_scoped_query, resolve_component_ref,
};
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
    let previous = follow.resolved.and_then(|(_, resolved)| resolved);
    // Something in the world was added or removed. A source that is still
    // there and still answers to the reference stays: looking it up again
    // searches the whole world, and in a fight that's every frame.
    let resolved = previous
        .filter(|&source| still_named(world, &reference, source))
        .or_else(|| resolve_component_ref(world, &reference, Some(id), QueryRootMode::WorldRoot));
    if let Some(follow) = world.get_component_by_id_as_mut::<ViewFollowComponent>(id) {
        follow.resolved = Some((revision, resolved));
    }
    resolved
}

/// Whether `source` is alive and is itself what `reference` names. False for
/// a selector that depends on ancestors, which is then resolved afresh.
fn still_named(world: &World, reference: &ComponentRef, source: ComponentId) -> bool {
    let Some(node) = world.get_component_record(source) else {
        return false;
    };
    match reference {
        ComponentRef::Guid(guid) => node.guid == *guid,
        ComponentRef::Query(query) => {
            world.component_matches_selector(source, parse_scoped_query(query).selector.trim())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::TransformComponent;

    #[test]
    fn a_source_is_kept_through_unrelated_changes_and_found_again_once_removed() {
        let mut world = World::default();
        let hand = |world: &mut World| {
            world.add_component_boxed_named("hand", Box::new(TransformComponent::new()))
        };
        let first = hand(&mut world);
        let follow = world.add_component(ViewFollowComponent::new(ComponentRef::Query(
            "[name='hand']".into(),
        )));
        let resolved = |world: &mut World| {
            let revision = world.query_revision();
            resolve(world, follow, revision)
        };
        assert_eq!(resolved(&mut world), Some(first));
        let second = hand(&mut world);
        assert_eq!(resolved(&mut world), Some(first));
        world.remove_component_leaf(first).unwrap();
        assert_eq!(resolved(&mut world), Some(second));
        world.remove_component_leaf(second).unwrap();
        assert_eq!(resolved(&mut world), None);
    }
}
