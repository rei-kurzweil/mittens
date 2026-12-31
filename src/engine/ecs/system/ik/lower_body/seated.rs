//! Sitting leg pose, as turns from each joint's rest pose about the avatar's
//! own axes, so it fits any bone lengths and joint orientations. No leg IK:
//! the feet end up wherever the legs reach.
use super::rig::{LowerBodyRig, emit_pose};
use crate::engine::ecs::SignalEmitter;
use crate::engine::transform::TransformTrs;
use crate::utils::math::{quat_conjugate, quat_from_axis_angle, quat_mul, quat_rotation_y};

/// Forward lift from hanging straight down, in degrees: a seat's thighs are
/// nearly level and its shins reach a little forward. The feet stay flat.
const THIGH_LIFT: f32 = 84.0;
const SHIN_LIFT: f32 = 12.0;
const FOOT_LIFT: f32 = 0.0;
/// Each leg turned outward, in degrees.
const SPREAD: f32 = 5.0;

impl LowerBodyRig {
    /// Hold both legs in the sitting pose, over hips at rest.
    pub(super) fn sit(&mut self, emit: &mut dyn SignalEmitter) {
        for (side, leg) in self.legs.iter_mut().enumerate() {
            let outward = if side == 0 { SPREAD } else { -SPREAD };
            let spread = quat_rotation_y(outward.to_radians());
            let mut above = [0.0, 0.0, 0.0, 1.0];
            for (i, lift) in [THIGH_LIFT, SHIN_LIFT, FOOT_LIFT].into_iter().enumerate() {
                let turned = quat_mul(
                    spread,
                    quat_from_axis_angle(self.left, -lift.to_radians()),
                );
                let turn = quat_mul(quat_conjugate(above), turned);
                above = turned;
                let in_root = leg.rest_in_root[i];
                let rotation = quat_mul(
                    leg.rest[i].rotation_quat_xyzw,
                    quat_mul(quat_conjugate(in_root), quat_mul(turn, in_root)),
                );
                emit_pose(
                    emit,
                    leg.joints[i],
                    TransformTrs {
                        rotation_quat_xyzw: rotation,
                        ..leg.rest[i]
                    },
                );
            }
            leg.active = true;
        }
    }
}
