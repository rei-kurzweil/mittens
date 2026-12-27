//! Floor-sized destruction owners pass their settings on to their pieces.
use std::collections::HashMap;

use super::destroyable_system::attach;
use crate::engine::ecs::component::*;
use crate::engine::ecs::{ComponentId, World};
use crate::engine::graphics::primitives::CpuMeshHandle;

#[derive(Debug)]
struct Group {
    pieces: Vec<ComponentId>,
    members: Vec<ComponentId>,
}

#[derive(Debug, Default)]
pub(super) struct DestroyableGroups {
    groups: HashMap<ComponentId, Group>,
    owners: HashMap<ComponentId, ComponentId>,
}

impl DestroyableGroups {
    /// Expand only new aggregate owners. Piece markers are derived, never saved.
    /// A piece-local Destroyable overrides the inherited floor settings.
    pub fn reconcile(&mut self, world: &mut World) {
        let removed: Vec<_> = self
            .groups
            .keys()
            .copied()
            .filter(|&id| {
                world
                    .get_component_by_id_as::<DestroyableComponent>(id)
                    .is_none()
            })
            .collect();
        for id in removed {
            if let Some(group) = self.groups.remove(&id) {
                for member in group.members {
                    self.owners.remove(&member);
                }
                for piece in group.pieces {
                    let _ = world.remove_component_subtree(piece);
                }
            }
        }
        let ids: Vec<_> = world.destroyable_ids().collect();
        for id in ids {
            if self.owners.contains_key(&id) {
                continue;
            }
            let config = *world
                .get_component_by_id_as::<DestroyableComponent>(id)
                .unwrap();
            if config.breakaway {
                continue;
            }
            if let Some(group) = self.groups.get(&id) {
                for &piece in &group.pieces {
                    if let Some(value) =
                        world.get_component_by_id_as_mut::<DestroyableComponent>(piece)
                    {
                        let exhausted = value.exhausted;
                        *value = config;
                        value.exhausted = exhausted;
                    }
                }
                continue;
            }
            let Some(frame) = world.parent_of(id) else {
                continue;
            };
            if piece_source(world, frame).is_some() {
                continue;
            }
            let mut pieces = Vec::new();
            let mut members = Vec::new();
            let mut stack = world.children_of(frame).to_vec();
            while let Some(node) = stack.pop() {
                if world.children_of(node).iter().any(|&child| {
                    world.get_component_by_id_as::<crate::engine::ecs::component::destroyable::DestructionCellComponent>(child).is_some()
                }) { continue; }
                let explicit = world.children_of(node).iter().copied().find(|&child| {
                    world
                        .get_component_by_id_as::<DestroyableComponent>(child)
                        .is_some()
                });
                if explicit.is_some_and(|marker| {
                    world
                        .get_component_by_id_as::<DestroyableComponent>(marker)
                        .is_some_and(|c| c.breakaway)
                }) {
                    continue;
                }
                if piece_source(world, node).is_some() {
                    let piece = explicit.unwrap_or_else(|| {
                        let piece = attach(world, node, config);
                        attach(world, piece, SerializeComponent::off());
                        pieces.push(piece);
                        piece
                    });
                    members.push(piece);
                    self.owners.insert(piece, id);
                } else if explicit.is_none() {
                    // A nested aggregate is governed by its own marker.
                    stack.extend_from_slice(world.children_of(node));
                }
            }
            self.groups.insert(
                id,
                Group { pieces, members },
            );
        }
    }
}

fn piece_source(world: &World, frame: ComponentId) -> Option<(ComponentId, ComponentId)> {
    world.get_component_by_id_as::<TransformComponent>(frame)?;
    let source = world.children_of(frame).iter().copied().find(|&id| {
        world
            .get_component_by_id_as::<RenderableComponent>(id)
            .is_some_and(|r| r.renderable.base_mesh == CpuMeshHandle::CUBE)
    })?;
    let zone = world.children_of(frame).iter().copied().find(|&id| {
        world
            .get_component_by_id_as::<ZoneComponent>(id)
            .is_some_and(|z| {
                z.shape
                    == crate::engine::ecs::system::model::collision_types::CollisionShape::CUBE()
            })
    })?;
    Some((source, zone))
}
