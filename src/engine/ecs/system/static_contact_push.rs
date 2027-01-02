//! `Pushable` bodies: whatever their static zones hold back pushes them.
//! Contact passes only add up how far each body pushed others out; once a
//! frame that becomes speed.
use super::{StaticContactSystem, is_body_part};
use crate::engine::ecs::component::{PushableComponent, VelocityComponent};
use crate::engine::ecs::system::VelocitySystem;
use crate::engine::ecs::{ComponentId, World};
use crate::utils::math::{quat_conjugate, quat_rotate_vec3, vec3_add, vec3_scale};

/// The fastest (m/s) pushing gets a body.
const MAX_PUSH_SPEED: f32 = 4.0;

/// A pushable body, and how far (m) it has held others back this frame.
#[derive(Debug)]
pub(super) struct Push {
    pushable: ComponentId,
    velocity: ComponentId,
    target: ComponentId,
    held_back: [f32; 3],
}

impl StaticContactSystem {
    /// List the pushable bodies, usually none, keeping what they have so far.
    pub(super) fn find_pushables(&mut self, world: &World) {
        let earlier = std::mem::take(&mut self.pushes);
        self.pushes
            .extend(world.ids_of::<PushableComponent>().filter_map(|pushable| {
                let velocity = world.parent_of(pushable)?;
                world.get_component_by_id_as::<VelocityComponent>(velocity)?;
                let target = VelocitySystem::driven_transform(world, velocity).ok()?;
                let held_back = earlier
                    .iter()
                    .find(|push| push.pushable == pushable)
                    .map_or([0.0; 3], |push| push.held_back);
                Some(Push {
                    pushable,
                    velocity,
                    target,
                    held_back,
                })
            }));
    }

    /// `zone` pushed a mover out by `displacement` (world).
    pub(super) fn note_push(
        &mut self,
        world: &World,
        zone: ComponentId,
        displacement: [f32; 3],
    ) {
        // Standing on it isn't pushing it.
        if self.pushes.is_empty()
            || displacement[0].hypot(displacement[2]) <= displacement[1].abs()
        {
            return;
        }
        if let Some(push) = self
            .pushes
            .iter_mut()
            .find(|push| is_body_part(world, zone, push.target))
        {
            push.held_back[0] += displacement[0];
            push.held_back[2] += displacement[2];
        }
    }

    /// Once a frame, after its last contact pass: a body takes on part of the
    /// speed of what it held back, so it soon goes as fast as what pushes it.
    pub(crate) fn apply_pushes(&mut self, world: &mut World, dt: f32) {
        for index in 0..self.pushes.len() {
            let held_back = std::mem::take(&mut self.pushes[index].held_back);
            let (pushable, velocity) = (self.pushes[index].pushable, self.pushes[index].velocity);
            let length = held_back[0].hypot(held_back[2]);
            let pushed = length > 1.0e-5;
            let Some(component) = world.get_component_by_id_as_mut::<PushableComponent>(pushable)
            else {
                continue;
            };
            component.pushed = pushed;
            let mass = component.mass.max(1.0);
            if !pushed || !(dt > 0.0) {
                continue;
            }
            let Ok(rotation) = VelocitySystem::parent_rotation(world, velocity) else {
                continue;
            };
            let Some(state) = world
                .get_component_by_id_as_mut::<VelocityComponent>(velocity)
                .filter(|state| state.enabled)
            else {
                continue;
            };
            let direction = vec3_scale(held_back, -1.0 / length);
            let current = quat_rotate_vec3(rotation, state.linear_local_mps);
            let along = current[0] * direction[0] + current[2] * direction[2];
            let gain = (length / dt / mass).min(MAX_PUSH_SPEED - along);
            if gain > 0.0 {
                let next = vec3_add(current, vec3_scale(direction, gain));
                let _ = state.set_linear_local(quat_rotate_vec3(quat_conjugate(rotation), next));
            }
        }
    }
}
