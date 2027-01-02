//! What a shared object is attached to, in names that mean the same on every
//! machine (docs/task/replicated-transforms.md): the shared vehicle above it
//! (`Mountable.shared`) or object (`Replicated`, a cart) and the component
//! inside that.
use super::attachment_system::shared_carrier_named;
use super::multiplayer_blending_system::{RigidFrame, from_frame, into_frame, rigid_frame};
use super::pointer_system::nearest_ancestor_transform;
use crate::engine::ecs::component::{MountableComponent, ReplicatedComponent, TransformComponent};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::replication::{MAX_ID_BYTES, Place};

/// A place, and the component that is it here.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Anchor {
    pub place: Place,
    pub part: ComponentId,
}

/// Where a child of `parent` is attached; `None` in the open.
pub(super) fn anchor_of(world: &World, parent: Option<ComponentId>) -> Option<Anchor> {
    let (vehicle, on) = shared_vehicle_over(world, parent)?;
    let on = on.to_string();
    let mut part = parent?;
    while part != vehicle {
        // The nearest name others can find: one that stands there once.
        if let Some(name) = world
            .component_label(part)
            .filter(|name| !name.is_empty() && name.len() <= MAX_ID_BYTES)
            && part_named(world, vehicle, name) == Some(part)
        {
            return Some(Anchor {
                place: Place {
                    on,
                    part: name.to_string(),
                },
                part,
            });
        }
        part = world.parent_of(part)?;
    }
    Some(Anchor {
        place: Place {
            on,
            part: String::new(),
        },
        part: vehicle,
    })
}

pub(super) fn is_attached(world: &World, parent: Option<ComponentId>) -> bool {
    shared_vehicle_over(world, parent).is_some()
}

/// The component a place names here, once it's in the scene.
pub(super) fn find_place(world: &World, place: &Place) -> Option<ComponentId> {
    let vehicle = shared_carrier_named(world, &place.on).or_else(|| {
        let object = world.ids_of::<ReplicatedComponent>().find(|&id| {
            world
                .get_component_by_id_as::<ReplicatedComponent>(id)
                .is_some_and(|replicated| replicated.id == place.on)
        })?;
        world.parent_of(object)
    })?;
    if place.part.is_empty() {
        Some(vehicle)
    } else {
        part_named(world, vehicle, &place.part)
    }
}

/// `target`'s position and rotation as seen from `part`, in metres.
pub(super) fn pose_on(
    world: &World,
    part: ComponentId,
    target: ComponentId,
) -> Option<RigidFrame> {
    let frame = rigid_frame(world, nearest_ancestor_transform(world, part)?)?;
    let (translation, rotation) = rigid_frame(world, target)?;
    Some(into_frame(frame, translation, rotation))
}

/// The opposite of `pose_on`: a pose on `part`, in the world.
pub(super) fn pose_from(
    world: &World,
    part: ComponentId,
    translation: [f32; 3],
    rotation: [f32; 4],
) -> Option<RigidFrame> {
    let frame = rigid_frame(world, nearest_ancestor_transform(world, part)?)?;
    Some(from_frame(frame, translation, rotation))
}

/// Only what's above it in the tree counts, unlike `shared_carrier_of`:
/// something in a seated rider's hand is the hand's, not the vehicle's.
fn shared_vehicle_over(
    world: &World,
    parent: Option<ComponentId>,
) -> Option<(ComponentId, &str)> {
    let mut current = parent;
    while let Some(id) = current {
        if world
            .get_component_by_id_as::<TransformComponent>(id)
            .is_some()
        {
            let shared_id = world.children_of(id).iter().find_map(|&child| {
                world
                    .get_component_by_id_as::<MountableComponent>(child)
                    .and_then(|mountable| mountable.shared_id.as_deref())
                    .or_else(|| {
                        world
                            .get_component_by_id_as::<ReplicatedComponent>(child)
                            .map(|replicated| replicated.id.as_str())
                    })
            });
            if let Some(shared_id) = shared_id.filter(|id| id.len() <= MAX_ID_BYTES) {
                return Some((id, shared_id));
            }
        }
        current = world.parent_of(id);
    }
    None
}

/// The one component called `name` under `vehicle`; `None` if there are more.
fn part_named(world: &World, vehicle: ComponentId, name: &str) -> Option<ComponentId> {
    let mut found = None;
    let mut pending = world.children_of(vehicle).to_vec();
    while let Some(id) = pending.pop() {
        if world.component_label(id) == Some(name) && found.replace(id).is_some() {
            return None;
        }
        pending.extend_from_slice(world.children_of(id));
    }
    found
}
