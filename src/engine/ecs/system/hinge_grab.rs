use crate::engine::ecs::component::{TransformComponent, TransformOperatorComponent};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::utils::math::{
    mat4_inverse, mat4_mul_vec4, quat_from_axis_angle, quat_rotate_vec3, vec3_cross, vec3_dot,
    vec3_len, vec3_normalize, vec3_sub,
};

use super::super::TransformSystem;
use super::super::raycast_system::PointerRaySnapshot;

/// The first operator before the next ancestor transform owns this grab mode.
pub(super) fn hinge_for_target(world: &World, target: ComponentId) -> Option<ComponentId> {
    let mut current = target;
    while let Some(parent) = world.parent_of(current) {
        if world
            .get_component_by_id_as::<TransformComponent>(parent)
            .is_some()
        {
            return None;
        }
        if let Some(operator) = world.get_component_by_id_as::<TransformOperatorComponent>(parent) {
            return operator.hinge_settings().map(|_| parent);
        }
        current = parent;
    }
    None
}

/// The steered hinge a grab on `hinge` also turns: the next operator above it
/// (past ordinary transforms), when that is a `steered()` hinge sitting
/// directly under a transform, whose frame is then its unrotated frame.
fn steered_above(world: &World, hinge: ComponentId) -> Option<ComponentId> {
    let mut current = hinge;
    while let Some(parent) = world.parent_of(current) {
        if let Some(operator) = world.get_component_by_id_as::<TransformOperatorComponent>(parent) {
            let steered = operator.hinge_settings().is_some_and(|settings| settings.steered());
            let framed = world
                .parent_of(parent)
                .is_some_and(|frame| TransformSystem::transform_world(world, frame).is_some());
            return (steered && framed).then_some(parent);
        }
        current = parent;
    }
    None
}

/// A steered hinge turned along with the grabbed one.
#[derive(Debug)]
struct SteeredHinge {
    hinge: ComponentId,
    previous_radius: Option<[f32; 3]>,
}

#[derive(Debug)]
pub(super) struct HingeGrab {
    pub target: ComponentId,
    pub hinge: ComponentId,
    pub raycaster: ComponentId,
    distance: f32,
    previous_radius: Option<[f32; 3]>,
    steered: Option<SteeredHinge>,
}

impl HingeGrab {
    pub fn start(
        world: &World,
        target: ComponentId,
        hinge: ComponentId,
        raycaster: ComponentId,
        ray: PointerRaySnapshot,
    ) -> Option<Self> {
        let origin = TransformSystem::world_position(world, target)?;
        let distance = vec3_dot(vec3_sub(origin, ray.origin_world), ray.direction_world).max(0.0);
        let mut grab = Self {
            target,
            hinge,
            raycaster,
            distance,
            previous_radius: None,
            steered: steered_above(world, hinge)
                .map(|hinge| SteeredHinge { hinge, previous_radius: None }),
        };
        grab.previous_radius = grab.radius(world, ray);
        let steered_radius = grab
            .steered
            .as_ref()
            .and_then(|steered| grab.steered_radius(world, steered.hinge, ray));
        if let Some(steered) = &mut grab.steered {
            steered.previous_radius = steered_radius;
        }
        Some(grab)
    }

    /// Whether this grab turns `hinge`, directly or as the steered one.
    pub fn drives(&self, hinge: ComponentId) -> bool {
        self.hinge == hinge || self.steered.as_ref().is_some_and(|steered| steered.hinge == hinge)
    }

    fn point(&self, ray: PointerRaySnapshot) -> [f32; 3] {
        std::array::from_fn(|i| ray.origin_world[i] + self.distance * ray.direction_world[i])
    }

    /// The held point's direction from the steered hinge's axis, in its
    /// parent transform's frame (the hinge's unrotated frame).
    fn steered_radius(
        &self,
        world: &World,
        hinge: ComponentId,
        ray: PointerRaySnapshot,
    ) -> Option<[f32; 3]> {
        let axis = world
            .get_component_by_id_as::<TransformOperatorComponent>(hinge)?
            .hinge_settings()?
            .axis();
        let frame = TransformSystem::transform_world(world, world.parent_of(hinge)?)?;
        let point = self.point(ray);
        let [x, y, z, _] = mat4_mul_vec4(mat4_inverse(frame)?, [point[0], point[1], point[2], 1.0]);
        let axial = vec3_dot([x, y, z], axis);
        let radius = [x - axial * axis[0], y - axial * axis[1], z - axial * axis[2]];
        let length = vec3_len(radius);
        (length.is_finite() && length > 1e-4).then(|| vec3_normalize(radius))
    }

    fn radius(&self, world: &World, ray: PointerRaySnapshot) -> Option<[f32; 3]> {
        let hinge = world
            .get_component_by_id_as::<TransformOperatorComponent>(self.hinge)?
            .hinge_settings()?;
        let target = &world
            .get_component_by_id_as::<TransformComponent>(self.target)?
            .transform;
        let point = self.point(ray);
        let [x, y, z, w] = mat4_mul_vec4(
            mat4_inverse(TransformSystem::transform_world(world, self.target)?)?,
            [point[0], point[1], point[2], 1.0],
        );
        // Recover the unrotated hinge frame from the current driven transform.
        let local = TransformSystem::effective_local_model(world, self.target, target.model);
        let [x, y, z, _] = mat4_mul_vec4(local, [x, y, z, w]);
        let axis = hinge.axis();
        let point = quat_rotate_vec3(quat_from_axis_angle(axis, hinge.angle()), [x, y, z]);
        let axial = vec3_dot(point, axis);
        let radius = std::array::from_fn(|i| point[i] - axial * axis[i]);
        let length = vec3_len(radius);
        (length.is_finite() && length > 1e-4).then(|| vec3_normalize(radius))
    }

    /// Both radii are measured before either hinge turns (world matrices
    /// update after this tick), so a steered turn reaches the grabbed
    /// hinge's frame next frame and the pair converges on the hand.
    pub fn update(
        &mut self,
        world: &mut World,
        ray: Option<PointerRaySnapshot>,
        emit: &mut dyn SignalEmitter,
    ) -> bool {
        let steered_current = match (&self.steered, ray) {
            (Some(steered), Some(ray)) => self.steered_radius(world, steered.hinge, ray),
            _ => None,
        };
        let mut changed = false;
        if let Some(steered) = &mut self.steered {
            changed |= turn(world, steered.hinge, &mut steered.previous_radius, steered_current, emit);
        }
        let current = ray.and_then(|ray| self.radius(world, ray));
        changed |= turn(world, self.hinge, &mut self.previous_radius, current, emit);
        changed
    }
}

/// Turns `hinge` by the angle from the previous radius to the current one
/// about its axis.
fn turn(
    world: &mut World,
    hinge_id: ComponentId,
    previous_radius: &mut Option<[f32; 3]>,
    current: Option<[f32; 3]>,
    emit: &mut dyn SignalEmitter,
) -> bool {
    let Some(current) = current else {
        *previous_radius = None;
        return false;
    };
    let Some(previous) = previous_radius.replace(current) else {
        return false;
    };
    let Some(hinge) = world
        .get_component_by_id_as_mut::<TransformOperatorComponent>(hinge_id)
        .and_then(|operator| operator.hinge_settings_mut())
    else {
        return false;
    };
    let delta = vec3_dot(hinge.axis(), vec3_cross(previous, current))
        .atan2(vec3_dot(previous, current));
    if delta.abs() < 1e-6 || !hinge.set_angle(hinge.angle() + delta).unwrap_or(false) {
        return false;
    }
    emit.push_intent_now(
        hinge_id,
        IntentValue::UpdateTransformWorld {
            component_id: hinge_id,
        },
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::PointerComponent;
    use crate::engine::ecs::system::{RayCastSystem, SystemWorld};
    use crate::engine::ecs::{CommandQueue, EventSignal, Signal};
    use crate::engine::graphics::{RenderAssets, VisualWorld};
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn grabbable_drives_hinge_without_reparenting_and_tracks_base_motion() {
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let assets = RenderAssets::new();
        let mut queue = CommandQueue::new();
        let base = world.add_component(TransformComponent::new());
        let mut hinge = TransformOperatorComponent::hinge([1.0, 0.0, 0.0]).unwrap();
        hinge
            .hinge_settings_mut()
            .unwrap()
            .set_limits(0.0, FRAC_PI_2)
            .unwrap();
        let hinge = world.add_component(hinge);
        let mut arm = TransformComponent::new();
        arm.transform.translation = [0.0, 0.0, 1.0];
        arm.transform.recompute_model();
        let arm = world.add_component(arm);
        let pointer = world.add_component(PointerComponent::new());
        world.add_child(base, hinge).unwrap();
        world.add_child(hinge, arm).unwrap();
        systems.transform_changed(&mut world, &mut visuals, base);
        systems.grabbable.install_handlers(&mut systems.rx);

        let raycaster = ComponentId::default();
        let direction_world = [1.0, 0.0, 0.0];
        systems.rx.dispatch_event_handlers(
            &mut world,
            &Signal::event(
                arm,
                EventSignal::GrabStart {
                    pointer,
                    target: arm,
                    renderable: arm,
                    raycaster,
                    ray_origin_world: [-1.0, 0.0, 1.0],
                    ray_dir_world: direction_world,
                },
            ),
        );
        systems.grabbable.tick(&mut world, &assets, &mut queue, 0.0);
        assert_eq!(world.parent_of(arm), Some(hinge));

        let base_transform = &mut world
            .get_component_by_id_as_mut::<TransformComponent>(base)
            .unwrap()
            .transform;
        base_transform.translation = [3.0, 4.0, 5.0];
        base_transform.recompute_model();
        systems.transform_changed(&mut world, &mut visuals, base);
        let mut raycasts = RayCastSystem::default();
        raycasts.set_current_ray_for_test(
            raycaster,
            PointerRaySnapshot {
                origin_world: [2.0, 4.0, 6.0],
                direction_world,
            },
        );
        assert!(
            !systems
                .grabbable
                .tick_hinge_grabs(&mut world, &raycasts, &mut queue)
        );
        raycasts.set_current_ray_for_test(
            raycaster,
            PointerRaySnapshot {
                origin_world: [2.0, 3.0, 4.0],
                direction_world,
            },
        );
        assert!(
            systems
                .grabbable
                .tick_hinge_grabs(&mut world, &raycasts, &mut queue)
        );
        systems.transform_changed(&mut world, &mut visuals, hinge);
        let [x, y, z] = TransformSystem::world_position(&world, arm).unwrap();
        assert!((x - 3.0).abs() < 1e-5 && (y - 3.0).abs() < 1e-5 && (z - 5.0).abs() < 1e-5);

        systems.rx.dispatch_event_handlers(
            &mut world,
            &Signal::event(
                arm,
                EventSignal::GrabEnd {
                    pointer,
                    target: arm,
                },
            ),
        );
        systems.grabbable.tick(&mut world, &assets, &mut queue, 0.0);
        assert_eq!(world.parent_of(arm), Some(hinge));
        assert!(
            !systems
                .grabbable
                .tick_hinge_grabs(&mut world, &raycasts, &mut queue)
        );
    }

    #[test]
    fn grab_on_pitch_also_turns_a_steered_yaw_hinge_above() {
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let assets = RenderAssets::new();
        let mut queue = CommandQueue::new();
        let base = world.add_component(TransformComponent::new());
        let mut yaw = TransformOperatorComponent::hinge([0.0, 1.0, 0.0]).unwrap();
        yaw.hinge_settings_mut().unwrap().set_steered(true);
        let yaw = world.add_component(yaw);
        let yoke = world.add_component(TransformComponent::new());
        let pitch = world.add_component(TransformOperatorComponent::hinge([1.0, 0.0, 0.0]).unwrap());
        let mut handle = TransformComponent::new();
        handle.transform.translation = [0.0, 0.0, 1.0];
        handle.transform.recompute_model();
        let handle = world.add_component(handle);
        let pointer = world.add_component(PointerComponent::new());
        world.add_child(base, yaw).unwrap();
        world.add_child(yaw, yoke).unwrap();
        world.add_child(yoke, pitch).unwrap();
        world.add_child(pitch, handle).unwrap();
        systems.transform_changed(&mut world, &mut visuals, base);
        systems.grabbable.install_handlers(&mut systems.rx);

        let raycaster = ComponentId::default();
        let direction_world = [1.0, 0.0, 0.0];
        systems.rx.dispatch_event_handlers(
            &mut world,
            &Signal::event(
                handle,
                EventSignal::GrabStart {
                    pointer,
                    target: handle,
                    renderable: handle,
                    raycaster,
                    ray_origin_world: [-1.0, 0.0, 1.0],
                    ray_dir_world: direction_world,
                },
            ),
        );
        systems.grabbable.tick(&mut world, &assets, &mut queue, 0.0);
        let angle = |world: &World, id| {
            world
                .get_component_by_id_as::<TransformOperatorComponent>(id)
                .and_then(|operator| operator.hinge_settings())
                .unwrap()
                .angle()
        };

        // Sideways: the yaw hinge swings the handle after the hand; no pitch.
        let mut raycasts = RayCastSystem::default();
        raycasts.set_current_ray_for_test(
            raycaster,
            PointerRaySnapshot { origin_world: [-0.5, 0.0, 1.0], direction_world },
        );
        assert!(systems.grabbable.tick_hinge_grabs(&mut world, &raycasts, &mut queue));
        systems.transform_changed(&mut world, &mut visuals, yaw);
        assert!((angle(&world, yaw) - 0.5f32.atan2(1.0)).abs() < 1e-4);
        assert!(angle(&world, pitch).abs() < 1e-5);

        // Up: the pitch hinge lifts the handle after the hand; yaw holds.
        raycasts.set_current_ray_for_test(
            raycaster,
            PointerRaySnapshot { origin_world: [-0.5, 0.3, 1.0], direction_world },
        );
        assert!(systems.grabbable.tick_hinge_grabs(&mut world, &raycasts, &mut queue));
        assert!((angle(&world, yaw) - 0.5f32.atan2(1.0)).abs() < 1e-4);
        assert!(angle(&world, pitch) < -0.2);
    }
}
