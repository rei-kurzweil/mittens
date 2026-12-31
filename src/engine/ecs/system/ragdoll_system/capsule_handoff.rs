use super::{Carrier, is_descendant};
use crate::engine::ecs::{
    ComponentId, World,
    component::{
        AvatarControlComponent, CollisionResponse, CollisionShape, TransformComponent,
        ZoneComponent,
    },
    system::{TransformSystem, avatar_control_system::capsule::posture_collider_height},
};
use crate::utils::math::{mat4_inverse, mat4_mul};

#[derive(Debug)]
pub(super) struct SavedHeight {
    avatar: ComponentId,
    capsule: ComponentId,
    local_y: f32,
}

impl SavedHeight {
    /// The fallen body counts as crawling, so the height saved at the handoff
    /// is usually the crawling sphere's, and the avatar may have stood up
    /// since. The standing capsule at that height reaches under the floor,
    /// and contact lifts the whole avatar into the air: use the height of the
    /// collider it has now.
    pub(super) fn restore(self, world: &mut World) -> Option<ComponentId> {
        let y = world
            .get_component_by_id_as::<AvatarControlComponent>(self.avatar)
            .and_then(posture_collider_height)
            .unwrap_or(self.local_y);
        set_height(world, self.avatar, self.capsule, y)?;
        Some(self.capsule)
    }
}

/// The desktop slide capsule forks the model frame, whose origin drops with
/// the head. When that capsule takes over, place its bottom at the rebased
/// root so it can support the fallen body without lifting its pose.
pub(super) fn align_bottom(
    world: &mut World,
    ragdoll: ComponentId,
    carrier: &Carrier,
    bottom: f32,
) -> Option<SavedHeight> {
    let avatar = world.parent_of(ragdoll)?;
    let control = world.get_component_by_id_as::<AvatarControlComponent>(avatar)?;
    if control.collision_response != CollisionResponse::Slide || control.capsule_sample_id.is_some()
    {
        return None;
    }
    let capsule = control.capsule_transform_id?;
    let model = control.model_root_id?;
    if !is_descendant(world, model, carrier.id) {
        return None;
    }
    let zone = world.parent_of(control.capsule_collidable_id?)?;
    let half_height = match world.get_component_by_id_as::<ZoneComponent>(zone)?.shape {
        CollisionShape::CapsuleY {
            radius,
            half_segment,
        } => radius + half_segment,
        CollisionShape::Sphere { radius } => radius,
        CollisionShape::Cube { .. } => return None,
    };

    // Pose writes have happened, but the cached world matrices still contain
    // the previous carrier pose until the post-pose propagation.
    let previous_carrier = TransformSystem::transform_world(world, carrier.id)?;
    let displacement = mat4_mul(carrier.world?, mat4_inverse(previous_carrier)?);
    let model_world = mat4_mul(
        displacement,
        TransformSystem::transform_world(world, model)?,
    );
    let local_y = world
        .get_component_by_id_as::<TransformComponent>(capsule)?
        .transform
        .translation[1];
    set_height(
        world,
        avatar,
        capsule,
        bottom + half_height - model_world[3][1],
    )?;
    Some(SavedHeight {
        avatar,
        capsule,
        local_y,
    })
}

fn set_height(world: &mut World, avatar: ComponentId, capsule: ComponentId, y: f32) -> Option<()> {
    let transform = world.get_component_by_id_as_mut::<TransformComponent>(capsule)?;
    transform.transform.translation[1] = y;
    transform.transform.recompute_model();
    if let Some(control) = world.get_component_by_id_as_mut::<AvatarControlComponent>(avatar) {
        control.capsule_reset_contact_history = true;
    }
    Some(())
}
