//! How far a ragdoll's head may turn and tilt from its torso. The head is
//! rigid with the torso, so it would keep whatever angle it had when the body
//! went down: twisted round while aiming, or bent back from a crawl. The
//! correction is found once, at binding, and eased in.
use super::{
    Mat4, mat4_mul, quat_conjugate, quat_mul, rotation_matrix, translation, translation_matrix, vec3_scale,
};
use crate::utils::math::{quat_from_axis_angle, quat_nlerp, quat_rotation_y};

/// The whole head against the torso, in radians (AvatarControl's neck limits
/// are the neck bone's share only).
const MAX_YAW: f32 = 1.05;
const MAX_EXTENSION: f32 = 0.6;
const MAX_FLEXION: f32 = 0.8;
const MAX_ROLL: f32 = 0.52;
const SETTLE_SECONDS: f32 = 0.25;
const IDENTITY: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

#[derive(Debug)]
pub(super) struct HeadLimit {
    /// World rotation at binding that brings the head within its limits.
    correction: [f32; 4],
    settled: f32,
}

impl HeadLimit {
    /// `body` and `head`: world rotations at binding, both +X left, +Y up and
    /// +Z forward.
    pub(super) fn new(body: [f32; 4], head: [f32; 4]) -> Self {
        let relative = quat_mul(quat_conjugate(body), head);
        let limited = limit(relative);
        Self {
            correction: quat_mul(quat_mul(body, limited), quat_conjugate(head)),
            settled: 0.0,
        }
    }

    pub(super) fn advance(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.settled = (self.settled + dt / SETTLE_SECONDS).min(1.0);
        }
    }

    /// The head's world matrix at binding, turned about its own base.
    pub(super) fn apply(&self, head_bound: Mat4) -> Mat4 {
        let base = translation(head_bound);
        let turn = rotation_matrix(quat_nlerp(IDENTITY, self.correction, self.settled));
        let about_base = mat4_mul(translation_matrix(base), turn);
        let mut out = mat4_mul(mat4_mul(about_base, translation_matrix(vec3_scale(base, -1.0))), head_bound);
        // Exactly in place, whatever the rounding far from the origin.
        out[3] = head_bound[3];
        out
    }
}

/// A head rotation relative to the torso, brought within the limits: turned
/// (yaw), then tilted (+X chin down, Z sideways).
fn limit(head: [f32; 4]) -> [f32; 4] {
    let yaw_length = head[1].hypot(head[3]);
    let yaw = if yaw_length > 1e-6 {
        [0.0, head[1] / yaw_length, 0.0, head[3] / yaw_length]
    } else {
        IDENTITY
    };
    let tilt = quat_mul(quat_conjugate(yaw), head);
    // q and -q are the same turn: take the shorter one.
    let yaw_sign = if yaw[3] < 0.0 { -1.0 } else { 1.0 };
    let yaw_angle = 2.0 * (yaw_sign * yaw[1]).atan2(yaw_sign * yaw[3]);
    let yaw = quat_rotation_y(yaw_angle.clamp(-MAX_YAW, MAX_YAW));
    let planar = tilt[0].hypot(tilt[2]);
    if planar < 1e-6 {
        return yaw;
    }
    let sign = if tilt[3] < 0.0 { -1.0 } else { 1.0 };
    let angle = 2.0 * planar.atan2(tilt[3].abs());
    let pitch = (sign * tilt[0] / planar * angle).clamp(-MAX_EXTENSION, MAX_FLEXION);
    let roll = (sign * tilt[2] / planar * angle).clamp(-MAX_ROLL, MAX_ROLL);
    let bend = pitch.hypot(roll);
    if bend < 1e-6 {
        return yaw;
    }
    quat_mul(yaw, quat_from_axis_angle([pitch, 0.0, roll], bend))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::math::quat_rotate_vec3;

    fn same(a: [f32; 4], b: [f32; 4]) -> bool {
        let dot: f32 = (0..4).map(|i| a[i] * b[i]).sum();
        dot.abs() > 0.99999
    }
    const X: [f32; 3] = [1.0, 0.0, 0.0];

    #[test]
    fn a_head_within_its_limits_is_left_alone() {
        for head in [
            IDENTITY,
            quat_rotation_y(0.8),
            quat_mul(quat_rotation_y(-0.5), quat_from_axis_angle(X, 0.4)),
        ] {
            assert!(same(limit(head), head), "{head:?} became {:?}", limit(head));
        }
    }

    #[test]
    fn a_head_turned_backward_or_bent_back_stops_at_its_limit() {
        assert!(same(limit(quat_rotation_y(2.8)), quat_rotation_y(MAX_YAW)));
        assert!(same(limit(quat_rotation_y(-2.8)), quat_rotation_y(-MAX_YAW)));
        // A crawler's torso lies flat while its head still looks ahead.
        assert!(same(limit(quat_from_axis_angle(X, -1.5)), quat_from_axis_angle(X, -MAX_EXTENSION)));
        assert!(same(limit(quat_from_axis_angle(X, 1.5)), quat_from_axis_angle(X, MAX_FLEXION)));
    }

    #[test]
    fn the_correction_settles_the_head_about_its_own_base() {
        let body = quat_from_axis_angle([0.3, 1.0, 0.1], 0.9);
        let head = quat_mul(body, quat_rotation_y(2.8));
        let mut bound = rotation_matrix(head);
        bound[3] = [4.0, 1.5, -20.0, 1.0];
        let mut head_limit = HeadLimit::new(body, head);
        assert_eq!(head_limit.apply(bound)[3], bound[3]);
        for _ in 0..60 {
            head_limit.advance(1.0 / 60.0);
        }
        let settled = head_limit.apply(bound);
        assert_eq!(settled[3], bound[3]);
        let expected = quat_rotate_vec3(quat_mul(body, quat_rotation_y(MAX_YAW)), [0.0, 0.0, 1.0]);
        for axis in 0..3 {
            assert!((settled[2][axis] - expected[axis]).abs() < 1e-4);
        }
    }
}
