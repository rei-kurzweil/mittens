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
use crate::engine::ecs::system::{TransformOperatorSystem, TransformSystem};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::transform::{TransformSpace, TransformTrs};
use crate::utils::math::{
    quat_conjugate, quat_from_axis_angle, quat_mul, quat_normalize, quat_to_axis_angle,
    vec3_add, vec3_dot, vec3_len, vec3_lerp, vec3_scale, vec3_sub,
};

/// A target that moved further than this since the blend wrote it has
/// another writer.
const WRITER_TOLERANCE_METRES: f32 = 1.0e-3;
const WRITER_TOLERANCE_DOT: f32 = 1.0 - 1.0e-6;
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
    /// Seconds of blending passes, to time corrections.
    now: f64,
    foreign_writer_reports: u32,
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
            let Some(pose) = read_pose(world, target, space) else {
                continue;
            };
            let Some(probe) = world.get_component_by_id_as_mut::<MotionProbeComponent>(id) else {
                continue;
            };
            if probe.target != Some(target) {
                probe.target = Some(target);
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
        if self.blends.is_empty() {
            return;
        }
        let dt = dt.max(0.0);
        for index in 0..self.blends.len() {
            let id = self.blends[index];
            let Some(blend) = world.get_component_by_id_as::<MotionBlendComponent>(id) else {
                continue;
            };
            if !blend.enabled {
                continue;
            }
            let space = blend.space;
            let Some(target) = resolve_target(world, id) else {
                continue;
            };
            let Some(pose) = read_pose(world, target, space) else {
                continue;
            };
            let rotation = quat_normalize(pose.rotation_quat_xyzw);
            let Some(blend) = world.get_component_by_id_as_mut::<MotionBlendComponent>(id) else {
                continue;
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
            if let Some((translation, rotation)) = blend.pending_snap.take() {
                *state = resting_state(translation, quat_normalize(rotation));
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
            state.written = Some((state.shown_translation, state.shown_rotation));
            let value = TransformTrs::new(state.shown_translation, state.shown_rotation, pose.scale);
            let local = match space {
                MotionSpace::Local => value,
                MotionSpace::World => {
                    let mut local = match TransformSystem::world_to_local_trs(
                        world, operators, target, value,
                    ) {
                        Ok(local) => local,
                        Err(error) => {
                            eprintln!("[MotionBlend] {id:?}: can't move {target:?}: {error}");
                            continue;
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
}

/// The transform a blend or probe works on: its parent.
fn resolve_target(world: &World, id: ComponentId) -> Option<ComponentId> {
    let parent = world.parent_of(id)?;
    world.get_component_by_id_as::<TransformComponent>(parent)?;
    Some(parent)
}

fn read_pose(world: &World, target: ComponentId, space: MotionSpace) -> Option<TransformTrs> {
    match space {
        MotionSpace::World => TransformSystem::world_trs(world, target).ok(),
        MotionSpace::Local => world
            .get_component_by_id_as::<TransformComponent>(target)
            .map(TransformComponent::trs),
    }
}

fn resting_state(translation: [f32; 3], rotation: [f32; 4]) -> MotionBlendState {
    MotionBlendState {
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
