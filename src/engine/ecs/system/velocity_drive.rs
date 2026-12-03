//! Fixed-step chassis commands for an opt-in Velocity drive provider.
use crate::engine::ecs::component::{AccelerationComponent, TransformComponent};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::utils::math::{self, vec3_add, vec3_cross, vec3_dot, vec3_len, vec3_scale, vec3_sub};

pub(super) fn step(
    world: &mut World,
    velocity: ComponentId,
    target: ComponentId,
    support_up: Option<[f32; 3]>,
    linear: &mut [f32; 3],
    angular: &mut [f32; 3],
    dt: f32,
    emit: &mut dyn SignalEmitter,
) {
    let Some(provider) = world.children_of(velocity).iter().copied().find(|&id| {
        world
            .get_component_by_id_as::<AccelerationComponent>(id)
            .is_some_and(|a| a.drive.is_some())
    }) else {
        return;
    };
    let Some(chassis) = world.get_component_by_id_as::<TransformComponent>(target) else {
        return;
    };
    let facing = math::quat_rotate_vec3(chassis.transform.rotation, [0., 0., -1.]);
    let up = math::quat_rotate_vec3(chassis.transform.rotation, [0., 1., 0.]);
    let provider = world
        .get_component_by_id_as_mut::<AccelerationComponent>(provider)
        .unwrap();
    let drive = provider.drive.as_mut().unwrap();
    let normal = support_up.unwrap_or(up);
    let tangent = vec3_sub(facing, vec3_scale(normal, vec3_dot(facing, normal)));
    let direction = math::vec3_normalize(tangent);
    let speed = vec3_dot(*linear, direction);

    if drive.braking {
        // Brake in the contact plane and retain gravity/normal motion.
        if support_up.is_some() {
            let tangent_velocity = vec3_sub(*linear, vec3_scale(normal, vec3_dot(*linear, normal)));
            let tangent_speed = vec3_len(tangent_velocity);
            if tangent_speed > 0.0 {
                *linear = vec3_sub(
                    *linear,
                    vec3_scale(tangent_velocity, (45.0 * dt / tangent_speed).min(1.0)),
                );
            }
        }
    } else {
        // A dragging corner: friction along the ground (6 m/s^2 at full
        // drag, under the throttle's 16), and weaker acceleration and top
        // speed: with its rear dragging a truck still crawls along.
        let pull = 1.0 - 0.6 * drive.drag;
        if support_up.is_some() && drive.drag > 0.0 {
            let tangent_velocity = vec3_sub(*linear, vec3_scale(normal, vec3_dot(*linear, normal)));
            let tangent_speed = vec3_len(tangent_velocity);
            if tangent_speed > 0.0 {
                *linear = vec3_sub(
                    *linear,
                    vec3_scale(tangent_velocity, (6.0 * drive.drag * dt / tangent_speed).min(1.0)),
                );
            }
        }
        if support_up.is_some() && drive.throttle != 0.0 {
            let along = direction.map(|axis| axis * drive.throttle.signum());
            let delta = (drive.throttle.abs() * 16.0 * pull * dt)
                .min((provider.max_speed * pull - vec3_dot(*linear, along)).max(0.0));
            *linear = vec3_add(*linear, vec3_scale(along, delta));
        }
    }

    if support_up.is_some() {
        // Follow the supporting plane with bounded pitch/roll correction.
        // Independent angular velocity is still integrated by Velocity.
        let axis = vec3_cross(up, normal);
        let sin = vec3_len(axis);
        if sin > 1e-4 {
            let correction = (sin.atan2(vec3_dot(up, normal)) * 7.0).min(2.0);
            *angular = vec3_add(*angular, vec3_scale(axis, correction / sin));
        }
        let steering_rate = -drive.steering * (speed / 5.0).clamp(-1.0, 1.0) * 1.2;
        *angular = vec3_add(*angular, vec3_scale(normal, steering_rate));
    }

    for wheel in drive.wheels.iter_mut().flatten() {
        let steer_angle = if wheel.front {
            -0.48 * drive.steering
        } else {
            0.0
        };
        if steer_angle != wheel.steer_angle {
            wheel.steer_angle = steer_angle;
            rotate_pivot(wheel.steering, [0., 1., 0.], steer_angle, emit);
        }
        if speed.abs() > 0.01 {
            wheel.roll_angle =
                (wheel.roll_angle + speed * dt / wheel.radius).rem_euclid(std::f32::consts::TAU);
            rotate_pivot(wheel.spin, [1., 0., 0.], wheel.roll_angle, emit);
        }
    }
}

fn rotate_pivot(id: ComponentId, axis: [f32; 3], angle: f32, emit: &mut dyn SignalEmitter) {
    emit.push_intent_now(
        id,
        IntentValue::UpdateTransform {
            component_id: id,
            translation: [0.; 3],
            rotation_quat_xyzw: math::quat_from_axis_angle(axis, angle),
            scale: [1.; 3],
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::CommandQueue;
    use crate::engine::ecs::component::VelocityComponent;

    /// Speed along -Z after `steps` at full throttle (then coasting), with
    /// the given drag.
    fn run(drag: f32, throttle_steps: usize, coast_steps: usize) -> f32 {
        let mut world = World::default();
        let target = world.add_component(TransformComponent::new());
        let velocity = world.add_component(VelocityComponent::new());
        let mut acceleration = AccelerationComponent::default();
        acceleration.configure_drive();
        acceleration.set_drive(1.0, 0.0, false).unwrap();
        acceleration.set_drive_drag(drag).unwrap();
        let provider = world.add_component(acceleration);
        world.add_child(velocity, provider).unwrap();
        let mut emit = CommandQueue::new();
        let (mut linear, mut angular) = ([0.0; 3], [0.0; 3]);
        let dt = 1.0 / 120.0;
        for step_index in 0..throttle_steps + coast_steps {
            if step_index == throttle_steps {
                world
                    .get_component_by_id_as_mut::<AccelerationComponent>(provider)
                    .unwrap()
                    .set_drive(0.0, 0.0, false)
                    .unwrap();
            }
            step(&mut world, velocity, target, Some([0.0, 1.0, 0.0]), &mut linear, &mut angular, dt, &mut emit);
        }
        -linear[2]
    }

    #[test]
    fn a_dragging_chassis_gains_less_speed_and_slows_by_itself() {
        let clean = run(0.0, 60, 0);
        let dragging = run(1.0, 60, 0);
        assert!(clean > 4.0, "{clean}");
        assert!(dragging < clean * 0.5, "{dragging} vs {clean}");
        // Coasting: no drag keeps its speed; drag brings it to rest.
        assert!((run(0.0, 60, 60) - clean).abs() < 1e-4);
        assert_eq!(run(0.5, 120, 240), 0.0);
    }
}
