//! Particle ragdolls for humanoid avatars (docs/draft/particle-ragdolls.md).
//!
//! A RagdollComponent under an AvatarControl binds that avatar's mapped
//! bones into a ParticleConstraintSolver body: one rigid torso (hips, chest,
//! neck, head and the shoulder and hip joints) and two-segment arms and legs,
//! with hinge limits on the knees and elbows, swing limits on the hips and a
//! floor plane. The head turns and tilts from the torso only so far. Hands,
//! feet, fingers and the spine's inner bones keep their local pose.
//!
//! Each frame, after the primary pose and before secondary motion, it steps
//! the body at a fixed rate and writes the skeleton: the hips' world pose, the
//! limbs' rotations, and (when AvatarControl has spliced the head under its
//! head target) the head target, which carries the rest of the body. Once it
//! has stopped moving, or after `max_seconds`, the pose freezes where it lies
//! and the avatar's root moves under the body, so the root's velocity can carry
//! it on. A grab or an impact wakes it. Removing the component puts the bones it wrote back (a frame later); the head target
//! and root are the script's to put back, as it already does for lie_down.
mod capsule_handoff;
mod head_limit;
mod impacts;
mod stillness;

use std::collections::HashMap;

use super::particle_constraint_solver::{
    Attachment, BendLimit, DirectionLimit, MinDistance, ParticleConstraintSolver, Particle,
};
use crate::engine::ecs::component::{
    AvatarControlComponent, HumanoidSlot, RagdollComponent, TransformComponent,
};
use crate::engine::ecs::system::avatar_control_system::avatar_model_gltf;
use crate::engine::ecs::system::{HumanoidBoneMapSystem, TransformSystem};
use crate::engine::ecs::{ComponentId, World};
use crate::utils::math::{
    mat4_identity, mat4_inverse, mat4_mul, mat_to_quat, quat_conjugate, quat_mul,
    quat_rotate_vec3, vec3_add, vec3_cross, vec3_dot, vec3_len, vec3_lerp, vec3_scale, vec3_sub,
};

type Mat4 = [[f32; 4]; 4];

const STEP: f32 = 1.0 / 120.0;
const MAX_STEPS_PER_FRAME: f32 = 4.0;
const ITERATIONS: usize = 4;
/// Pushes fade out over this fraction of the body's height.
const PUSH_REACH: f32 = 0.35;
/// How strongly a limb's bend plane holds its last direction while the limb
/// is nearly straight (against the sine of the bend).
const BEND_PLANE_HOLD: f32 = 0.1;
/// A holding hand's pull (Attachment compliance): a wrist follows within a
/// step or two, the hips over several, so the body feels heavy.
const GRAB_COMPLIANCE: f32 = 2e-5;
/// The fastest a held part is dragged toward the hand (m/s): a slow hand is
/// followed one to one, a fast yank about half as fast as the hand moved.
const GRAB_MAX_SPEED: f32 = 3.0;
/// Extra damping (per second) and the fastest any part may move (m/s) while
/// a hand holds the body. The joint limits add energy when a hand works the
/// body against them, and off the floor no friction takes it out again.
const HELD_DAMPING: f32 = 2.0;
const HELD_MAX_SPEED: f32 = 6.0;

// Particles. The torso cluster is HIPS..=R_HIP.
const HIPS: usize = 0;
const CHEST: usize = 1;
const NECK: usize = 2;
const HEAD: usize = 3;
const HEAD_TOP: usize = 4;
const L_SHOULDER: usize = 5;
const R_SHOULDER: usize = 6;
const L_HIP: usize = 7;
const R_HIP: usize = 8;
const L_ELBOW: usize = 9;
const L_WRIST: usize = 10;
const R_ELBOW: usize = 11;
const R_WRIST: usize = 12;
const L_KNEE: usize = 13;
const L_ANKLE: usize = 14;
const R_KNEE: usize = 15;
const R_ANKLE: usize = 16;

/// Mass share and radius (as a fraction of the body's height) per particle.
const PARTICLES: [(f32, f32); 17] = [
    (0.14, 0.09),  // hips
    (0.16, 0.09),  // chest
    (0.03, 0.05),  // neck
    (0.05, 0.06),  // head (its base)
    (0.03, 0.07),  // top of the head
    (0.04, 0.05),  // left shoulder
    (0.04, 0.05),  // right shoulder
    (0.06, 0.06),  // left hip
    (0.06, 0.06),  // right hip
    (0.03, 0.035), // left elbow
    (0.02, 0.03),  // left wrist
    (0.03, 0.035), // right elbow
    (0.02, 0.03),  // right wrist
    (0.09, 0.045), // left knee
    (0.05, 0.035), // left ankle
    (0.09, 0.045), // right knee
    (0.05, 0.035), // right ankle
];
/// Total mass in kg. Only ratios matter while nothing else pushes back.
const BODY_MASS: f32 = 60.0;
/// The top of the head, above the head bone, as a fraction of height.
const HEAD_TOP_OFFSET: f32 = 0.11;
/// Tightest elbow and knee folds, in radians between the two segments.
const ELBOW_MIN_ANGLE: f32 = 0.6;
const KNEE_MIN_ANGLE: f32 = 0.5;
/// How far a thigh may swing out to its side: the sine of 40 degrees.
const THIGH_MAX_SPREAD: f32 = 0.643;

#[derive(Debug, Default)]
pub struct RagdollSystem {
    bodies: HashMap<ComponentId, Body>,
    impacts: impacts::History,
}

#[derive(Debug)]
struct Body {
    status: Status,
    /// The bones' local transforms as they were before.
    saved: Vec<(ComponentId, [f32; 3], [f32; 4])>,
    capsule: Option<capsule_handoff::SavedHeight>,
    last_impact: u64,
}

#[derive(Debug)]
enum Status {
    Waiting,
    Failed,
    Active(Box<Simulation>),
}

enum BindError {
    NotReady,
    Invalid(String),
}

#[derive(Debug)]
struct Simulation {
    solver: ParticleConstraintSolver,
    torso: usize,
    height: f32,
    default_floor: f32,
    accumulator: f32,
    elapsed: f32,
    stillness: stillness::Stillness,
    frozen: bool,
    hips: ComponentId,
    hips_bound: Mat4,
    carrier: Option<Carrier>,
    limbs: [Limb; 4],
}

/// The transform the spliced head hangs from (AvatarControl's head target):
/// moving it carries the head, and the body with it.
#[derive(Debug)]
struct Carrier {
    id: ComponentId,
    mount: ComponentId,
    head: ComponentId,
    head_bound: Mat4,
    head_limit: head_limit::HeadLimit,
    /// Its world matrix as last written.
    world: Option<Mat4>,
}

#[derive(Debug)]
struct Limb {
    upper: ComponentId,
    lower: ComponentId,
    root: usize,
    joint: usize,
    end: usize,
    upper_bound: Mat4,
    upper_parent_bound: Mat4,
    /// The lower bone's parent relative to the upper bone (they are usually
    /// the same bone).
    lower_parent_from_upper: Mat4,
    lower_rotation_bound: [f32; 4],
    upper_frame_bound: [[f32; 3]; 3],
    lower_frame_bound: [[f32; 3]; 3],
    /// The bend plane's normal as last solved.
    normal: [f32; 3],
}

impl RagdollSystem {
    pub(crate) fn drives_head(world: &World, head: ComponentId) -> bool {
        if world.ids_of::<RagdollComponent>().next().is_none() {
            return false;
        }
        world.children_of(head).iter().any(|&avatar| {
            world.get_component_by_id_as::<AvatarControlComponent>(avatar).is_some()
                && world.children_of(avatar).iter().any(|&id| {
                    world.get_component_by_id_as::<RagdollComponent>(id)
                        .is_some_and(|ragdoll| ragdoll.diagnostic.is_none())
                })
        })
    }

    /// Whether a ragdoll is moving this avatar's body: attached and not frozen.
    pub(crate) fn simulating(world: &World, avatar: ComponentId) -> bool {
        world.children_of(avatar).iter().any(|&id| {
            world
                .get_component_by_id_as::<RagdollComponent>(id)
                .is_some_and(|ragdoll| ragdoll.diagnostic.is_none() && !ragdoll.frozen)
        })
    }

    pub(crate) fn record_impacts(&mut self, impacts: &[crate::engine::ecs::component::DamageComponent]) {
        self.impacts.record(impacts);
    }

    /// Steps every ragdoll and writes its skeleton. Returns the transforms
    /// whose subtrees need propagating.
    pub fn tick(
        &mut self,
        world: &mut World,
        humanoid_maps: &mut HumanoidBoneMapSystem,
        dt: f32,
    ) -> Vec<ComponentId> {
        let mut dirty = Vec::new();
        self.impacts.advance(dt);
        if !self.bodies.is_empty() {
            let gone: Vec<_> = self
                .bodies
                .keys()
                .copied()
                .filter(|&id| world.get_component_by_id_as::<RagdollComponent>(id).is_none())
                .collect();
            for id in gone {
                if let Some(body) = self.bodies.remove(&id) {
                    if let Some(root) = restore(world, &body.saved) {
                        dirty.push(root);
                    }
                    if let Some(capsule) = body.capsule {
                        dirty.extend(capsule.restore(world));
                    }
                }
            }
        }
        let ids: Vec<_> = world.ids_of::<RagdollComponent>().collect();
        for id in ids {
            let body = self.bodies.entry(id).or_insert(Body {
                status: Status::Waiting,
                saved: Vec::new(),
                capsule: None,
                last_impact: 0,
            });
            if matches!(body.status, Status::Waiting) {
                match bind(world, humanoid_maps, id) {
                    Ok((simulation, saved)) => {
                        body.status = Status::Active(Box::new(simulation));
                        body.saved = saved;
                    }
                    Err(BindError::NotReady) => continue,
                    Err(BindError::Invalid(reason)) => {
                        eprintln!("[Ragdoll] {id:?} not bound: {reason}");
                        if let Some(component) =
                            world.get_component_by_id_as_mut::<RagdollComponent>(id)
                        {
                            component.diagnostic = Some(reason);
                        }
                        body.status = Status::Failed;
                        continue;
                    }
                }
            }
            let Status::Active(simulation) = &mut body.status else {
                continue;
            };
            if !simulation.frozen
                && let Some(velocity) = world
                    .get_component_by_id_as_mut::<RagdollComponent>(id)
                    .and_then(|component| component.pending_launch.take())
            {
                simulation.solver.set_velocity(velocity, STEP);
            }
            let hit = self.impacts.apply(world, simulation, &mut body.last_impact);
            let held = hold(world, id, &mut simulation.solver);
            if simulation.frozen {
                if !hit && !held {
                    continue;
                }
                // An impact has already carried the body to where it lies now.
                if !hit {
                    impacts::carry(world, simulation);
                }
                simulation.frozen = false;
                simulation.elapsed = 0.0;
                simulation.stillness.reset();
                simulation.accumulator = 0.0;
                if let Some(capsule) = body.capsule.take() {
                    dirty.extend(capsule.restore(world));
                }
            }
            let Some(freeze) = simulation.advance(world, id, dt, held) else {
                continue;
            };
            if let Some(root) = simulation.write_pose(world) {
                dirty.push(root);
            }
            let velocity = simulation.solver.mean_velocity(STEP);
            if freeze {
                if let Some((root, capsule)) = simulation.rebase_root(world, id) {
                    dirty.push(root);
                    body.capsule = capsule;
                }
                simulation.frozen = true;
            }
            if let Some(component) = world.get_component_by_id_as_mut::<RagdollComponent>(id) {
                component.velocity = velocity;
                component.frozen = freeze;
            }
        }
        dirty
    }
}

impl Simulation {
    /// Takes the component's requests and steps the body for `dt`. Returns
    /// whether it should freeze now, or None if the component is gone. A
    /// held body never freezes, and its `max_seconds` start again on release.
    fn advance(&mut self, world: &mut World, id: ComponentId, dt: f32, held: bool) -> Option<bool> {
        let component = world.get_component_by_id_as_mut::<RagdollComponent>(id)?;
        self.solver.floor = Some(component.floor.unwrap_or(self.default_floor));
        self.solver.friction = component.friction;
        self.solver.damping = component.damping + if held { HELD_DAMPING } else { 0.0 };
        self.solver.max_speed = if held { HELD_MAX_SPEED } else { f32::INFINITY };
        for (point, delta) in component.pending_pushes.drain(..) {
            self.solver.push(point, delta, self.height * PUSH_REACH, STEP);
        }
        let max_seconds = component.max_seconds;
        let freeze_requested = std::mem::take(&mut component.freeze_requested);
        if dt.is_finite() && dt > 0.0 {
            self.accumulator = (self.accumulator + dt).min(STEP * MAX_STEPS_PER_FRAME);
            self.elapsed += dt;
        }
        if let Some(carrier) = &mut self.carrier {
            carrier.head_limit.advance(dt);
        }
        if held {
            self.elapsed = 0.0;
            self.stillness.reset();
        }
        while self.accumulator >= STEP {
            self.solver.step(STEP);
            self.accumulator -= STEP;
        }
        let still = !held && self.stillness.advance(&self.solver.particles, dt);
        Some(!held && (freeze_requested || still || self.elapsed >= max_seconds))
    }

    /// Writes the solved pose. Returns the transform to propagate from.
    fn write_pose(&mut self, world: &mut World) -> Option<ComponentId> {
        let torso = &self.solver.clusters[self.torso];
        let center = self.solver.cluster_center(self.torso);
        // The torso's rigid motion since binding.
        let rigid = rigid_matrix(torso.rotation, vec3_sub(center, quat_rotate_vec3(torso.rotation, torso.rest_center())));
        let hips_world = mat4_mul(rigid, self.hips_bound);
        let mut hips_parent = TransformSystem::parent_world(world, self.hips).unwrap_or(mat4_identity());
        let root = match &mut self.carrier {
            Some(carrier) => {
                // Carrier first: its subtree, the hips' parent included, moves with it.
                let head_world = mat4_mul(rigid, carrier.head_limit.apply(carrier.head_bound));
                let head_local = local_matrix(world, carrier.head)?;
                let mount_local = local_matrix(world, carrier.mount)?;
                let carrier_world = mat4_mul(
                    mat4_mul(head_world, mat4_inverse(head_local)?),
                    mat4_inverse(mount_local)?,
                );
                let carrier_old = TransformSystem::transform_world(world, carrier.id)?;
                let carrier_parent =
                    TransformSystem::parent_world(world, carrier.id).unwrap_or(mat4_identity());
                set_local(world, carrier.id, mat4_mul(mat4_inverse(carrier_parent)?, carrier_world));
                hips_parent = mat4_mul(mat4_mul(carrier_world, mat4_inverse(carrier_old)?), hips_parent);
                carrier.world = Some(carrier_world);
                carrier.id
            }
            None => self.hips,
        };
        set_local(world, self.hips, mat4_mul(mat4_inverse(hips_parent)?, hips_world));
        for limb in &mut self.limbs {
            limb.write(world, &self.solver, rigid);
        }
        Some(root)
    }

    /// Moves the avatar's root (the carrier's parent) under the body: below
    /// the pelvis, at the body's lowest point, the body staying where it lies.
    fn rebase_root(
        &self,
        world: &mut World,
        ragdoll: ComponentId,
    ) -> Option<(ComponentId, Option<capsule_handoff::SavedHeight>)> {
        let carrier = self.carrier.as_ref()?;
        let carrier_world = carrier.world?;
        let root = parent_transform(world, carrier.id)?;
        let mut root_world = TransformSystem::transform_world(world, root)?;
        let pelvis = self.solver.particles[HIPS].position;
        let bottom = self
            .solver
            .particles
            .iter()
            .map(|p| p.position[1] - p.radius)
            .fold(f32::INFINITY, f32::min);
        root_world[3][0] = pelvis[0];
        root_world[3][1] = bottom;
        root_world[3][2] = pelvis[2];
        let root_parent = TransformSystem::parent_world(world, root).unwrap_or(mat4_identity());
        let root_local = mat4_mul(mat4_inverse(root_parent)?, root_world);
        let carrier_local = mat4_mul(mat4_inverse(root_world)?, carrier_world);
        let capsule = capsule_handoff::align_bottom(world, ragdoll, carrier, bottom);
        set_local(world, root, root_local);
        set_local(world, carrier.id, carrier_local);
        Some((root, capsule))
    }
}

impl Limb {
    fn write(&mut self, world: &mut World, solver: &ParticleConstraintSolver, rigid: Mat4) {
        let root = solver.particles[self.root].position;
        let joint = solver.particles[self.joint].position;
        let end = solver.particles[self.end].position;
        let (Some(upper_direction), Some(lower_direction)) =
            (normalized(vec3_sub(joint, root)), normalized(vec3_sub(end, joint)))
        else {
            return;
        };
        // The bend plane's normal, held through a nearly straight limb.
        let held = vec3_sub(self.normal, vec3_scale(upper_direction, vec3_dot(self.normal, upper_direction)));
        let bend = vec3_cross(upper_direction, lower_direction);
        let Some(normal) = normalized(vec3_add(vec3_scale(held, BEND_PLANE_HOLD), bend)) else {
            return;
        };
        self.normal = normal;
        let (Some(upper_frame), Some(lower_frame)) =
            (frame(upper_direction, normal), frame(lower_direction, normal))
        else {
            return;
        };
        let upper_turn = mat_to_quat(rotation_between(self.upper_frame_bound, upper_frame));
        let lower_turn = mat_to_quat(rotation_between(self.lower_frame_bound, lower_frame));
        // The upper bone's parent moved rigidly with the torso; the upper bone
        // turned about its own position, which moved with it.
        let upper_parent = mat4_mul(rigid, self.upper_parent_bound);
        let upper_position = translation(self.upper_bound);
        let upper_world = mat4_mul(
            mat4_mul(
                translation_matrix(transform_point(rigid, upper_position)),
                rotation_matrix(upper_turn),
            ),
            mat4_mul(translation_matrix(vec3_scale(upper_position, -1.0)), self.upper_bound),
        );
        let upper_rotation = mat_to_quat(upper_world);
        let lower_parent = mat4_mul(upper_world, self.lower_parent_from_upper);
        let lower_rotation = quat_mul(lower_turn, self.lower_rotation_bound);
        set_rotation(world, self.upper, quat_mul(quat_conjugate(mat_to_quat(upper_parent)), upper_rotation));
        set_rotation(world, self.lower, quat_mul(quat_conjugate(mat_to_quat(lower_parent)), lower_rotation));
    }
}

fn bind(
    world: &mut World,
    humanoid_maps: &mut HumanoidBoneMapSystem,
    id: ComponentId,
) -> Result<(Simulation, Vec<(ComponentId, [f32; 3], [f32; 4])>), BindError> {
    let avatar = world
        .parent_of(id)
        .filter(|&parent| world.get_component_by_id_as::<AvatarControlComponent>(parent).is_some())
        .ok_or_else(|| BindError::Invalid("attach Ragdoll directly under an AvatarControl".into()))?;
    let gltf = avatar_model_gltf(world, avatar).ok_or(BindError::NotReady)?;
    let report = humanoid_maps.request_report(world, gltf).ok_or(BindError::NotReady)?;
    let bone = |slot| report.target(slot).map(|target| target.component);
    let chest_bone = [HumanoidSlot::UpperChest, HumanoidSlot::Chest, HumanoidSlot::Spine]
        .into_iter()
        .find_map(bone);
    let required = [
        HumanoidSlot::Hips,
        HumanoidSlot::Neck,
        HumanoidSlot::Head,
        HumanoidSlot::LeftUpperArm,
        HumanoidSlot::LeftLowerArm,
        HumanoidSlot::LeftHand,
        HumanoidSlot::RightUpperArm,
        HumanoidSlot::RightLowerArm,
        HumanoidSlot::RightHand,
        HumanoidSlot::LeftUpperLeg,
        HumanoidSlot::LeftLowerLeg,
        HumanoidSlot::LeftFoot,
        HumanoidSlot::RightUpperLeg,
        HumanoidSlot::RightLowerLeg,
        HumanoidSlot::RightFoot,
    ];
    let missing: Vec<String> = required
        .iter()
        .filter(|&&slot| bone(slot).is_none())
        .map(|slot| format!("{slot:?}"))
        .chain(chest_bone.is_none().then(|| "Chest/Spine".to_string()))
        .collect();
    if !missing.is_empty() {
        return Err(BindError::Invalid(format!("unmapped bones: {}", missing.join(", "))));
    }
    let [hips, neck, head, l_upper_arm, l_lower_arm, l_hand, r_upper_arm, r_lower_arm, r_hand, l_upper_leg, l_lower_leg, l_foot, r_upper_leg, r_lower_leg, r_foot] =
        required.map(|slot| bone(slot).unwrap());
    let chest = chest_bone.unwrap();
    let bones = [
        hips, chest, neck, head, l_upper_arm, r_upper_arm, l_upper_leg, r_upper_leg, l_lower_arm,
        l_hand, r_lower_arm, r_hand, l_lower_leg, l_foot, r_lower_leg, r_foot,
    ];
    let mut worlds = HashMap::new();
    for bone in bones {
        let matrix = TransformSystem::transform_world(world, bone)
            .ok_or_else(|| BindError::Invalid(format!("bone {bone:?} has no transform")))?;
        worlds.insert(bone, matrix);
    }
    let at = |bone: ComponentId| translation(worlds[&bone]);

    // The body's frame: up the spine, across from left hip to right, forward.
    let up = normalized(vec3_sub(at(neck), at(hips)))
        .ok_or_else(|| BindError::Invalid("hips and neck coincide".into()))?;
    let across = vec3_sub(at(r_upper_leg), at(l_upper_leg));
    let across = normalized(vec3_sub(across, vec3_scale(up, vec3_dot(across, up))))
        .ok_or_else(|| BindError::Invalid("hip joints coincide".into()))?;
    let forward = vec3_cross(up, across);
    let feet = vec3_lerp(at(l_foot), at(r_foot), 0.5);
    let height = vec3_len(vec3_sub(at(head), feet));
    if height < 0.1 {
        return Err(BindError::Invalid(format!("body only {height:.3} m tall")));
    }
    let head_up = normalized(vec3_sub(at(head), at(neck))).unwrap_or(up);
    let positions = [
        at(hips),
        at(chest),
        at(neck),
        at(head),
        vec3_add(at(head), vec3_scale(head_up, HEAD_TOP_OFFSET * height)),
        at(l_upper_arm),
        at(r_upper_arm),
        at(l_upper_leg),
        at(r_upper_leg),
        at(l_lower_arm),
        at(l_hand),
        at(r_lower_arm),
        at(r_hand),
        at(l_lower_leg),
        at(l_foot),
        at(r_lower_leg),
        at(r_foot),
    ];

    let mut solver = ParticleConstraintSolver::default();
    solver.iterations = ITERATIONS;
    for (position, (share, radius)) in positions.into_iter().zip(PARTICLES) {
        solver.add_particle(Particle::new(position, share * BODY_MASS, radius * height));
    }
    let torso = solver.add_cluster((HIPS..=R_HIP).collect());
    let default_floor = solver
        .particles
        .iter()
        .map(|p| p.position[1] - p.radius)
        .fold(f32::INFINITY, f32::min);
    let mut limbs = Vec::with_capacity(4);
    for (upper, lower, [root, joint, end], arm, outward) in [
        (l_upper_arm, l_lower_arm, [L_SHOULDER, L_ELBOW, L_WRIST], true, vec3_scale(across, -1.0)),
        (r_upper_arm, r_lower_arm, [R_SHOULDER, R_ELBOW, R_WRIST], true, across),
        (l_upper_leg, l_lower_leg, [L_HIP, L_KNEE, L_ANKLE], false, vec3_scale(across, -1.0)),
        (r_upper_leg, r_lower_leg, [R_HIP, R_KNEE, R_ANKLE], false, across),
    ] {
        solver.add_distance(root, joint);
        solver.add_distance(joint, end);
        let upper_length = solver.distances[solver.distances.len() - 2].rest;
        let lower_length = solver.distances[solver.distances.len() - 1].rest;
        let min_angle = if arm { ELBOW_MIN_ANGLE } else { KNEE_MIN_ANGLE };
        solver.min_distances.push(MinDistance {
            a: root,
            b: end,
            min: (upper_length * upper_length + lower_length * lower_length
                - 2.0 * upper_length * lower_length * min_angle.cos())
            .max(0.0)
            .sqrt(),
        });
        if arm {
            // Elbows fold forward and inward, not back.
            solver.bend_limits.push(BendLimit {
                root,
                joint,
                end,
                cluster: torso,
                forward: vec3_scale(forward, -1.0),
                hinge: None,
                max_side: 0.7,
            });
        } else {
            // Knees fold back only; thighs swing back, inward, up
            // and outward only so far.
            solver.bend_limits.push(BendLimit {
                root,
                joint,
                end,
                cluster: torso,
                forward,
                // across × down is forward.
                hinge: Some(across),
                max_side: 0.25,
            });
            for (axis, min_dot) in [
                (forward, -0.5),
                (outward, -0.35),
                (vec3_scale(up, -1.0), -0.5),
                (vec3_scale(outward, -1.0), -THIGH_MAX_SPREAD),
            ] {
                solver.direction_limits.push(DirectionLimit {
                    root,
                    end: joint,
                    cluster: torso,
                    axis,
                    min_dot,
                });
            }
        }
        let upper_direction = normalized(vec3_sub(positions[joint], positions[root]))
            .ok_or_else(|| BindError::Invalid(format!("bone {upper:?} has no length")))?;
        let lower_direction = normalized(vec3_sub(positions[end], positions[joint]))
            .ok_or_else(|| BindError::Invalid(format!("bone {lower:?} has no length")))?;
        // A straight limb bends the way its joint does: elbows forward, knees back.
        let bent = vec3_cross(upper_direction, lower_direction);
        let natural = vec3_scale(vec3_cross(upper_direction, forward), if arm { 1.0 } else { -1.0 });
        let normal = if vec3_len(bent) > 0.2 { bent } else { natural };
        let normal = normalized(normal)
            .or_else(|| normalized(vec3_cross(upper_direction, across)))
            .ok_or_else(|| BindError::Invalid(format!("bone {upper:?} has no bend plane")))?;
        let upper_frame_bound = frame(upper_direction, normal)
            .ok_or_else(|| BindError::Invalid(format!("bone {upper:?} has no bend plane")))?;
        let lower_frame_bound = frame(lower_direction, normal)
            .ok_or_else(|| BindError::Invalid(format!("bone {lower:?} has no bend plane")))?;
        let upper_bound = worlds[&upper];
        let upper_parent_bound = TransformSystem::parent_world(world, upper).unwrap_or(mat4_identity());
        let lower_parent_bound = TransformSystem::parent_world(world, lower).unwrap_or(mat4_identity());
        limbs.push(Limb {
            upper,
            lower,
            root,
            joint,
            end,
            upper_bound,
            upper_parent_bound,
            lower_parent_from_upper: mat4_mul(
                mat4_inverse(upper_bound)
                    .ok_or_else(|| BindError::Invalid(format!("bone {upper:?} is degenerate")))?,
                lower_parent_bound,
            ),
            lower_rotation_bound: mat_to_quat(worlds[&lower]),
            upper_frame_bound,
            lower_frame_bound,
            normal,
        });
    }
    let limbs: [Limb; 4] = limbs.try_into().unwrap_or_else(|_| unreachable!());

    // AvatarControl splices the head under its head target: the body then
    // hangs from that target, and the ragdoll moves it.
    let carrier = if is_descendant(world, head, hips) {
        None
    } else {
        let mount = parent_transform(world, head)
            .ok_or_else(|| BindError::Invalid("the head has no parent".into()))?;
        let id = parent_transform(world, mount)
            .ok_or_else(|| BindError::Invalid("the head's mount has no parent".into()))?;
        if !is_descendant(world, hips, id) {
            return Err(BindError::Invalid(
                "the head hangs from a transform that doesn't carry the hips".into(),
            ));
        }
        let mount_world = TransformSystem::transform_world(world, mount)
            .ok_or_else(|| BindError::Invalid("the head's mount has no transform".into()))?;
        // The mount faces +Z with its left along +X, so match it.
        let mut body = mat4_identity();
        for (column, axis) in [vec3_scale(across, -1.0), up, forward].into_iter().enumerate() {
            body[column][..3].copy_from_slice(&axis);
        }
        Some(Carrier {
            id,
            mount,
            head,
            head_bound: worlds[&head],
            head_limit: head_limit::HeadLimit::new(mat_to_quat(body), mat_to_quat(mount_world)),
            world: None,
        })
    };
    let mut saved = Vec::new();
    for bone in [hips]
        .into_iter()
        .chain(limbs.iter().flat_map(|limb| [limb.upper, limb.lower]))
    {
        if let Some(transform) = world.get_component_by_id_as::<TransformComponent>(bone) {
            saved.push((bone, transform.transform.translation, transform.transform.rotation));
        }
    }
    Ok((
        Simulation {
            solver,
            torso,
            height,
            default_floor,
            accumulator: 0.0,
            elapsed: 0.0,
            stillness: Default::default(),
            frozen: false,
            hips,
            hips_bound: worlds[&hips],
            carrier,
            limbs,
        },
        saved,
    ))
}

/// Puts the saved local transforms back. Returns the first (the hips) to
/// propagate from.
/// Sets the solver's attachments from the hands holding the body (dropping
/// grabs whose anchor is gone). Returns whether any hand holds it.
fn hold(world: &mut World, id: ComponentId, solver: &mut ParticleConstraintSolver) -> bool {
    solver.attachments.clear();
    let grabs = match world.get_component_by_id_as::<RagdollComponent>(id) {
        Some(component) if !component.grabs.is_empty() => component.grabs.clone(),
        _ => return false,
    };
    let count = grabs.len();
    let mut kept = Vec::with_capacity(count);
    for grab in grabs {
        let Some(anchor) = TransformSystem::transform_world(world, grab.anchor) else {
            continue;
        };
        if grab.particle >= solver.particles.len() {
            continue;
        }
        solver.attachments.push(Attachment {
            particle: grab.particle,
            target: translation(anchor),
            compliance: GRAB_COMPLIANCE,
            max_speed: GRAB_MAX_SPEED,
        });
        kept.push(grab);
    }
    let held = !kept.is_empty();
    if kept.len() != count
        && let Some(component) = world.get_component_by_id_as_mut::<RagdollComponent>(id)
    {
        component.grabs = kept;
    }
    held
}

fn restore(world: &mut World, saved: &[(ComponentId, [f32; 3], [f32; 4])]) -> Option<ComponentId> {
    let mut root = None;
    for &(id, translation, rotation) in saved {
        if let Some(transform) = world.get_component_by_id_as_mut::<TransformComponent>(id) {
            transform.transform.translation = translation;
            transform.transform.rotation = rotation;
            transform.transform.recompute_model();
            root.get_or_insert(id);
        }
    }
    root
}

fn parent_transform(world: &World, id: ComponentId) -> Option<ComponentId> {
    let mut current = world.parent_of(id)?;
    loop {
        if world.get_component_by_id_as::<TransformComponent>(current).is_some() {
            return Some(current);
        }
        current = world.parent_of(current)?;
    }
}

fn is_descendant(world: &World, id: ComponentId, ancestor: ComponentId) -> bool {
    let mut current = world.parent_of(id);
    while let Some(parent) = current {
        if parent == ancestor {
            return true;
        }
        current = world.parent_of(parent);
    }
    false
}

fn local_matrix(world: &World, id: ComponentId) -> Option<Mat4> {
    world
        .get_component_by_id_as::<TransformComponent>(id)
        .map(|transform| transform.transform.model)
}

/// Sets a local translation and rotation from a matrix, keeping the scale.
fn set_local(world: &mut World, id: ComponentId, local: Mat4) {
    if let Some(transform) = world.get_component_by_id_as_mut::<TransformComponent>(id) {
        transform.transform.translation = translation(local);
        transform.transform.rotation = mat_to_quat(local);
        transform.transform.recompute_model();
    }
}

fn set_rotation(world: &mut World, id: ComponentId, rotation: [f32; 4]) {
    if let Some(transform) = world.get_component_by_id_as_mut::<TransformComponent>(id) {
        transform.transform.rotation = rotation;
        transform.transform.recompute_model();
    }
}

fn normalized(v: [f32; 3]) -> Option<[f32; 3]> {
    let length = vec3_len(v);
    (length > 1e-6).then(|| vec3_scale(v, length.recip()))
}

/// An orthonormal frame: along `direction`, `normal` made perpendicular to it,
/// and their cross product.
fn frame(direction: [f32; 3], normal: [f32; 3]) -> Option<[[f32; 3]; 3]> {
    let normal = normalized(vec3_sub(normal, vec3_scale(direction, vec3_dot(normal, direction))))?;
    Some([direction, normal, vec3_cross(direction, normal)])
}

/// The rotation taking frame `from` onto frame `to`, as a matrix.
fn rotation_between(from: [[f32; 3]; 3], to: [[f32; 3]; 3]) -> Mat4 {
    let mut m = mat4_identity();
    for column in 0..3 {
        for row in 0..3 {
            m[column][row] = (0..3).map(|k| to[k][row] * from[k][column]).sum();
        }
    }
    m
}

fn translation(m: Mat4) -> [f32; 3] {
    [m[3][0], m[3][1], m[3][2]]
}

fn translation_matrix(t: [f32; 3]) -> Mat4 {
    let mut m = mat4_identity();
    m[3][0] = t[0];
    m[3][1] = t[1];
    m[3][2] = t[2];
    m
}

fn rotation_matrix(q: [f32; 4]) -> Mat4 {
    let mut m = mat4_identity();
    for (column, axis) in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].into_iter().enumerate() {
        let v = quat_rotate_vec3(q, axis);
        m[column][0] = v[0];
        m[column][1] = v[1];
        m[column][2] = v[2];
    }
    m
}

/// `x -> rotation * x + offset`.
fn rigid_matrix(rotation: [f32; 4], offset: [f32; 3]) -> Mat4 {
    let mut m = rotation_matrix(rotation);
    m[3][0] = offset[0];
    m[3][1] = offset[1];
    m[3][2] = offset[2];
    m
}

fn transform_point(m: Mat4, p: [f32; 3]) -> [f32; 3] {
    let mut out = translation(m);
    for column in 0..3 {
        for row in 0..3 {
            out[row] += m[column][row] * p[column];
        }
    }
    out
}

#[cfg(test)]
#[path = "ragdoll_system_tests.rs"]
mod tests;
