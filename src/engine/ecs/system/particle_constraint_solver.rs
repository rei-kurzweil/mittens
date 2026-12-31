//! Position-based particle solver for ragdolls (docs/draft/particle-ragdolls.md).
//!
//! World-space particles under gravity, solved with XPBD distance constraints,
//! rigid clusters (shape matching), joint limits measured against a cluster's
//! orientation and a floor plane. Indexed arrays only: nothing here knows
//! about rigs, glTF or components. Steps are fixed; the caller accumulates
//! frame time.
use crate::utils::math::{
    quat_from_axis_angle, quat_mul, quat_normalize, quat_rotate_vec3, vec3_add, vec3_cross,
    vec3_dot, vec3_len, vec3_scale, vec3_sub,
};

const EPSILON: f32 = 1e-6;
/// Iterations of the cluster rotation fit, warm-started from the last one.
const ROTATION_FIT_ITERATIONS: usize = 4;

#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub position: [f32; 3],
    /// Position at the start of the step; velocity is the difference.
    pub previous: [f32; 3],
    /// Zero pins the particle.
    pub inverse_mass: f32,
    pub radius: f32,
}

impl Particle {
    pub fn new(position: [f32; 3], mass: f32, radius: f32) -> Self {
        Self {
            position,
            previous: position,
            inverse_mass: if mass > 0.0 { mass.recip() } else { 0.0 },
            radius,
        }
    }
}

/// Keeps two particles `rest` apart. Zero compliance is rigid.
#[derive(Debug, Clone, Copy)]
pub struct DistanceConstraint {
    pub a: usize,
    pub b: usize,
    pub rest: f32,
    pub compliance: f32,
}

/// Particles that move as one rigid body, matched to their rest shape each
/// iteration. `rotation` is the best fit from the rest shape to now.
#[derive(Debug, Clone)]
pub struct RigidCluster {
    pub members: Vec<usize>,
    rest_offsets: Vec<[f32; 3]>,
    rest_center: [f32; 3],
    pub rotation: [f32; 4],
}

impl RigidCluster {
    /// The members' current positions are their rest shape.
    pub fn new(particles: &[Particle], members: Vec<usize>) -> Self {
        let rest_center = mass_center(particles, &members);
        let rest_offsets = members
            .iter()
            .map(|&i| vec3_sub(particles[i].position, rest_center))
            .collect();
        Self {
            members,
            rest_offsets,
            rest_center,
            rotation: [0.0, 0.0, 0.0, 1.0],
        }
    }

    pub fn rest_center(&self) -> [f32; 3] {
        self.rest_center
    }

    /// Where a rest-frame point is now: `center + rotation * (rest - rest_center)`.
    pub fn transform_point(&self, center: [f32; 3], rest: [f32; 3]) -> [f32; 3] {
        vec3_add(center, quat_rotate_vec3(self.rotation, vec3_sub(rest, self.rest_center)))
    }
}

/// Keeps `end` behind the line `root`→`joint`, a hinge such as a knee:
/// `forward` (in the cluster's rest frame) is the side it may not bend to,
/// and `max_side` is the sine of how far it may leave the bending plane.
/// With `hinge` (the joint's axis, same frame) that side is instead
/// `hinge` × `root`→`joint`, which turns with the upper segment: a fixed
/// `forward` changes sides once a thigh is raised past it.
#[derive(Debug, Clone, Copy)]
pub struct BendLimit {
    pub root: usize,
    pub joint: usize,
    pub end: usize,
    pub cluster: usize,
    pub forward: [f32; 3],
    pub hinge: Option<[f32; 3]>,
    pub max_side: f32,
}

/// Keeps the direction `root`→`end` at `min_dot` or more along `axis` (in
/// the cluster's rest frame), e.g. how far a thigh may swing behind the hips.
#[derive(Debug, Clone, Copy)]
pub struct DirectionLimit {
    pub root: usize,
    pub end: usize,
    pub cluster: usize,
    pub axis: [f32; 3],
    pub min_dot: f32,
}

/// Keeps two particles at least `min` apart, e.g. a wrist from its shoulder
/// so an elbow cannot fold flat.
#[derive(Debug, Clone, Copy)]
pub struct MinDistance {
    pub a: usize,
    pub b: usize,
    pub min: f32,
}

/// Pulls `particle` toward a world point, e.g. a hand holding it. The pull
/// per iteration is `w / (w + compliance / dt²)` of the gap, so heavier
/// particles follow more slowly; zero compliance pins it there. A held
/// particle moves at most `max_speed` (m/s), checked at the end of each step,
/// so a slow hand is followed closely and a fast one can't fling the body.
#[derive(Debug, Clone, Copy)]
pub struct Attachment {
    pub particle: usize,
    pub target: [f32; 3],
    pub compliance: f32,
    pub max_speed: f32,
}

#[derive(Debug, Clone)]
pub struct ParticleConstraintSolver {
    pub particles: Vec<Particle>,
    pub distances: Vec<DistanceConstraint>,
    pub clusters: Vec<RigidCluster>,
    pub bend_limits: Vec<BendLimit>,
    pub direction_limits: Vec<DirectionLimit>,
    pub min_distances: Vec<MinDistance>,
    pub attachments: Vec<Attachment>,
    pub gravity: [f32; 3],
    pub floor: Option<f32>,
    pub friction: f32,
    pub damping: f32,
    /// The fastest (m/s) any particle carries on into the next step. Limits
    /// correct positions, and a large correction would otherwise come back as
    /// a kick.
    pub max_speed: f32,
    pub iterations: usize,
    lambdas: Vec<f32>,
}

impl Default for ParticleConstraintSolver {
    fn default() -> Self {
        Self {
            particles: Vec::new(),
            distances: Vec::new(),
            clusters: Vec::new(),
            bend_limits: Vec::new(),
            direction_limits: Vec::new(),
            min_distances: Vec::new(),
            attachments: Vec::new(),
            gravity: [0.0, -9.81, 0.0],
            floor: None,
            friction: 0.6,
            damping: 0.1,
            max_speed: f32::INFINITY,
            iterations: 4,
            lambdas: Vec::new(),
        }
    }
}

impl ParticleConstraintSolver {
    /// Adds a particle; returns its index.
    pub fn add_particle(&mut self, particle: Particle) -> usize {
        self.particles.push(particle);
        self.particles.len() - 1
    }

    /// Adds a rigid distance at the particles' current separation.
    pub fn add_distance(&mut self, a: usize, b: usize) {
        let rest = vec3_len(vec3_sub(self.particles[b].position, self.particles[a].position));
        self.distances.push(DistanceConstraint {
            a,
            b,
            rest,
            compliance: 0.0,
        });
    }

    /// Adds a rigid cluster in the members' current shape; returns its index.
    pub fn add_cluster(&mut self, members: Vec<usize>) -> usize {
        self.clusters.push(RigidCluster::new(&self.particles, members));
        self.clusters.len() - 1
    }

    /// Every particle moves at `velocity` from now on.
    pub fn set_velocity(&mut self, velocity: [f32; 3], dt: f32) {
        for p in &mut self.particles {
            p.previous = vec3_sub(p.position, vec3_scale(velocity, dt));
        }
    }

    /// Adds `delta_velocity` around `point`, fading to nothing at `radius`.
    pub fn push(&mut self, point: [f32; 3], delta_velocity: [f32; 3], radius: f32, dt: f32) {
        let radius = radius.max(EPSILON);
        for p in &mut self.particles {
            if p.inverse_mass == 0.0 {
                continue;
            }
            let weight = (1.0 - vec3_len(vec3_sub(p.position, point)) / radius).max(0.0);
            p.previous = vec3_sub(p.previous, vec3_scale(delta_velocity, weight * dt));
        }
    }

    pub fn velocity(&self, index: usize, dt: f32) -> [f32; 3] {
        let p = &self.particles[index];
        vec3_scale(vec3_sub(p.position, p.previous), dt.max(EPSILON).recip())
    }

    /// Mass-weighted mean velocity of the free particles.
    pub fn mean_velocity(&self, dt: f32) -> [f32; 3] {
        let mut sum = [0.0; 3];
        let mut mass = 0.0;
        for (i, p) in self.particles.iter().enumerate() {
            if p.inverse_mass > 0.0 {
                let m = p.inverse_mass.recip();
                sum = vec3_add(sum, vec3_scale(self.velocity(i, dt), m));
                mass += m;
            }
        }
        if mass > 0.0 { vec3_scale(sum, mass.recip()) } else { [0.0; 3] }
    }

    pub fn cluster_center(&self, cluster: usize) -> [f32; 3] {
        mass_center(&self.particles, &self.clusters[cluster].members)
    }

    /// One fixed step of `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        if !(dt > 0.0) {
            return;
        }
        let keep = (1.0 - self.damping * dt).clamp(0.0, 1.0);
        let fall = vec3_scale(self.gravity, dt * dt);
        for p in &mut self.particles {
            if p.inverse_mass == 0.0 {
                p.previous = p.position;
                continue;
            }
            let moved = vec3_scale(vec3_sub(p.position, p.previous), keep);
            p.previous = p.position;
            p.position = vec3_add(vec3_add(p.position, moved), fall);
        }
        self.lambdas.clear();
        self.lambdas.resize(self.distances.len(), 0.0);
        for _ in 0..self.iterations {
            self.solve_distances(dt);
            self.solve_clusters();
            self.solve_attachments(dt);
            self.solve_limits();
            self.solve_floor();
        }
        self.limit_attached_speed(dt);
        self.apply_friction();
        self.limit_speed(dt);
    }

    fn solve_distances(&mut self, dt: f32) {
        let alpha_scale = (dt * dt).recip();
        for (constraint, lambda) in self.distances.iter().zip(&mut self.lambdas) {
            let (pa, pb) = (self.particles[constraint.a], self.particles[constraint.b]);
            let w = pa.inverse_mass + pb.inverse_mass;
            let d = vec3_sub(pb.position, pa.position);
            let length = vec3_len(d);
            if w == 0.0 || length < EPSILON {
                continue;
            }
            let alpha = constraint.compliance * alpha_scale;
            let delta = (-(length - constraint.rest) - alpha * *lambda) / (w + alpha);
            *lambda += delta;
            let n = vec3_scale(d, length.recip());
            let a = &mut self.particles[constraint.a];
            a.position = vec3_sub(a.position, vec3_scale(n, delta * pa.inverse_mass));
            let b = &mut self.particles[constraint.b];
            b.position = vec3_add(b.position, vec3_scale(n, delta * pb.inverse_mass));
        }
    }

    fn solve_attachments(&mut self, dt: f32) {
        let alpha_scale = (dt * dt).recip();
        for attachment in &self.attachments {
            let Some(p) = self.particles.get_mut(attachment.particle) else {
                continue;
            };
            let w = p.inverse_mass;
            if w == 0.0 {
                continue;
            }
            let pull = w / (w + attachment.compliance * alpha_scale);
            p.position = vec3_add(p.position, vec3_scale(vec3_sub(attachment.target, p.position), pull));
        }
    }

    /// Held particles' speed limit (Attachment::max_speed), after the
    /// iterations so momentum can't carry them past it.
    fn limit_attached_speed(&mut self, dt: f32) {
        for attachment in &self.attachments {
            let Some(p) = self.particles.get_mut(attachment.particle) else {
                continue;
            };
            if p.inverse_mass == 0.0 {
                continue;
            }
            let moved = vec3_sub(p.position, p.previous);
            let length = vec3_len(moved);
            let limit = attachment.max_speed * dt;
            if length > limit && length > EPSILON {
                p.position = vec3_add(p.previous, vec3_scale(moved, limit / length));
            }
        }
    }

    /// Trims velocity to max_speed, leaving positions where the constraints
    /// put them.
    fn limit_speed(&mut self, dt: f32) {
        if !self.max_speed.is_finite() {
            return;
        }
        let limit = self.max_speed * dt;
        for p in &mut self.particles {
            let moved = vec3_sub(p.position, p.previous);
            let length = vec3_len(moved);
            if length > limit && length > EPSILON {
                p.previous = vec3_sub(p.position, vec3_scale(moved, limit / length));
            }
        }
    }

    fn solve_clusters(&mut self) {
        for cluster in &mut self.clusters {
            let center = mass_center(&self.particles, &cluster.members);
            // A = sum m (p - c) r^T, as columns.
            let mut columns = [[0.0f32; 3]; 3];
            for (&i, rest) in cluster.members.iter().zip(&cluster.rest_offsets) {
                let p = &self.particles[i];
                let m = particle_mass(p);
                let offset = vec3_scale(vec3_sub(p.position, center), m);
                for (column, &r) in columns.iter_mut().zip(rest) {
                    *column = vec3_add(*column, vec3_scale(offset, r));
                }
            }
            cluster.rotation = fit_rotation(columns, cluster.rotation);
            for (&i, &rest) in cluster.members.iter().zip(&cluster.rest_offsets) {
                if self.particles[i].inverse_mass > 0.0 {
                    self.particles[i].position =
                        vec3_add(center, quat_rotate_vec3(cluster.rotation, rest));
                }
            }
        }
    }

    fn solve_limits(&mut self) {
        for index in 0..self.bend_limits.len() {
            let limit = self.bend_limits[index];
            let rotation = self.clusters[limit.cluster].rotation;
            let root = self.particles[limit.root].position;
            let joint = self.particles[limit.joint].position;
            let end = self.particles[limit.end].position;
            let Some(along) = normalized(vec3_sub(joint, root)) else {
                continue;
            };
            let forward = match limit.hinge {
                Some(hinge) => vec3_cross(quat_rotate_vec3(rotation, hinge), along),
                None => quat_rotate_vec3(rotation, limit.forward),
            };
            let Some(forward) =
                normalized(vec3_sub(forward, vec3_scale(along, vec3_dot(forward, along))))
            else {
                continue;
            };
            let side = vec3_cross(along, forward);
            let segment = vec3_sub(end, joint);
            let mut correction = [0.0; 3];
            let ahead = vec3_dot(segment, forward);
            if ahead > 0.0 {
                correction = vec3_scale(forward, -ahead);
            }
            // Out of the plane by at most max_side of the corrected length:
            // lateral <= tan * (the rest of it).
            let lateral = vec3_dot(segment, side);
            let in_plane = vec3_len(vec3_sub(vec3_add(segment, correction), vec3_scale(side, lateral)));
            let max_side = limit.max_side.clamp(0.0, 0.999);
            let max_lateral = max_side / (1.0 - max_side * max_side).sqrt() * in_plane;
            if lateral.abs() > max_lateral {
                let excess = lateral - max_lateral.copysign(lateral);
                correction = vec3_sub(correction, vec3_scale(side, excess));
            }
            self.separate(limit.joint, limit.end, correction);
        }
        for index in 0..self.direction_limits.len() {
            let limit = self.direction_limits[index];
            let rotation = self.clusters[limit.cluster].rotation;
            let root = self.particles[limit.root].position;
            let end = self.particles[limit.end].position;
            let segment = vec3_sub(end, root);
            let length = vec3_len(segment);
            if length < EPSILON {
                continue;
            }
            let axis = quat_rotate_vec3(rotation, limit.axis);
            let direction = vec3_scale(segment, length.recip());
            let dot = vec3_dot(direction, axis);
            if dot >= limit.min_dot {
                continue;
            }
            // Turn toward the axis until the dot is min_dot, keeping the
            // direction's bearing around it.
            let Some(across) = normalized(vec3_sub(direction, vec3_scale(axis, dot))) else {
                continue;
            };
            let min_dot = limit.min_dot.clamp(-1.0, 1.0);
            let allowed = vec3_add(
                vec3_scale(axis, min_dot),
                vec3_scale(across, (1.0 - min_dot * min_dot).sqrt()),
            );
            let correction = vec3_sub(vec3_scale(allowed, length), segment);
            self.separate(limit.root, limit.end, correction);
        }
        for index in 0..self.min_distances.len() {
            let limit = self.min_distances[index];
            let a = self.particles[limit.a].position;
            let b = self.particles[limit.b].position;
            let d = vec3_sub(b, a);
            let length = vec3_len(d);
            if length >= limit.min || length < EPSILON {
                continue;
            }
            let correction = vec3_scale(d, (limit.min - length) / length);
            self.separate(limit.a, limit.b, correction);
        }
    }

    /// Moves `b` by `correction` relative to `a`, shared by inverse mass.
    fn separate(&mut self, a: usize, b: usize, correction: [f32; 3]) {
        let wa = self.particles[a].inverse_mass;
        let wb = self.particles[b].inverse_mass;
        let w = wa + wb;
        if w == 0.0 {
            return;
        }
        let pa = &mut self.particles[a];
        pa.position = vec3_sub(pa.position, vec3_scale(correction, wa / w));
        let pb = &mut self.particles[b];
        pb.position = vec3_add(pb.position, vec3_scale(correction, wb / w));
    }

    fn solve_floor(&mut self) {
        let Some(floor) = self.floor else { return };
        for p in &mut self.particles {
            p.position[1] = p.position[1].max(floor + p.radius);
        }
    }

    /// Resting particles lose part of their sliding each step.
    fn apply_friction(&mut self) {
        let Some(floor) = self.floor else { return };
        let keep = 1.0 - self.friction.clamp(0.0, 1.0);
        for p in &mut self.particles {
            if p.position[1] <= floor + p.radius + 1e-3 {
                p.position[0] = p.previous[0] + (p.position[0] - p.previous[0]) * keep;
                p.position[2] = p.previous[2] + (p.position[2] - p.previous[2]) * keep;
            }
        }
    }
}

fn particle_mass(p: &Particle) -> f32 {
    // Pinned members dominate the fit.
    if p.inverse_mass > 0.0 { p.inverse_mass.recip() } else { 1e6 }
}

fn mass_center(particles: &[Particle], members: &[usize]) -> [f32; 3] {
    let mut sum = [0.0; 3];
    let mut mass = 0.0;
    for &i in members {
        let m = particle_mass(&particles[i]);
        sum = vec3_add(sum, vec3_scale(particles[i].position, m));
        mass += m;
    }
    if mass > 0.0 { vec3_scale(sum, mass.recip()) } else { sum }
}

fn normalized(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = vec3_len(v);
    (length > EPSILON).then(|| vec3_scale(v, length.recip()))
}

/// The rotation part of `columns` (a 3x3 matrix by columns), iterating from
/// `guess` (Müller et al. 2016, "A Robust Method to Extract the Rotational
/// Part of Deformations"). Never reflects, unlike a polar decomposition.
fn fit_rotation(columns: [[f32; 3]; 3], guess: [f32; 4]) -> [f32; 4] {
    let mut q = guess;
    for _ in 0..ROTATION_FIT_ITERATIONS {
        let mut torque = [0.0; 3];
        let mut alignment = 0.0;
        for (axis, column) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
            .into_iter()
            .zip(columns)
        {
            let r = quat_rotate_vec3(q, axis);
            torque = vec3_add(torque, vec3_cross(r, column));
            alignment += vec3_dot(r, column);
        }
        let omega = vec3_scale(torque, (alignment.abs() + 1e-9).recip());
        let angle = vec3_len(omega);
        if angle < 1e-9 {
            break;
        }
        q = quat_normalize(quat_mul(quat_from_axis_angle(omega, angle), q));
    }
    q
}

#[cfg(test)]
#[path = "particle_constraint_solver_tests.rs"]
mod tests;
