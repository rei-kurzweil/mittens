//! Projective velocity blending for replicated objects, and the probes that
//! measure motion to send (docs/task/multiplayer-motion-blending.md).
//!
//! `MotionBlend` and `MotionProbe` components join this system's id sets
//! through `RegisterMotionBlending` and leave them on removal; the per-frame
//! passes iterate those sets and never search the tree. Each component's
//! target is its parent transform, cached on the component and resolved
//! again only when the parent changes or goes away.
use crate::engine::ecs::component::{
    MotionBlendComponent, MotionBlendState, MotionCorrection, MotionProbeComponent, MotionSpace,
    TransformComponent,
};
use crate::engine::ecs::system::attachment_system::{
    rider_seat, rider_seat_offset, shared_carrier_named, shared_carrier_of,
};
use crate::engine::ecs::system::{TransformOperatorSystem, TransformSystem};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::{TransformSpace, TransformTrs};
use crate::utils::math::{
    quat_conjugate, quat_from_axis_angle, quat_mul, quat_normalize, quat_rotate_vec3,
    quat_to_axis_angle, vec3_add, vec3_dot, vec3_len, vec3_lerp, vec3_scale, vec3_sub,
};

/// A target that moved further than this since the blend wrote it has
/// another writer.
const WRITER_TOLERANCE_METRES: f32 = 1.0e-3;
const WRITER_TOLERANCE_DOT: f32 = 1.0 - 1.0e-6;
/// A target this close to where the blend wants it is left alone: at rest,
/// a blend costs a comparison and moves nothing.
const IN_PLACE_METRES: f32 = 1.0e-5;
const IN_PLACE_ROTATION: f32 = 1.0e-5;
/// Probes smooth over a few frames so one uneven frame can't spike the
/// acceleration.
const PROBE_SMOOTHING_SECONDS: f32 = 0.05;
/// A step this long at this speed is a teleport (a respawn, a settled
/// ragdoll's root), not motion: peers must not carry on along it.
const TELEPORT_METRES: f32 = 1.0;
const TELEPORT_MPS: f32 = 100.0;
/// `since` for a blend that has nothing left to do.
const SETTLED: f32 = 1.0e6;

#[derive(Debug, Default)]
pub struct MultiplayerBlendingSystem {
    blends: Vec<ComponentId>,
    probes: Vec<ComponentId>,
    /// This frame's blends that show their pose on a vehicle: they wait for
    /// the vehicle's own blend to have moved it (`tick_carried_blends`).
    carried: Vec<ComponentId>,
    /// Seconds of blending passes, to time corrections.
    now: f64,
    foreign_writer_reports: u32,
    /// Times a blend moved its transform.
    writes: u64,
}

impl MultiplayerBlendingSystem {
    pub fn register_component(&mut self, world: &World, id: ComponentId) {
        if world
            .get_component_by_id_as::<MotionBlendComponent>(id)
            .is_some()
        {
            if !self.blends.contains(&id) {
                self.blends.push(id);
            }
        } else if world
            .get_component_by_id_as::<MotionProbeComponent>(id)
            .is_some()
            && !self.probes.contains(&id)
        {
            self.probes.push(id);
        }
    }

    pub fn component_removed(&mut self, id: ComponentId) {
        if let Some(index) = self.blends.iter().position(|&blend| blend == id) {
            self.blends.remove(index);
        } else if let Some(index) = self.probes.iter().position(|&probe| probe == id) {
            self.probes.remove(index);
        }
    }

    pub fn blends(&self) -> &[ComponentId] {
        &self.blends
    }

    pub fn probes(&self) -> &[ComponentId] {
        &self.probes
    }

    /// Blends that found another writer on their target (each reports once).
    pub fn foreign_writer_reports(&self) -> u32 {
        self.foreign_writer_reports
    }

    /// Times a blend moved its transform; one at rest doesn't.
    pub fn writes(&self) -> u64 {
        self.writes
    }

    /// Measure each probed transform: after physics, before poses are sent.
    pub fn tick_probes(&mut self, world: &mut World, dt: f32) {
        if self.probes.is_empty() || dt <= 0.0 {
            return;
        }
        let alpha = 1.0 - (-dt / PROBE_SMOOTHING_SECONDS).exp();
        for index in 0..self.probes.len() {
            let id = self.probes[index];
            let Some(probe) = world.get_component_by_id_as::<MotionProbeComponent>(id) else {
                continue;
            };
            let space = probe.space;
            let Some(target) = resolve_target(world, id) else {
                continue;
            };
            let Some(mut pose) = read_pose(world, target, space) else {
                continue;
            };
            let carrier = (space == MotionSpace::Carrier)
                .then(|| shared_carrier_of(world, target))
                .flatten()
                .and_then(|(vehicle, shared_id)| {
                    let frame = rigid_frame(world, vehicle)?;
                    (pose.translation, pose.rotation_quat_xyzw) =
                        into_frame(frame, pose.translation, pose.rotation_quat_xyzw);
                    Some((vehicle, shared_id.to_string()))
                });
            let seat = carrier
                .as_ref()
                .and_then(|_| rider_seat(world, target))
                .and_then(|seat| world.component_label(seat))
                .map(str::to_string);
            let [seat_lift, seat_forward] = seat
                .as_ref()
                .map_or([0.0; 2], |_| rider_seat_offset(world, target));
            let Some(probe) = world.get_component_by_id_as_mut::<MotionProbeComponent>(id) else {
                continue;
            };
            probe.seat = seat;
            probe.seat_lift = seat_lift;
            probe.seat_forward = seat_forward;
            // Boarding and stepping off start over: the last pose and speed
            // were relative to something else.
            if probe.target != Some(target) || probe.carrier != carrier {
                probe.target = Some(target);
                probe.carrier = carrier;
                probe.previous = None;
                probe.linear = [0.0; 3];
                probe.acceleration = [0.0; 3];
                probe.angular = [0.0; 3];
            }
            let rotation = quat_normalize(pose.rotation_quat_xyzw);
            let teleported = probe.previous.is_some_and(|(translation, _)| {
                let moved = vec3_len(vec3_sub(pose.translation, translation));
                moved > TELEPORT_METRES && moved > TELEPORT_MPS * dt
            });
            if teleported {
                probe.linear = [0.0; 3];
                probe.acceleration = [0.0; 3];
                probe.angular = [0.0; 3];
            } else if let Some((translation, previous_rotation)) = probe.previous {
                let raw_linear = vec3_scale(vec3_sub(pose.translation, translation), 1.0 / dt);
                let raw_angular = vec3_scale(
                    rotation_vector(quat_mul(rotation, quat_conjugate(previous_rotation))),
                    1.0 / dt,
                );
                let linear = vec3_lerp(probe.linear, raw_linear, alpha);
                let raw_acceleration = vec3_scale(vec3_sub(linear, probe.linear), 1.0 / dt);
                probe.acceleration = vec3_lerp(probe.acceleration, raw_acceleration, alpha);
                probe.linear = linear;
                probe.angular = vec3_lerp(probe.angular, raw_angular, alpha);
            }
            probe.previous = Some((pose.translation, rotation));
        }
    }

    /// Apply pending corrections and move every enabled blend's transform
    /// one frame: after network receive, before cameras.
    pub fn tick_blends(
        &mut self,
        world: &mut World,
        operators: &TransformOperatorSystem,
        emit: &mut dyn SignalEmitter,
        dt: f32,
    ) {
        self.now += dt.max(0.0) as f64;
        self.carried.clear();
        for index in 0..self.blends.len() {
            let id = self.blends[index];
            let on_a_vehicle = world
                .get_component_by_id_as::<MotionBlendComponent>(id)
                .is_some_and(|blend| {
                    blend.pending_carrier.is_some()
                        || blend.state.is_some_and(|state| state.carrier.is_some())
                });
            if on_a_vehicle {
                self.carried.push(id);
            } else {
                self.tick_blend(world, operators, emit, id, dt.max(0.0));
            }
        }
    }

    /// Move the blends whose poses are relative to a vehicle, once the moves
    /// of `tick_blends` are applied: the vehicle may be one of them. Returns
    /// whether there were any.
    pub fn tick_carried_blends(
        &mut self,
        world: &mut World,
        operators: &TransformOperatorSystem,
        emit: &mut dyn SignalEmitter,
        dt: f32,
    ) -> bool {
        for index in 0..self.carried.len() {
            self.tick_blend(world, operators, emit, self.carried[index], dt.max(0.0));
        }
        !self.carried.is_empty()
    }

    fn tick_blend(
        &mut self,
        world: &mut World,
        operators: &TransformOperatorSystem,
        emit: &mut dyn SignalEmitter,
        id: ComponentId,
        dt: f32,
    ) {
        let Some(blend) = world.get_component_by_id_as::<MotionBlendComponent>(id) else {
            return;
        };
        if !blend.enabled {
            return;
        }
        let space = blend.space;
        let has_pending = blend.pending.is_some() || blend.pending_snap.is_some();
        let shown_on = blend.state.and_then(|state| state.carrier);
        // The vehicle the new poses are relative to; `Some(None)` while it
        // isn't in this scene (yet), when they mean nothing here.
        let named = blend
            .pending_carrier
            .as_deref()
            .filter(|_| space != MotionSpace::Local)
            .map(|shared_id| shared_carrier_named(world, shared_id));
        let sent_on = if has_pending { named.flatten() } else { shown_on };
        let unknown = has_pending && named == Some(None);
        let shown_frame = shown_on.and_then(|vehicle| rigid_frame(world, vehicle));
        let sent_frame = sent_on.and_then(|vehicle| rigid_frame(world, vehicle));
        let Some(target) = resolve_target(world, id) else {
            return;
        };
        let Some(pose) = read_pose(world, target, space) else {
            return;
        };
        let rotation = quat_normalize(pose.rotation_quat_xyzw);
        let Some(blend) = world.get_component_by_id_as_mut::<MotionBlendComponent>(id) else {
            return;
        };
        if blend.target != Some(target) {
            // New or reparented: start from wherever the transform is.
            blend.target = Some(target);
            blend.state = None;
        }
        let state = blend
            .state
            .get_or_insert_with(|| resting_state(pose.translation, rotation));
        if let Some((written, written_rotation)) = state.written
            && (vec3_len(vec3_sub(written, pose.translation)) > WRITER_TOLERANCE_METRES
                || quat_dot(written_rotation, rotation).abs() < WRITER_TOLERANCE_DOT)
            && !blend.foreign_writer_reported
        {
            blend.foreign_writer_reported = true;
            self.foreign_writer_reports += 1;
            eprintln!(
                "[MotionBlend] {id:?}: something else moves its transform {target:?}; \
                 send network updates to the blend (correct / snap_to) instead"
            );
        }
        if shown_on.is_some() && shown_frame.is_none() {
            // Its vehicle is gone: stay where it left them.
            *state = resting_state(pose.translation, rotation);
        }
        if has_pending {
            blend.pending_carrier = None;
        }
        if unknown {
            blend.pending = None;
            blend.pending_snap = None;
        } else if has_pending && state.carrier != sent_on {
            // Boarded, or stepped off: the same shown pose, seen from there.
            let mut shown = (state.shown_translation, state.shown_rotation);
            if let (Some(_), Some(frame)) = (state.carrier, shown_frame) {
                shown = from_frame(frame, shown.0, shown.1);
            }
            if let Some(frame) = sent_frame {
                shown = into_frame(frame, shown.0, shown.1);
            }
            let written = state.written;
            *state = resting_state(shown.0, shown.1);
            state.written = written;
            state.carrier = sent_on;
        }
        if let Some((translation, rotation)) = blend.pending_snap.take() {
            let carrier = state.carrier;
            *state = resting_state(translation, quat_normalize(rotation));
            state.carrier = carrier;
        }
        if let Some(correction) = blend.pending.take() {
            blend.error = apply_correction(
                state,
                correction,
                blend.over,
                blend.snap,
                self.now,
            );
        }
        integrate(state, blend.over, blend.settle, dt);
        let mut shown = (state.shown_translation, state.shown_rotation);
        let frame = if state.carrier == sent_on { sent_frame } else { shown_frame };
        if let (Some(_), Some(frame)) = (state.carrier, frame) {
            shown = from_frame(frame, shown.0, shown.1);
        }
        state.written = Some(shown);
        if in_place((pose.translation, rotation), shown) {
            return;
        }
        self.writes += 1;
        let value = TransformTrs::new(shown.0, shown.1, pose.scale);
        let local = match space {
            MotionSpace::Local => value,
            MotionSpace::World | MotionSpace::Carrier => {
                let mut local = match TransformSystem::world_to_local_trs(
                    world, operators, target, value,
                ) {
                    Ok(local) => local,
                    Err(error) => {
                        eprintln!("[MotionBlend] {id:?}: can't move {target:?}: {error}");
                        return;
                    }
                };
                let transform = world
                    .get_component_by_id_as::<TransformComponent>(target)
                    .unwrap();
                // Drop roundoff from the world-to-local round trip. A
                // nonuniform parent can still require a real scale change
                // to keep the same world scale when the object turns.
                for (resolved, authored) in
                    local.scale.iter_mut().zip(transform.transform.scale)
                {
                    let magnitude = authored.abs();
                    if (*resolved - magnitude).abs() <= magnitude * 1e-5 {
                        *resolved = magnitude;
                    }
                }
                local
            }
        };
        emit.push_intent_now(
            target,
            IntentValue::SetTransformTrs {
                component_id: target,
                space: TransformSpace::Local,
                value: local,
            },
        );
    }
}

/// The transform a blend or probe works on: its parent.
fn resolve_target(world: &World, id: ComponentId) -> Option<ComponentId> {
    let parent = world.parent_of(id)?;
    world.get_component_by_id_as::<TransformComponent>(parent)?;
    Some(parent)
}

fn read_pose(world: &World, target: ComponentId, space: MotionSpace) -> Option<TransformTrs> {
    match space {
        MotionSpace::World | MotionSpace::Carrier => TransformSystem::world_trs(world, target).ok(),
        MotionSpace::Local => world
            .get_component_by_id_as::<TransformComponent>(target)
            .map(TransformComponent::trs),
    }
}

pub(super) type RigidFrame = ([f32; 3], [f32; 4]);

/// A vehicle's position and rotation, without its scale: offsets on it are
/// in metres on every machine.
pub(super) fn rigid_frame(world: &World, vehicle: ComponentId) -> Option<RigidFrame> {
    let pose = TransformSystem::world_trs(world, vehicle).ok()?;
    Some((pose.translation, quat_normalize(pose.rotation_quat_xyzw)))
}

pub(super) fn into_frame(frame: RigidFrame, translation: [f32; 3], rotation: [f32; 4]) -> RigidFrame {
    let inverse = quat_conjugate(frame.1);
    (
        quat_rotate_vec3(inverse, vec3_sub(translation, frame.0)),
        quat_normalize(quat_mul(inverse, rotation)),
    )
}

pub(super) fn from_frame(frame: RigidFrame, translation: [f32; 3], rotation: [f32; 4]) -> RigidFrame {
    (
        vec3_add(frame.0, quat_rotate_vec3(frame.1, translation)),
        quat_normalize(quat_mul(frame.1, rotation)),
    )
}

fn resting_state(translation: [f32; 3], rotation: [f32; 4]) -> MotionBlendState {
    MotionBlendState {
        carrier: None,
        shown_translation: translation,
        shown_rotation: rotation,
        blend_linear: [0.0; 3],
        blend_angular: [0.0; 3],
        follow_linear: [0.0; 3],
        follow_acceleration: [0.0; 3],
        follow_angular: [0.0; 3],
        since: SETTLED,
        previous: None,
        written: None,
    }
}

/// Steps 1 and 2: predict where the sender's object will be after T and
/// steer the shown pose there over T. Returns the error the correction found.
fn apply_correction(
    state: &mut MotionBlendState,
    correction: MotionCorrection,
    over: f32,
    snap: f32,
    now: f64,
) -> f32 {
    let t = over.max(1.0e-3);
    let rotation = quat_normalize(correction.rotation_quat_xyzw);
    let previous = state.previous.and_then(|(previous, at)| {
        let elapsed = (now - at) as f32;
        (elapsed > 1.0e-4).then_some((previous, elapsed))
    });
    // Missing motion comes from the last two corrections.
    let linear = correction
        .linear
        .or_else(|| {
            let (previous, elapsed) = previous?;
            Some(vec3_scale(
                vec3_sub(correction.translation, previous.translation),
                1.0 / elapsed,
            ))
        })
        .unwrap_or([0.0; 3]);
    let acceleration = correction
        .acceleration
        .or_else(|| {
            let (previous, elapsed) = previous?;
            Some(vec3_scale(
                vec3_sub(linear, previous.linear?),
                1.0 / elapsed,
            ))
        })
        .unwrap_or([0.0; 3]);
    let angular = correction
        .angular
        .or_else(|| {
            let (previous, elapsed) = previous?;
            Some(vec3_scale(
                rotation_vector(quat_mul(rotation, quat_conjugate(previous.rotation_quat_xyzw))),
                1.0 / elapsed,
            ))
        })
        .unwrap_or([0.0; 3]);

    let error = vec3_len(vec3_sub(state.shown_translation, correction.translation));
    if error > snap {
        state.shown_translation = correction.translation;
        state.shown_rotation = rotation;
    }
    let target = vec3_add(
        correction.translation,
        vec3_add(
            vec3_scale(linear, t),
            vec3_scale(acceleration, 0.5 * t * t),
        ),
    );
    let target_rotation =
        quat_normalize(quat_mul(rotation_from_vector(vec3_scale(angular, t)), rotation));
    state.blend_linear = vec3_scale(vec3_sub(target, state.shown_translation), 1.0 / t);
    state.blend_angular = vec3_scale(
        rotation_vector(quat_mul(target_rotation, quat_conjugate(state.shown_rotation))),
        1.0 / t,
    );
    state.follow_linear = linear;
    state.follow_acceleration = acceleration;
    state.follow_angular = angular;
    state.since = 0.0;
    state.previous = Some((
        MotionCorrection {
            translation: correction.translation,
            rotation_quat_xyzw: rotation,
            linear: Some(linear),
            acceleration: Some(acceleration),
            angular: Some(angular),
        },
        now,
    ));
    error
}

/// Step 3: move the shown pose along the steering for the rest of T, then
/// keep going with the last correction's motion, easing to a stop once no
/// correction has come for `settle` seconds.
fn integrate(state: &mut MotionBlendState, over: f32, settle: f32, dt: f32) {
    let t = over.max(1.0e-3);
    let mut rest = dt;
    if state.since < t {
        let step = rest.min(t - state.since);
        state.shown_translation =
            vec3_add(state.shown_translation, vec3_scale(state.blend_linear, step));
        state.shown_rotation = turn(state.shown_rotation, state.blend_angular, step);
        state.since += step;
        rest -= step;
    }
    if rest <= 0.0 {
        return;
    }
    let fade = 1.0 - smoothstep(settle, settle + t, state.since);
    if fade > 0.0 {
        let mut linear = vec3_add(
            state.follow_linear,
            vec3_scale(state.follow_acceleration, state.since),
        );
        // Decelerating to a stop ends at the stop, never turning back.
        if vec3_dot(linear, state.follow_linear) < 0.0 {
            linear = [0.0; 3];
        }
        state.shown_translation =
            vec3_add(state.shown_translation, vec3_scale(linear, fade * rest));
        state.shown_rotation = turn(state.shown_rotation, state.follow_angular, fade * rest);
    }
    state.since = (state.since + rest).min(SETTLED);
}

fn turn(rotation: [f32; 4], angular: [f32; 3], seconds: f32) -> [f32; 4] {
    quat_normalize(quat_mul(
        rotation_from_vector(vec3_scale(angular, seconds)),
        rotation,
    ))
}

/// The shortest turn a quaternion makes, as axis times angle.
fn rotation_vector(q: [f32; 4]) -> [f32; 3] {
    let q = if q[3] < 0.0 {
        [-q[0], -q[1], -q[2], -q[3]]
    } else {
        q
    };
    let (axis, angle) = quat_to_axis_angle(q);
    vec3_scale(axis, angle)
}

fn rotation_from_vector(v: [f32; 3]) -> [f32; 4] {
    let angle = vec3_len(v);
    if angle < 1.0e-9 {
        [0.0, 0.0, 0.0, 1.0]
    } else {
        quat_from_axis_angle(v, angle)
    }
}

/// Compared with where the target is, not with the last write, so it is put
/// back when its parent moves under it.
fn in_place(pose: RigidFrame, shown: RigidFrame) -> bool {
    let sign = if quat_dot(pose.1, shown.1) < 0.0 { -1.0 } else { 1.0 };
    vec3_len(vec3_sub(pose.0, shown.0)) <= IN_PLACE_METRES
        && (0..4).all(|i| (pose.1[i] - sign * shown.1[i]).abs() <= IN_PLACE_ROTATION)
}

fn quat_dot(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1.0e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
#[path = "multiplayer_blending_system_tests.rs"]
mod tests;
