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
        drive.paced = None;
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
        let mut paced = None;
        if support_up.is_some() && drive.throttle != 0.0 {
            let sign = drive.throttle.signum();
            let amount = drive.throttle.abs();
            let along = direction.map(|axis| axis * sign);
            let current = vec3_dot(*linear, along);
            let delta = if drive.speed_limit.is_none() && drive.reach_seconds > 0.0 {
                // Gains the same speed each second on any ground: aim a step
                // past the last aim, not past what friction left of it, with
                // at most the full push. Throttle scales gain and top speed.
                let top = provider.max_speed * pull * amount;
                let gain = provider.max_speed / drive.reach_seconds * pull * amount * dt;
                let last = drive.paced.filter(|last| last.signum() == sign);
                let aim = last.map_or(current, |last| last.abs().max(current)) + gain;
                let delta = (aim.min(top) - current).clamp(0.0, 16.0 * pull * dt);
                paced = Some((current + delta).max(f32::MIN_POSITIVE) * sign);
                delta
            } else {
                let top = drive
                    .speed_limit
                    .map_or(provider.max_speed, |limit| limit.min(provider.max_speed));
                (amount * 16.0 * pull * dt).min((top * pull - current).max(0.0))
            };
            *linear = vec3_add(*linear, vec3_scale(along, delta));
        }
        drive.paced = paced;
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
        acceleration.set_drive(1.0, 0.0, false, None).unwrap();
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
                    .set_drive(0.0, 0.0, false, None)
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

    /// Speed along -Z after `seconds` of `throttle` with a 26 m/s drive that
    /// reaches it in 3.5 s, on ground whose friction takes `friction` m/s^2.
    fn paced(throttle: f32, limit: Option<f32>, friction: f32, seconds: f32) -> f32 {
        let mut world = World::default();
        let target = world.add_component(TransformComponent::new());
        let velocity = world.add_component(VelocityComponent::new());
        let mut acceleration = AccelerationComponent::default();
        acceleration.configure_drive();
        acceleration.max_speed = 26.0;
        acceleration.set_reach_seconds(3.5).unwrap();
        acceleration.set_drive(throttle, 0.0, false, limit).unwrap();
        let provider = world.add_component(acceleration);
        world.add_child(velocity, provider).unwrap();
        let mut emit = CommandQueue::new();
        let (mut linear, mut angular) = ([0.0; 3], [0.0; 3]);
        let dt = 1.0 / 90.0;
        for _ in 0..(seconds / dt).round() as usize {
            step(&mut world, velocity, target, Some([0.0, 1.0, 0.0]), &mut linear, &mut angular, dt, &mut emit);
            linear[2] += (friction * dt).min(-linear[2]);
        }
        -linear[2]
    }

    #[test]
    fn a_paced_drive_reaches_top_speed_in_its_time_on_any_ground() {
        for friction in [0.0, 2.5, 8.3] {
            let halfway = paced(1.0, None, friction, 1.75);
            assert!((halfway - 13.0).abs() < 0.5, "{friction}: {halfway}");
            let early = paced(1.0, None, friction, 3.0);
            assert!(early < 23.0, "{friction}: {early}");
            let top = paced(1.0, None, friction, 3.7);
            assert!((top - 26.0).abs() < 0.2, "{friction}: {top}");
        }
        // Half throttle: half the top speed. A limited command keeps to it.
        assert!((paced(0.5, None, 8.3, 5.0) - 13.0).abs() < 0.2);
        assert!((paced(1.0, Some(6.5), 2.5, 5.0) - 6.5).abs() < 0.2);
    }
}
