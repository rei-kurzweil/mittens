//! Sitting torso: the hips stay on the seat, and the spine and neck bend and
//! twist together to reach the tracked head. What they can't reach moves the
//! hips off the seat, so the neck never stretches.
use super::UpperBodyIkSystem;
use super::rig::{MAX_BONES, SpineRig, emit_pose};
use crate::engine::ecs::component::{AvatarControlComponent, TransformComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::ecs::system::ik::BodyMode;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::TransformTrs;
use crate::utils::math::{
    mat4_inverse, mat4_mul, quat_conjugate, quat_from_axis_angle, quat_mul, quat_normalize,
    quat_rotate_vec3, quat_rotation_y, quat_to_axis_angle, shortest_arc_quat, vec3_add,
    vec3_cross, vec3_dot, vec3_len, vec3_normalize, vec3_scale, vec3_sub,
};

/// Most the spine and neck bend from hips to head, in radians.
const MAX_BEND: f32 = 1.2;
/// Radians the torso twists after a head turned a little: this times the sine.
const SMALL_TWIST: f32 = 0.45;
/// Past this head yaw the neck has had its share, and the torso takes
/// `TWIST_SHARE` of the rest, up to `MAX_TWIST`.
const TWIST_FROM: f32 = std::f32::consts::FRAC_PI_4;
const TWIST_SHARE: f32 = 0.75;
const MAX_TWIST: f32 = 0.96;
/// The last of the way to straight behind, where the twist unwinds: the head
/// may come round the other side, and the torso mustn't snap across.
const UNWIND: f32 = std::f32::consts::FRAC_PI_6;
const ITERATIONS: usize = 12;

/// The spine bones above the hips, then the neck.
type Turns = [[f32; 4]; MAX_BONES];

#[derive(Debug, Clone, Copy)]
struct SeatedTorso {
    root: TransformTrs,
    turns: Turns,
    /// World metres the hips are off the seat, along its up.
    lifted: f32,
}

/// How far the torso twists after a head turned `yaw` from the seat's forward.
fn twist_for(yaw: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let yaw = (yaw + PI).rem_euclid(TAU) - PI;
    let turned = yaw.abs();
    let twist = SMALL_TWIST * turned.min(TWIST_FROM).sin()
        + TWIST_SHARE * (turned - TWIST_FROM).max(0.0);
    let unwound = ((PI - turned) / UNWIND).clamp(0.0, 1.0);
    (twist.min(MAX_TWIST) * unwound).copysign(yaw)
}

fn rotation_from(v: [f32; 3]) -> [f32; 4] {
    let angle = vec3_len(v);
    if angle < 1e-7 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        quat_from_axis_angle(vec3_scale(v, angle.recip()), angle)
    }
}

impl SpineRig {
    /// Root rotation, in the seat's axes, that faces the avatar along -Z.
    fn seat_facing(&self) -> [f32; 4] {
        let forward = vec3_cross(self.pitch_axis, [0.0, 1.0, 0.0]);
        quat_rotation_y(std::f32::consts::PI - forward[0].atan2(forward[2]))
    }

    /// The head from the hip joints sitting upright, in the seat's axes.
    pub(crate) fn seated_head_offset(&self) -> [f32; 3] {
        let head = self
            .segments()
            .iter()
            .fold(self.hips_in_root, |sum, segment| vec3_add(sum, *segment));
        quat_rotate_vec3(self.seat_facing(), vec3_sub(head, self.hip_joints_in_root))
    }

    /// One equal bend per joint, and the twist shared by the spine bones: the
    /// higher, the more, as a waist hardly turns and a chest does.
    fn turns(&self, bend: [f32; 3], twist: f32) -> Turns {
        let bend = rotation_from(vec3_scale(bend, (self.count as f32).recip()));
        let spine = self.count - 1;
        let part = twist / (spine * (spine + 1) / 2) as f32;
        std::array::from_fn(|i| {
            if i + 1 < self.count {
                quat_mul(bend, quat_rotation_y(part * (i + 1) as f32))
            } else {
                bend
            }
        })
    }

    /// Root-frame head position from the lowest spine bone.
    fn head_from_spine(&self, turns: &Turns) -> [f32; 3] {
        let mut turned = [0.0, 0.0, 0.0, 1.0];
        let mut head = [0.0; 3];
        for (segment, turn) in self.segments()[1..].iter().zip(turns) {
            turned = quat_mul(turned, *turn);
            head = vec3_add(head, quat_rotate_vec3(turned, *segment));
        }
        head
    }

    fn sit(
        &self,
        seat: TransformTrs,
        scale: [f32; 3],
        head: [f32; 3],
        head_rotation: [f32; 4],
    ) -> SeatedTorso {
        let size = scale[0];
        let rotation = quat_normalize(quat_mul(seat.rotation_quat_xyzw, self.seat_facing()));
        let hips = quat_rotate_vec3(rotation, vec3_scale(self.hip_joints_in_root, size));
        let position = vec3_sub(seat.translation, hips);
        let head_in_root = vec3_scale(
            quat_rotate_vec3(quat_conjugate(rotation), vec3_sub(head, position)),
            size.recip(),
        );
        let spine = vec3_add(self.hips_in_root, self.segments()[0]);
        let target = vec3_sub(head_in_root, spine);
        let looking = quat_mul(quat_conjugate(rotation), head_rotation);
        let twist = twist_for(2.0 * looking[1].atan2(looking[3]));
        let mut bend = [0.0; 3];
        if vec3_len(target) > 1e-3 {
            for _ in 0..ITERATIONS {
                let reached = self.head_from_spine(&self.turns(bend, twist));
                let (axis, angle) = quat_to_axis_angle(shortest_arc_quat(
                    vec3_normalize(reached),
                    vec3_normalize(target),
                ));
                // Bent equally, the head swings about two thirds of the total.
                bend = vec3_add(bend, vec3_scale(axis, 1.4 * angle));
                let total = vec3_len(bend);
                if total > MAX_BEND {
                    bend = vec3_scale(bend, MAX_BEND / total);
                }
            }
        }
        let turns = self.turns(bend, twist);
        let short = vec3_sub(target, self.head_from_spine(&turns));
        let slide = quat_rotate_vec3(rotation, vec3_scale(short, size));
        SeatedTorso {
            root: TransformTrs::new(vec3_add(position, slide), rotation, scale),
            turns,
            lifted: vec3_dot(slide, quat_rotate_vec3(seat.rotation_quat_xyzw, [0.0, 1.0, 0.0])),
        }
    }

    fn write_seated(&mut self, emit: &mut dyn SignalEmitter, turns: &Turns) {
        // A root-frame turn, in the joint's own rest axes.
        let turned = |rest: TransformTrs, in_root: [f32; 4], turn: [f32; 4]| TransformTrs {
            rotation_quat_xyzw: quat_mul(
                rest.rotation_quat_xyzw,
                quat_mul(quat_conjugate(in_root), quat_mul(turn, in_root)),
            ),
            ..rest
        };
        emit_pose(emit, self.bones[0], self.rest[0]);
        for i in 1..self.count {
            emit_pose(
                emit,
                self.bones[i],
                turned(self.rest[i], self.rest_in_root[i], turns[i - 1]),
            );
        }
        emit_pose(
            emit,
            self.neck,
            turned(self.neck_rest, self.neck_in_root, turns[self.count - 1]),
        );
        self.active = true;
        self.neck_turned = true;
    }
}

/// Place the operator-owned model root, as the head/neck constraint does: its
/// parent's evaluated basis is kept and the world matrix is written with it.
fn place_root(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    root: ComponentId,
    place: impl FnOnce(TransformTrs, [[f32; 4]; 4]) -> Option<TransformTrs>,
) -> Option<()> {
    let root_world = TransformSystem::transform_world(world, root)?;
    let transform = &world.get_component_by_id_as::<TransformComponent>(root)?.transform;
    let basis = mat4_mul(root_world, mat4_inverse(transform.model)?);
    let current = TransformTrs::new(transform.translation, transform.rotation, transform.scale);
    let local = place(current, basis)?;
    if !local.is_finite() {
        return None;
    }
    let transform = &mut world
        .get_component_by_id_as_mut::<TransformComponent>(root)?
        .transform;
    transform.translation = local.translation;
    transform.rotation = local.rotation_quat_xyzw;
    transform.recompute_model();
    let placed = mat4_mul(basis, transform.model);
    TransformSystem::set_cached_world(world, root, placed);
    emit.push_intent_now(root, IntentValue::UpdateTransformWorld { component_id: root });
    Some(())
}

impl UpperBodyIkSystem {
    /// Give the model root its own rotation back once an avatar stops
    /// sitting. Runs before the head/neck constraint takes over again.
    pub fn release_seats(&mut self, world: &mut World, emit: &mut dyn SignalEmitter) {
        for (&id, instance) in &mut self.avatars {
            let Some((root, rotation)) = instance.standing else {
                continue;
            };
            let seated = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .is_some_and(|avatar| {
                    avatar.solved_posture == BodyMode::Seated && avatar.model_root_id == Some(root)
                });
            if seated {
                continue;
            }
            instance.standing = None;
            let _ = place_root(world, emit, root, |current, _| {
                Some(TransformTrs {
                    rotation_quat_xyzw: rotation,
                    ..current
                })
            });
        }
    }

    /// Pose the torso of every seated avatar. Returns whether there were any.
    pub fn tick_seated(&mut self, world: &mut World, emit: &mut dyn SignalEmitter) -> bool {
        let mut any = false;
        for (&id, instance) in &mut self.avatars {
            let Some(spine) = &mut instance.spine else {
                continue;
            };
            let Some(avatar) = world
                .get_component_by_id_as::<AvatarControlComponent>(id)
                .filter(|avatar| avatar.solved_posture == BodyMode::Seated && !avatar.paused)
            else {
                continue;
            };
            let pose = |id: Option<ComponentId>| {
                TransformTrs::from_matrix(TransformSystem::transform_world(world, id?)?).ok()
            };
            let (Some(seat), Some(root), Some(head), Some(mount)) = (
                pose(avatar.seat),
                pose(Some(spine.root)),
                pose(avatar.displaced_head),
                pose(avatar.head_mount),
            ) else {
                continue;
            };
            let mut seat = seat;
            seat.translation = vec3_add(
                seat.translation,
                quat_rotate_vec3(
                    seat.rotation_quat_xyzw,
                    [0.0, avatar.seat_lift, -avatar.seat_forward],
                ),
            );
            let torso = spine.sit(seat, root.scale, head.translation, mount.rotation_quat_xyzw);
            let root = spine.root;
            let standing = &mut instance.standing;
            let placed = place_root(world, emit, root, |current, basis| {
                standing.get_or_insert((root, current.rotation_quat_xyzw));
                let local = mat4_mul(mat4_inverse(basis)?, torso.root.to_matrix().ok()?);
                TransformTrs::from_matrix(local).ok()
            });
            if placed.is_some() {
                spine.write_seated(emit, &torso.turns);
                if let Some(avatar) =
                    world.get_component_by_id_as_mut::<AvatarControlComponent>(id)
                {
                    avatar.seat_excess = torso.lifted.max(0.0);
                }
                any = true;
            }
        }
        any
    }
}

#[cfg(test)]
mod tests {
    use super::super::rig::tests::rig;
    use super::*;

    const NONE: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

    fn seat() -> TransformTrs {
        TransformTrs::new([3.0, 1.1, -2.0], quat_rotation_y(0.7), [1.0; 3])
    }

    /// World positions of the hip joints and the head in a solved pose.
    fn joints(spine: &SpineRig, torso: &SeatedTorso) -> ([f32; 3], [f32; 3]) {
        let size = torso.root.scale[0];
        let at = |p: [f32; 3]| {
            vec3_add(
                torso.root.translation,
                quat_rotate_vec3(torso.root.rotation_quat_xyzw, vec3_scale(p, size)),
            )
        };
        let base = vec3_add(spine.hips_in_root, spine.segments()[0]);
        (
            at(spine.hip_joints_in_root),
            at(vec3_add(base, spine.head_from_spine(&torso.turns))),
        )
    }

    fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
        vec3_len(vec3_sub(a, b))
    }

    #[test]
    fn an_upright_rider_sits_on_the_seat_facing_its_way() {
        for scale in [0.5, 1.0] {
            for rises in [vec![0.1, 0.15, 0.2, 0.1], vec![0.1, 0.15, 0.1, 0.1, 0.1]] {
                let spine = rig(&rises);
                let offset = vec3_scale(spine.seated_head_offset(), scale);
                let head = vec3_add(
                    seat().translation,
                    quat_rotate_vec3(seat().rotation_quat_xyzw, offset),
                );
                let facing = quat_mul(seat().rotation_quat_xyzw, spine.seat_facing());
                let torso = spine.sit(seat(), [scale; 3], head, facing);
                let (hips, reached) = joints(&spine, &torso);
                assert!(apart(hips, seat().translation) < 1e-3, "hips {hips:?}");
                assert!(apart(reached, head) < 1e-3, "head {reached:?} for {head:?}");
                let forward = quat_rotate_vec3(torso.root.rotation_quat_xyzw, [0.0, 0.0, 1.0]);
                let wanted = quat_rotate_vec3(seat().rotation_quat_xyzw, [0.0, 0.0, -1.0]);
                assert!(apart(forward, wanted) < 1e-4, "faces {forward:?}");
            }
        }
    }

    #[test]
    fn leaning_bends_the_spine_and_barely_moves_the_hips() {
        let spine = rig(&[0.1, 0.15, 0.1, 0.1, 0.1]);
        let upright = vec3_add(
            seat().translation,
            quat_rotate_vec3(seat().rotation_quat_xyzw, spine.seated_head_offset()),
        );
        for lean in [[0.0, -0.02, -0.15], [0.15, -0.02, 0.0], [-0.1, -0.02, 0.1]] {
            let head = vec3_add(upright, quat_rotate_vec3(seat().rotation_quat_xyzw, lean));
            let torso = spine.sit(seat(), [1.0; 3], head, NONE);
            let (hips, reached) = joints(&spine, &torso);
            assert!(apart(reached, head) < 1e-3, "the neck reaches the head");
            let moved = apart(hips, seat().translation);
            assert!(moved < 0.05, "lean {lean:?} moved the hips {moved} m");
        }
    }

    #[test]
    fn the_torso_takes_most_of_a_turn_past_45_degrees_and_never_snaps() {
        let degrees = |yaw: f32| twist_for(yaw.to_radians()).to_degrees();
        for (yaw, wanted) in [(0.0, 0.0), (45.0, 18.2), (90.0, 52.0), (120.0, 55.0), (180.0, 0.0)] {
            assert!((degrees(yaw) - wanted).abs() < 0.2, "{yaw}: {}", degrees(yaw));
            assert!((degrees(-yaw) + wanted).abs() < 0.2, "-{yaw}: {}", degrees(-yaw));
        }
        for yaw in -360..360 {
            let step = degrees(yaw as f32 + 1.0) - degrees(yaw as f32);
            assert!(step.abs() < 2.0, "{yaw}: {step}");
        }
    }

    #[test]
    fn an_upright_rider_looking_aside_twists_without_moving_the_hips() {
        for rises in [vec![0.1, 0.15, 0.2, 0.1], vec![0.1, 0.15, 0.1, 0.1, 0.1]] {
            let spine = rig(&rises);
            let head = vec3_add(
                seat().translation,
                quat_rotate_vec3(seat().rotation_quat_xyzw, spine.seated_head_offset()),
            );
            let facing = quat_mul(seat().rotation_quat_xyzw, spine.seat_facing());
            let looking = quat_mul(facing, quat_rotation_y(1.57));
            let torso = spine.sit(seat(), [1.0; 3], head, looking);
            let (hips, _) = joints(&spine, &torso);
            assert!(apart(hips, seat().translation) < 1e-3, "{hips:?}");
            let turned = |i: usize| quat_to_axis_angle(torso.turns[i]).1;
            let total: f32 = (0..spine.count - 1).map(turned).sum();
            assert!((total - twist_for(1.57)).abs() < 1e-3, "{total}");
            assert!(turned(0) < 0.35 * total, "the waist turns least: {}", turned(0));
        }
    }

    #[test]
    fn looking_over_a_shoulder_keeps_the_hips_on_the_seat() {
        let spine = rig(&[0.1, 0.15, 0.1, 0.1, 0.1]);
        let upright = vec3_add(
            seat().translation,
            quat_rotate_vec3(seat().rotation_quat_xyzw, spine.seated_head_offset()),
        );
        let facing = quat_mul(seat().rotation_quat_xyzw, spine.seat_facing());
        for yaw in [-2.1, -1.57, 1.57, 2.1] {
            let looking = quat_mul(facing, quat_rotation_y(yaw));
            let lean = quat_rotate_vec3(seat().rotation_quat_xyzw, [0.1, -0.02, -0.1]);
            let head = vec3_add(upright, lean);
            let torso = spine.sit(seat(), [1.0; 3], head, looking);
            let (hips, reached) = joints(&spine, &torso);
            assert!(apart(reached, head) < 1e-3);
            assert!(apart(hips, seat().translation) < 0.05, "{yaw}: {hips:?}");
        }
    }

    #[test]
    fn a_head_out_of_reach_lifts_the_hips_instead_of_stretching_the_neck() {
        let spine = rig(&[0.1, 0.15, 0.1, 0.1, 0.1]);
        let mut head = vec3_add(seat().translation, spine.seated_head_offset());
        head[1] += 0.4;
        let torso = spine.sit(seat(), [1.0; 3], head, NONE);
        let (hips, reached) = joints(&spine, &torso);
        assert!(apart(reached, head) < 1e-3);
        assert!((hips[1] - seat().translation[1] - 0.4).abs() < 0.02, "hips {hips:?}");
        assert!((torso.lifted - 0.4).abs() < 0.02, "{}", torso.lifted);
    }
}
