//! Webcam-tracked leg goals (MediaPipe). The camera supplies leg shape only:
//! hip-to-foot vectors in its own pelvis frame. Placement comes from the
//! avatar: its XR-driven hips, its pelvis facing and the floor under it, so the
//! camera's frame never needs aligning with XR. No joint writes here.
use super::FootGoal;
use crate::engine::ecs::system::mediapipe_tracking_system::{BodyLandmark as L, BodyPose};
use crate::utils::math::{
    quat_mul, quat_nlerp, shortest_arc_quat, vec3_cross, vec3_dot, vec3_len, vec3_lerp,
    vec3_normalize, vec3_scale, vec3_sub,
};

const FADE_SECONDS: f32 = 0.25;
/// A tracked sole this close to the tracked floor is planted on the support.
const PLANTED_LIFT: f32 = 0.04;
/// Knee offsets from the hip-ankle line shorter than this keep the rig's pole.
const MIN_POLE: f32 = 0.02;
/// Per-sample blend of the avatar/webcam leg-length ratio.
const SCALE_BLEND: f32 = 0.05;
const UP: [f32; 3] = [0., 1., 0.];
/// Hip, knee, ankle, heel, toe for the left then the right leg.
const LEGS: [[L; 5]; 2] = [
    [L::LeftHip, L::LeftKnee, L::LeftAnkle, L::LeftHeel, L::LeftFootIndex],
    [L::RightHip, L::RightKnee, L::RightAnkle, L::RightHeel, L::RightFootIndex],
];

#[derive(Debug, Clone, Copy)]
pub(super) struct TrackedLeg {
    pub goal: FootGoal,
    pub pole: Option<[f32; 3]>,
    pub planted: bool,
}

/// The avatar's current leg frame, from the rig at rest under its live pelvis.
pub(super) struct AvatarLegs {
    pub hips: [[f32; 3]; 2],
    pub soles: [[f32; 3]; 2],
    pub rotations: [[f32; 4]; 2],
    /// Support height under each rest sole, if any.
    pub floors: [Option<f32>; 2],
}

#[derive(Debug, Default)]
pub(super) struct LegTracking {
    /// This frame's pose from the AVC's `MediaPipeTracking.legs(true)` child.
    pub pose: Option<BodyPose>,
    weight: f32,
    scale: Option<f32>,
    last: Option<[TrackedLeg; 2]>,
}

impl LegTracking {
    /// Advance the fade and return its weight with the tracked goals (the
    /// last good ones while fading out). `None` once fully released.
    pub fn advance(&mut self, avatar: &AvatarLegs, dt: f32) -> Option<(f32, [TrackedLeg; 2])> {
        let legs = self.pose.and_then(|pose| self.solve(&pose, avatar));
        if legs.is_some() {
            self.last = legs;
        }
        let step = dt.max(0.) / FADE_SECONDS;
        if legs.is_some() && self.weight == 0. {
            eprintln!("[LowerBodyIK] webcam legs engaged");
        } else if legs.is_none() && self.weight == 1. {
            eprintln!("[LowerBodyIK] webcam legs lost: fading back to walking IK");
        }
        self.weight = if legs.is_some() {
            (self.weight + step).min(1.)
        } else {
            (self.weight - step).max(0.)
        };
        if self.weight <= 0. {
            self.last = None;
            return None;
        }
        self.last.map(|legs| (self.weight, legs))
    }

    pub fn reset(&mut self) {
        self.weight = 0.;
        self.last = None;
    }

    fn solve(&mut self, pose: &BodyPose, avatar: &AvatarLegs) -> Option<[TrackedLeg; 2]> {
        if !pose.tracking {
            return None;
        }
        let points = LEGS.map(|leg| leg.map(|l| pose.point(l)));
        if points.iter().flatten().any(Option::is_none) {
            return None;
        }
        let p = points.map(|leg| leg.map(Option::unwrap));
        let [left, right] = p;
        // The camera's pelvis frame and the avatar's: left +X, up +Y, forward +Z.
        let camera_x = horizontal(vec3_sub(left[0], right[0]))?;
        let camera_z = vec3_cross(camera_x, UP);
        let avatar_x = horizontal(vec3_sub(avatar.hips[0], avatar.hips[1]))?;
        let avatar_z = vec3_cross(avatar_x, UP);
        let to_avatar = |v: [f32; 3]| {
            let (x, z) = (vec3_dot(v, camera_x), vec3_dot(v, camera_z));
            std::array::from_fn::<f32, 3, _>(|k| avatar_x[k] * x + UP[k] * v[1] + avatar_z[k] * z)
        };
        let camera_length = p
            .iter()
            .map(|[hip, knee, ankle, heel, toe]| {
                let sole_y = (heel[1] + toe[1]) * 0.5;
                vec3_len(vec3_sub(*knee, *hip))
                    + vec3_len(vec3_sub(*ankle, *knee))
                    + (ankle[1] - sole_y).max(0.)
            })
            .sum::<f32>();
        let avatar_length = (0..2)
            .map(|i| vec3_len(vec3_sub(avatar.soles[i], avatar.hips[i])))
            .sum::<f32>();
        if camera_length < 0.2 || !avatar_length.is_finite() {
            return None;
        }
        let ratio = avatar_length / camera_length;
        let scale = *self
            .scale
            .insert(self.scale.map_or(ratio, |s| s + SCALE_BLEND * (ratio - s)));
        Some(std::array::from_fn(|i| {
            let [hip, knee, ankle, heel, toe] = p[i];
            let sole = vec3_lerp(heel, toe, 0.5);
            // Tracked floor is y = 0, so the sole's height is its lift.
            let lift = sole[1].max(0.);
            let planted = lift < PLANTED_LIFT;
            let reach = to_avatar(vec3_scale(vec3_sub(sole, hip), scale));
            let base = avatar.hips[i];
            let height = match avatar.floors[i] {
                Some(floor) if planted => floor,
                Some(floor) => floor + lift * scale,
                None => base[1] + reach[1],
            };
            let knee_offset = vec3_sub(knee, vec3_lerp(hip, ankle, 0.5));
            let pole = (vec3_len(knee_offset) >= MIN_POLE)
                .then(|| vec3_normalize(to_avatar(knee_offset)));
            let mut toe_direction = to_avatar(vec3_sub(toe, heel));
            if planted {
                toe_direction[1] = 0.;
            }
            let rotation = if vec3_len(toe_direction) > 1e-3 {
                quat_mul(
                    shortest_arc_quat(avatar_z, vec3_normalize(toe_direction)),
                    avatar.rotations[i],
                )
            } else {
                avatar.rotations[i]
            };
            TrackedLeg {
                goal: FootGoal {
                    sole: [base[0] + reach[0], height, base[2] + reach[2]],
                    rotation,
                },
                pole,
                planted,
            }
        }))
    }
}

/// Blend a policy goal toward a tracked one.
pub(super) fn blend(goal: FootGoal, tracked: FootGoal, weight: f32) -> FootGoal {
    FootGoal {
        sole: vec3_lerp(goal.sole, tracked.sole, weight),
        rotation: quat_nlerp(goal.rotation, tracked.rotation, weight),
    }
}

fn horizontal(v: [f32; 3]) -> Option<[f32; 3]> {
    let flat = [v[0], 0., v[2]];
    (vec3_len(flat) > 1e-3).then(|| vec3_normalize(flat))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::system::mediapipe_tracking_system::LANDMARKS;

    fn standing(left_foot_forward: f32, left_lift: f32) -> BodyPose {
        let mut pose = BodyPose {
            tracking: true,
            valid: [true; LANDMARKS],
            ..Default::default()
        };
        for (side, x) in [(0, 0.1), (1, -0.1)] {
            let (forward, lift) = if side == 0 { (left_foot_forward, left_lift) } else { (0., 0.) };
            let [hip, knee, ankle, heel, toe] = LEGS[side];
            pose.points[hip as usize] = [x, 0.9, 0.];
            pose.points[knee as usize] = [x, 0.5 + lift * 0.5, forward * 0.5 + 0.03];
            pose.points[ankle as usize] = [x, 0.08 + lift, forward];
            pose.points[heel as usize] = [x, lift, forward - 0.05];
            pose.points[toe as usize] = [x, lift, forward + 0.15];
        }
        pose
    }

    fn avatar() -> AvatarLegs {
        // Avatar turned 180 degrees: its left (+X) is world -X, forward is -Z.
        AvatarLegs {
            hips: [[-0.1, 0.9, 0.], [0.1, 0.9, 0.]],
            soles: [[-0.1, 0., 0.], [0.1, 0., 0.]],
            rotations: [[0., 1., 0., 0.]; 2],
            floors: [Some(0.), Some(0.)],
        }
    }

    #[test]
    fn planted_feet_land_on_the_floor_under_the_hips() {
        let mut tracking = LegTracking {
            pose: Some(standing(0., 0.)),
            ..Default::default()
        };
        let (weight, legs) = tracking.advance(&avatar(), 0.1).unwrap();
        assert!((weight - 0.4).abs() < 1e-5);
        for (i, leg) in legs.iter().enumerate() {
            assert!(leg.planted);
            assert_eq!(leg.goal.sole[1], 0.);
            let hip = avatar().hips[i];
            assert!((leg.goal.sole[0] - hip[0]).abs() < 1e-4, "{:?}", leg.goal.sole);
        }
    }

    #[test]
    fn a_step_forward_follows_the_avatar_facing_and_lifts() {
        let mut tracking = LegTracking {
            pose: Some(standing(0.3, 0.2)),
            ..Default::default()
        };
        let (_, [left, right]) = tracking.advance(&avatar(), 1.).unwrap();
        // Camera forward is +Z; the avatar faces -Z, so the step goes to -Z.
        assert!(left.goal.sole[2] < -0.25, "{:?}", left.goal.sole);
        assert!(!left.planted && left.goal.sole[1] > 0.15);
        assert!(right.goal.sole[2].abs() < 0.06);
        assert!(left.pole.is_some_and(|pole| pole[2] < 0.));
    }

    #[test]
    fn losing_the_legs_fades_out_with_the_last_goals() {
        let mut tracking = LegTracking {
            pose: Some(standing(0., 0.)),
            ..Default::default()
        };
        tracking.advance(&avatar(), 1.).unwrap();
        tracking.pose = None;
        let (weight, _) = tracking.advance(&avatar(), 0.1).unwrap();
        assert!((weight - 0.6).abs() < 1e-5);
        assert!(tracking.advance(&avatar(), 1.).is_none());
    }
}
