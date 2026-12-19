use super::{Mat4, STEP, Simulation};
use crate::engine::ecs::{World, component::DamageComponent, system::TransformSystem};
use crate::utils::math::{
    mat_to_quat, mat4_inverse, mat4_mul, mat4_mul_vec4, quat_conjugate, quat_mul, quat_rotate_vec3,
    vec3_len, vec3_normalize, vec3_scale, vec3_sub,
};
use std::collections::VecDeque;

// Damage can arrive before the death timer attaches the ragdoll. Keep a
// short history so the new body can still receive the impact that killed it.
const DEATH_WINDOW: f32 = 0.5;
const BULLET_REACH: f32 = 0.22;
const BLAST_LIFT: f32 = 0.5;

#[derive(Debug, Default)]
pub(super) struct History {
    now: f32,
    sequence: u64,
    recent: VecDeque<(u64, f32, DamageComponent)>,
}

impl History {
    pub(super) fn record(&mut self, impacts: &[DamageComponent]) {
        for &impact in impacts {
            if impact.ragdoll_push.is_some() || impact.blast.is_some() {
                self.sequence += 1;
                self.recent.push_back((self.sequence, self.now, impact));
            }
        }
    }

    pub(super) fn advance(&mut self, dt: f32) {
        if dt.is_finite() && dt > 0.0 {
            self.now += dt;
        }
        while self
            .recent
            .front()
            .is_some_and(|&(_, time, _)| self.now - time > DEATH_WINDOW)
        {
            self.recent.pop_front();
        }
    }

    pub(super) fn apply(&self, world: &World, simulation: &mut Simulation, seen: &mut u64) -> bool {
        if *seen == self.sequence {
            return false;
        }
        let carried = simulation
            .frozen
            .then(|| carried_motion(world, simulation))
            .flatten();
        let rotation = carried.map(mat_to_quat);
        let inverse_rotation = rotation.map(quat_conjugate);
        let mut hit = false;
        for &(_, _, impact) in self
            .recent
            .iter()
            .filter(|(sequence, _, _)| *sequence > *seen)
        {
            for particle in &mut simulation.solver.particles {
                if particle.inverse_mass <= 0.0 {
                    continue;
                }
                let position =
                    carried.map_or(particle.position, |matrix| point(matrix, particle.position));
                let Some(delta) = velocity_change(impact, position, particle.radius) else {
                    continue;
                };
                // Keep history in the stored frame until all impacts are applied.
                let local_delta =
                    inverse_rotation.map_or(delta, |inverse| quat_rotate_vec3(inverse, delta));
                particle.previous = vec3_sub(particle.previous, vec3_scale(local_delta, STEP));
                hit = true;
            }
        }
        *seen = self.sequence;
        if let (true, Some(matrix)) = (hit, carried) {
            move_body(simulation, matrix);
        }
        hit
    }
}

/// For a frozen body about to wake without an impact (a hand grabbing it):
/// carries the stored particles to where the avatar's root has since moved
/// the frozen pose.
pub(super) fn carry(world: &World, simulation: &mut Simulation) {
    if let Some(matrix) = carried_motion(world, simulation) {
        move_body(simulation, matrix);
    }
}

fn move_body(simulation: &mut Simulation, matrix: Mat4) {
    let rotation = mat_to_quat(matrix);
    for particle in &mut simulation.solver.particles {
        particle.position = point(matrix, particle.position);
        particle.previous = point(matrix, particle.previous);
    }
    for cluster in &mut simulation.solver.clusters {
        cluster.rotation = quat_mul(rotation, cluster.rotation);
    }
    for limb in &mut simulation.limbs {
        limb.normal = quat_rotate_vec3(rotation, limb.normal);
    }
}

fn carried_motion(world: &World, simulation: &Simulation) -> Option<Mat4> {
    let carrier = simulation.carrier.as_ref()?;
    let now = TransformSystem::transform_world(world, carrier.id)?;
    Some(mat4_mul(now, mat4_inverse(carrier.world?)?))
}

fn point(matrix: Mat4, p: [f32; 3]) -> [f32; 3] {
    let [x, y, z, _] = mat4_mul_vec4(matrix, [p[0], p[1], p[2], 1.0]);
    [x, y, z]
}

fn velocity_change(impact: DamageComponent, position: [f32; 3], radius: f32) -> Option<[f32; 3]> {
    let offset = vec3_sub(position, impact.position);
    let distance = vec3_len(offset);
    if let Some(blast) = impact.blast {
        let speed = blast.speed * blast.falloff(distance);
        if speed > 0.0 {
            let away = if distance > 1e-4 {
                vec3_scale(offset, distance.recip())
            } else {
                [0.0, 1.0, 0.0]
            };
            let direction = vec3_normalize([away[0], away[1] + BLAST_LIFT, away[2]]);
            return Some(vec3_scale(direction, speed));
        }
    }
    let delta = impact.ragdoll_push?;
    let weight = (1.0 - (distance - radius).max(0.0) / BULLET_REACH).max(0.0);
    (weight > 0.0 && delta != [0.0; 3]).then(|| vec3_scale(delta, weight))
}
