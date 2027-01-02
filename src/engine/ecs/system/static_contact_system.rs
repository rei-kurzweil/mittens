use super::collidable_bvh::CollidableBvh;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use crate::engine::ecs::component::{
    CollidableComponent, CollisionContextComponent, CollisionResponse, MotionBlendComponent,
    QueryRootMode, TransformComponent, VelocityComponent, ZoneComponent, resolve_component_ref,
};
use crate::engine::ecs::system::{TransformSystem, VelocitySystem, collision_geometry, zone_query};
use crate::engine::ecs::{ComponentId, World};
use crate::utils::math::{mat4_inverse, mat4_mul_vec4};

#[path = "static_contact_push.rs"]
mod push;
#[path = "static_contact_sweep.rs"]
mod sweep;

type Frame = [[f32; 4]; 4];

/// Spaces one mover queries: its home (the world or its outbound context),
/// the world again for a passthrough context, then nearby overlay contexts.
const MAX_SPACES: usize = 8;
/// Overlay contexts whose frame is farther than this from a mover are skipped.
const OVERLAY_REACH: f32 = 8.0;
/// A rider whose carry just began is lifted onto a deck floor it has sunk
/// into by at most this much (see `settle_lift`).
const SETTLE_HEIGHT: f32 = 0.5;
type Spaces = [Option<Space>; MAX_SPACES];

/// A collision space one mover queries: the world, or a collision context in
/// its frame's local coordinates. Positions convert with `to_space`, local
/// displacements back with `to_world`; `exclude` skips zones under a root
/// (a passthrough world query skips the vehicle's own exterior).
#[derive(Debug, Clone, Copy)]
struct Space {
    context: Option<ComponentId>,
    to_space: Frame,
    to_world: Frame,
    exclude: Option<ComponentId>,
}

impl Space {
    fn world(exclude: Option<ComponentId>) -> Self {
        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        Self {
            context: None,
            to_space: identity,
            to_world: identity,
            exclude,
        }
    }

    fn point(&self, p: [f32; 3]) -> [f32; 3] {
        if self.context.is_none() {
            return p;
        }
        let v = mat4_mul_vec4(self.to_space, [p[0], p[1], p[2], 1.0]);
        [v[0], v[1], v[2]]
    }

    fn point_to_world(&self, p: [f32; 3]) -> [f32; 3] {
        if self.context.is_none() {
            return p;
        }
        let v = mat4_mul_vec4(self.to_world, [p[0], p[1], p[2], 1.0]);
        [v[0], v[1], v[2]]
    }

    fn vector_to_world(&self, d: [f32; 3]) -> [f32; 3] {
        if self.context.is_none() {
            return d;
        }
        let v = mat4_mul_vec4(self.to_world, [d[0], d[1], d[2], 0.0]);
        [v[0], v[1], v[2]]
    }
}

/// A read-only blocking overlap/sweep observed during this contact update. Observation
/// does not imply that a correction was applied; resting ground uses support queries.
#[derive(Debug, Clone, Copy)]
pub struct ContactObservation {
    pub collidable: ComponentId,
    pub zone: ComponentId,
    pub other: ComponentId,
    pub other_zone: ComponentId,
    pub separation: [f32; 3],
}

#[derive(Debug)]
pub struct StaticContactSystem {
    contacts: Vec<ContactObservation>,
    /// Each mover's last center, in the coordinates of the outbound context
    /// it was recorded in (None: world), so a moving context never drags it.
    previous_centers: HashMap<ComponentId, (Option<ComponentId>, [f32; 3])>,
    body_offsets: HashMap<ComponentId, [f32; 3]>,
    /// Transforms an enabled `MotionBlend` moves, listed once per pass. Their
    /// owner's machine resolves their contacts; a second resolution here
    /// would fight the network pose.
    blended: Vec<ComponentId>,
    broad_phase: CollidableBvh,
    /// Outbound collision context per movement target (a rider's root).
    outbound: HashMap<ComponentId, ComponentId>,
    /// This pass's enabled overlay contexts, with their frames converted.
    overlay_spaces: Vec<Space>,
    /// Carried rider roots by the vehicle (movement target) carrying them; a
    /// vehicle's own movers never collide with its riders.
    riders: HashMap<ComponentId, Vec<ComponentId>>,
    /// Rider roots whose carry began since their capsule last resolved: they
    /// settle onto their deck's floor first.
    settling: HashSet<ComponentId>,
    /// `Pushable` bodies and what they held back this frame.
    pushes: Vec<push::Push>,
    /// This pass follows stick movement: sweep the fast movers.
    sweep_moves: bool,
    traversal: Vec<usize>,
    found: Vec<usize>,
    candidates: Vec<(usize, usize)>,
    additional: Vec<(usize, usize)>,
    pub bvh_node_visits: u64,
    pub index_update_time: Duration,
    pub query_time: Duration,
    pub exact_test_time: Duration,
    pub total_time: Duration,
    profile_passes: u64,
    profile_times: [Duration; 4],
    /// The slowest pass's broad-phase maintenance in the profile window (the
    /// pre-step pass may differ from the in-step ones the average blends in).
    profile_worst_maintenance: Duration,
    profile_counts: [u64; 3],
    pub candidate_pairs: u64,
    pub narrow_phase_tests: u64,
    pub correction_iterations: u64,
    pub non_convergences: u64,
}

impl Default for StaticContactSystem {
    fn default() -> Self {
        Self {
            contacts: Vec::new(),
            previous_centers: HashMap::new(),
            body_offsets: HashMap::new(),
            blended: Vec::new(),
            broad_phase: CollidableBvh::with_contexts(),
            outbound: HashMap::new(),
            overlay_spaces: Vec::new(),
            riders: HashMap::new(),
            settling: HashSet::new(),
            pushes: Vec::new(),
            sweep_moves: false,
            traversal: Vec::new(),
            found: Vec::new(),
            candidates: Vec::new(),
            additional: Vec::new(),
            bvh_node_visits: 0,
            index_update_time: Duration::ZERO,
            query_time: Duration::ZERO,
            exact_test_time: Duration::ZERO,
            total_time: Duration::ZERO,
            profile_passes: 0,
            profile_times: [Duration::ZERO; 4],
            profile_worst_maintenance: Duration::ZERO,
            profile_counts: [0; 3],
            candidate_pairs: 0,
            narrow_phase_tests: 0,
            correction_iterations: 0,
            non_convergences: 0,
        }
    }
}

impl StaticContactSystem {
    /// Borrow read-only observations from the latest contact pass; no scripting/event allocations.
    pub fn contacts(&self) -> &[ContactObservation] {
        &self.contacts
    }

    /// Bring the collider index up to date with what moved. The contact
    /// passes do this themselves; calling it first leaves them nothing to sync
    /// (and `index_update_time` near zero).
    pub(crate) fn sync_index(&mut self, world: &World) {
        self.broad_phase.sync(world);
    }

    /// The retained index as last synchronized (`sync_index`). Its own
    /// surfaces only: what stands in a collision context isn't in it.
    pub(crate) fn index(&self) -> &CollidableBvh {
        &self.broad_phase
    }

    /// Share the retained index with read-only pose consumers after propagation.
    /// Synchronize once at their phase boundary; never build a per-avatar index.
    pub(crate) fn support_index(&mut self, world: &World) -> &CollidableBvh {
        self.broad_phase.sync(world);
        // Carried bodies' feet stand on their decks' contexts.
        for &context in self.outbound.values() {
            self.broad_phase.prepare_context(context);
        }
        &self.broad_phase
    }

    /// The CollisionContext a body with this capsule collider stands in: its
    /// movement target's outbound context while carried (a deck), else
    /// `None` (the world).
    pub(crate) fn capsule_context(&self, world: &World, collider: ComponentId) -> Option<ComponentId> {
        if self.outbound.is_empty() {
            return None;
        }
        let zone = world.parent_of(collider)?;
        self.outbound_context(movement_target(world, collider, zone)?)
    }

    /// Point a movement target's movers at a collision context's surfaces
    /// (and, with passthrough, the world minus the context's own frame), or
    /// back at the world with `None`. A pointer swap: no tree changes.
    pub fn set_outbound_context(&mut self, target: ComponentId, context: Option<ComponentId>) {
        match context {
            Some(context) => self.outbound.insert(target, context),
            None => self.outbound.remove(&target),
        };
    }

    pub fn outbound_context(&self, target: ComponentId) -> Option<ComponentId> {
        self.outbound.get(&target).copied()
    }

    /// Apply a carry starting or ending: the rider's outbound context, and
    /// whether the vehicle's movers should ignore the rider's zones.
    pub(crate) fn apply_carry(&mut self, change: super::CarryContact) {
        self.set_outbound_context(change.root, change.context);
        if change.context.is_some() {
            self.settling.insert(change.root);
        } else {
            self.settling.remove(&change.root);
        }
        for roots in self.riders.values_mut() {
            roots.retain(|&root| root != change.root);
        }
        self.riders.retain(|_, roots| !roots.is_empty());
        if let Some(vehicle) = change.vehicle {
            self.riders.entry(vehicle).or_default().push(change.root);
        }
    }

    /// The spaces a mover driving `target` queries, outbound first.
    fn spaces(&self, world: &World, target: ComponentId) -> Spaces {
        let mut spaces = [None; MAX_SPACES];
        let [home, passthrough] = self.home_spaces(world, target);
        spaces[0] = home;
        spaces[1] = passthrough;
        spaces
    }

    /// Add the overlay contexts near a mover's world centre to its spaces,
    /// skipping its own home context, while slots remain.
    fn add_overlays(&self, spaces: &mut Spaces, center: [f32; 3]) {
        let home = spaces[0].and_then(|space| space.context);
        for overlay in &self.overlay_spaces {
            if overlay.context == home {
                continue;
            }
            let origin = [overlay.to_world[3][0], overlay.to_world[3][1], overlay.to_world[3][2]];
            let d2: f32 = (0..3).map(|i| (origin[i] - center[i]).powi(2)).sum();
            if d2 > OVERLAY_REACH * OVERLAY_REACH {
                continue;
            }
            let Some(slot) = spaces.iter_mut().find(|slot| slot.is_none()) else {
                return;
            };
            *slot = Some(*overlay);
        }
    }

    fn home_spaces(&self, world: &World, target: ComponentId) -> [Option<Space>; 2] {
        let Some(context) = self.outbound.get(&target).copied() else {
            return [Some(Space::world(None)), None];
        };
        let settings = world
            .get_component_by_id_as::<CollisionContextComponent>(context)
            .filter(|c| c.enabled);
        let frame = self.broad_phase.context_frame(context).or_else(|| {
            settings.and_then(|_| {
                super::pointer_system::nearest_ancestor_transform(world, context)
            })
        });
        let (Some(settings), Some(frame)) = (settings, frame) else {
            return [Some(Space::world(None)), None];
        };
        let Some(to_world) = TransformSystem::world_model(world, frame) else {
            return [Some(Space::world(None)), None];
        };
        let Some(to_space) = mat4_inverse(to_world) else {
            return [Some(Space::world(None)), None];
        };
        let inside = Space {
            context: Some(context),
            to_space,
            to_world,
            exclude: None,
        };
        // Passthrough skips the vehicle: the context's frame, or a wider root
        // when the context sits on a part (a tilting chassis) of the vehicle.
        let exclude = settings
            .exclude
            .as_ref()
            .and_then(|source| {
                resolve_component_ref(
                    world,
                    source,
                    Some(context),
                    QueryRootMode::ParentScope { levels_up: 1 },
                )
            })
            .unwrap_or(frame);
        [
            Some(inside),
            settings.passthrough.then(|| Space::world(Some(exclude))),
        ]
    }

    pub(crate) fn forget_zone(&mut self, zone: ComponentId) {
        self.previous_centers.remove(&zone);
    }

    pub(crate) fn forget_target(&mut self, world: &World, target: ComponentId) {
        self.previous_centers.retain(|zone, _| {
            !world
                .children_of(*zone)
                .iter()
                .any(|id| movement_target(world, *id, *zone) == Some(target))
        });
    }

    /// Resolve static contacts for each slide zone with at most six passes. Returns changed
    /// transform IDs so the caller can propagate them before dependent phases.
    pub fn tick(&mut self, world: &mut World) -> Vec<ComponentId> {
        self.tick_excluding(world, &super::AttachmentSystem::default())
    }

    pub fn tick_excluding(
        &mut self,
        world: &mut World,
        mounts: &super::AttachmentSystem,
    ) -> Vec<ComponentId> {
        self.tick_contacts(world, mounts, false)
    }

    /// The pass after the player's own movement (walking or flying by stick):
    /// a fast move stops at the first surface on its way instead of passing
    /// it between frames. Other passes keep scripted jumps free of what lies
    /// between.
    pub fn tick_locomotion(
        &mut self,
        world: &mut World,
        mounts: &super::AttachmentSystem,
    ) -> Vec<ComponentId> {
        self.sweep_moves = true;
        let changed = self.tick_contacts(world, mounts, false);
        self.sweep_moves = false;
        changed
    }

    /// Friction consumes the normal velocity impulse from one fixed physics step.
    /// Pose-only contact passes do not consume additional friction budgets.
    pub fn tick_substep(
        &mut self,
        world: &mut World,
        mounts: &super::AttachmentSystem,
    ) -> Vec<ComponentId> {
        self.tick_contacts(world, mounts, true)
    }

    fn tick_contacts(
        &mut self,
        world: &mut World,
        mounts: &super::AttachmentSystem,
        apply_friction: bool,
    ) -> Vec<ComponentId> {
        self.contacts.clear();
        self.candidate_pairs = 0;
        self.narrow_phase_tests = 0;
        self.correction_iterations = 0;
        let profiling = spatial_profiling();
        let started = profiling.then(Instant::now);
        self.bvh_node_visits = 0;
        self.query_time = Duration::ZERO;
        self.exact_test_time = Duration::ZERO;
        let maintenance = profiling.then(Instant::now);
        self.broad_phase.sync(world);
        self.index_update_time = maintenance.map(|t| t.elapsed()).unwrap_or_default();
        let movers: Vec<_> = self
            .broad_phase
            .movers
            .iter()
            .map(|(&id, &zone)| (id, zone))
            .collect();
        let live_movers: HashSet<_> = movers.iter().map(|&(_, zone)| zone).collect();
        self.previous_centers
            .retain(|zone, _| live_movers.contains(zone));
        // Contexts are built only when a mover points at them.
        self.outbound
            .retain(|&target, _| world.get_component_record(target).is_some());
        let outbound: Vec<_> = self.outbound.values().copied().collect();
        for context in outbound {
            self.broad_phase.prepare_context(context);
        }
        // Overlay contexts are queried by every nearby mover; convert their
        // frames once per pass.
        let overlays: Vec<_> = self
            .broad_phase
            .context_ids()
            .filter(|&id| {
                world
                    .get_component_by_id_as::<CollisionContextComponent>(id)
                    .is_some_and(|context| context.enabled && context.overlay)
            })
            .collect();
        self.overlay_spaces.clear();
        for context in overlays {
            self.broad_phase.prepare_context(context);
            let Some(frame) = self.broad_phase.context_frame(context) else {
                continue;
            };
            let Some(to_world) = TransformSystem::world_model(world, frame) else {
                continue;
            };
            let Some(to_space) = mat4_inverse(to_world) else {
                continue;
            };
            self.overlay_spaces.push(Space {
                context: Some(context),
                to_space,
                to_world,
                exclude: None,
            });
        }
        let mut candidates = std::mem::take(&mut self.candidates);
        let mut additional = std::mem::take(&mut self.additional);
        let mut changed = Vec::new();
        self.find_pushables(world);
        self.body_offsets.clear();
        self.blended.clear();
        self.blended
            .extend(world.ids_of::<MotionBlendComponent>().filter_map(|id| {
                world
                    .get_component_by_id_as::<MotionBlendComponent>(id)
                    .filter(|blend| blend.enabled)?;
                world.parent_of(id)
            }));
        for (collidable_id, moving) in movers {
            let read_only = world
                .get_component_by_id_as::<CollidableComponent>(collidable_id)
                .is_some_and(|c| c.response == CollisionResponse::ReadOnly);
            let horizontal_only = world
                .get_component_by_id_as::<CollidableComponent>(collidable_id)
                .is_some_and(|c| c.horizontal_correction);
            // This fallback is only an owner/filter reference for observation.
            // A read-only body never gains a response target from geometry.
            let target = movement_target(world, collidable_id, moving).or_else(|| {
                read_only
                    .then(|| {
                        world
                            .get_component_by_id_as::<ZoneComponent>(moving)
                            .and_then(|z| zone_query::resolve_zone_frame(world, moving, z).ok())
                    })
                    .flatten()
            });
            let Some(target) = target else {
                continue;
            };
            let owner = world
                .get_component_by_id_as::<CollidableComponent>(collidable_id)
                .and_then(|c| c.query_owner)
                .filter(|id| world.get_component_record(*id).is_some())
                .unwrap_or(target);
            let mut spaces = self.spaces(world, target);
            let home = spaces[0].expect("outbound space");
            // A carried rider tilts with its deck; its shape is taken in the
            // deck's coordinates, where it is still upright.
            let Some((cached_center, shape)) = mover_shape(world, moving, &home) else {
                continue;
            };
            // Several contact zones may drive one body. World matrices are
            // propagated after this pass, so account for prior zones' corrections.
            let offset = if read_only {
                [0.; 3]
            } else {
                self.body_offsets.get(&target).copied().unwrap_or([0.0; 3])
            };
            let center = std::array::from_fn(|i| cached_center[i] + offset[i]);
            // Overlays are avatars' limb spheres, there for other avatars to
            // meet. Only avatar movers (a query owner) take them: a seated
            // rider's legs inside a pickup's slide spheres would otherwise
            // shove the pickup every substep (it rolled and left the map).
            let avatar_mover = world
                .get_component_by_id_as::<CollidableComponent>(collidable_id)
                .is_some_and(|c| c.query_owner.is_some());
            if avatar_mover {
                self.add_overlays(&mut spaces, center);
            }
            let carried = self.riders.get(&target).cloned();
            let carried = carried.as_deref();
            // The previous center was stored relative to the outbound space, so
            // a vehicle's own motion this frame is not part of the sweep.
            let mut previous = match self
                .previous_centers
                .insert(moving, (home.context, home.point(center)))
            {
                Some((space, point)) if space == home.context => home.point_to_world(point),
                _ => center,
            };
            if !read_only
                && (mounts.is_movement_root_mounted(world, target)
                    || self.blended.contains(&target))
            {
                self.previous_centers.remove(&moving);
                continue;
            }
            let mut desired_center = center;
            // A rider that boarded already sunk into its deck's floor is lifted
            // onto the floor's top: the shortest way out of a thin floor can be
            // down through it, where the deck's walls would hold it.
            if !read_only
                && matches!(
                    shape,
                    crate::engine::ecs::component::CollisionShape::CapsuleY { .. }
                )
                && self.settling.remove(&target)
                && let Some(lift) =
                    self.settle_lift(world, home, center, shape, owner, target, &mut candidates)
            {
                let displacement = home.vector_to_world([0.0, lift, 0.0]);
                resolve_contact_velocity(world, target, displacement, 0.0);
                desired_center = std::array::from_fn(|i| center[i] + displacement[i]);
                previous = desired_center;
            }
            if self.sweep_moves && !read_only && !horizontal_only {
                let mover = sweep::SweptMover {
                    collidable: collidable_id,
                    zone: moving,
                    owner,
                    target,
                    carried,
                };
                if let Some(end) = self.sweep_fast_move(
                    world,
                    &spaces,
                    &mover,
                    previous,
                    desired_center,
                    shape,
                    apply_friction,
                    &mut candidates,
                ) {
                    desired_center = end;
                    previous = end;
                }
            }
            for iteration in 0..6 {
                let mut corrected = false;
                self.query_candidates(
                    &spaces,
                    previous,
                    desired_center,
                    shape,
                    iteration == 0,
                    &mut candidates,
                );
                let mut cursor = 0;
                while cursor < candidates.len() {
                    let (slot, index) = candidates[cursor];
                    cursor += 1;
                    let space = spaces[slot].expect("queried space");
                    let surface = surface_in(&self.broad_phase, &space, index);
                    if surface.zone == moving
                        || own_zone(world, surface.zone, owner, target)
                        || space
                            .exclude
                            .is_some_and(|root| is_body_part(world, surface.zone, root))
                        || carried.is_some_and(|roots| {
                            roots.iter().any(|&r| is_body_part(world, surface.zone, r))
                        })
                    {
                        continue;
                    }
                    self.candidate_pairs += 1;
                    self.narrow_phase_tests += 1;
                    let exact = profiling.then(Instant::now);
                    let local_desired = space.point(desired_center);
                    let local_previous = space.point(previous);
                    let sweep = if iteration == 0 {
                        surface.floor_sweep(moving, local_desired, shape, local_previous)
                    } else {
                        None
                    };
                    let local_displacement = if let Some(hit) = sweep {
                        let motion: [f32; 3] =
                            std::array::from_fn(|i| local_desired[i] - local_previous[i]);
                        let remaining: [f32; 3] = motion.map(|v| v * (1.0 - hit.fraction));
                        let inward: f32 = (0..3).map(|i| remaining[i] * hit.normal[i]).sum();
                        hit.normal.map(|v| v * (-inward).max(0.0))
                    } else {
                        surface
                            .translation(local_desired, shape)
                            .unwrap_or([0.0; 3])
                    };
                    let mut displacement = space.vector_to_world(local_displacement);
                    if horizontal_only {
                        displacement[1] = 0.0;
                    }
                    self.exact_test_time += exact.map(|t| t.elapsed()).unwrap_or_default();
                    if displacement.iter().all(|v| v.abs() < 1.0e-6) {
                        continue;
                    }
                    let (other, other_zone, friction, observes) = (
                        surface.collidable,
                        surface.zone,
                        surface.friction,
                        surface.observes_contacts(),
                    );
                    if read_only {
                        self.contacts.push(ContactObservation {
                            collidable: collidable_id,
                            zone: moving,
                            other,
                            other_zone,
                            separation: displacement,
                        });
                        continue;
                    }
                    if observes {
                        // A correcting mover can also encounter a read-only proxy.
                        // Report that contact to the observer without indexing all
                        // correcting movers or enabling slide/slide body response.
                        self.contacts.push(ContactObservation {
                            collidable: other,
                            zone: other_zone,
                            other: collidable_id,
                            other_zone: moving,
                            separation: displacement.map(|v| -v),
                        });
                    }
                    self.note_push(world, other_zone, displacement);
                    resolve_contact_velocity(
                        world,
                        target,
                        displacement,
                        if apply_friction { friction } else { 0.0 },
                    );
                    for axis in 0..3 {
                        desired_center[axis] += displacement[axis];
                    }
                    corrected = true;
                    self.correction_iterations += 1;
                    // A correction can expose a neighbor outside the original query.
                    // Discover it now; already-processed surfaces are revisited next pass.
                    self.query_candidates(
                        &spaces,
                        previous,
                        desired_center,
                        shape,
                        iteration == 0,
                        &mut additional,
                    );
                    for &new in &additional {
                        if !candidates.contains(&new) {
                            candidates.push(new);
                        }
                    }
                    candidates[cursor..].sort_unstable_by_key(|&(slot, i)| {
                        let space = spaces[slot].expect("queried space");
                        (slot, surface_in(&self.broad_phase, &space, i).collidable)
                    });
                }
                if !corrected {
                    break;
                }
            }
            if read_only {
                continue;
            }
            self.query_candidates(&spaces, previous, desired_center, shape, false, &mut candidates);
            let mut remaining = false;
            for &(slot, index) in &candidates {
                let space = spaces[slot].expect("queried space");
                let surface = surface_in(&self.broad_phase, &space, index);
                if surface.zone == moving
                    || own_zone(world, surface.zone, owner, target)
                    || space
                        .exclude
                        .is_some_and(|root| is_body_part(world, surface.zone, root))
                    || carried.is_some_and(|roots| {
                        roots.iter().any(|&r| is_body_part(world, surface.zone, r))
                    })
                {
                    continue;
                }
                self.candidate_pairs += 1;
                self.narrow_phase_tests += 1;
                let exact = profiling.then(Instant::now);
                remaining = surface
                    .translation(space.point(desired_center), shape)
                    .is_some_and(|delta| delta.iter().any(|v| v.abs() >= 1.0e-6));
                self.exact_test_time += exact.map(|t| t.elapsed()).unwrap_or_default();
                if remaining {
                    break;
                }
            }
            if remaining {
                self.non_convergences += 1;
            }
            let displacement: [f32; 3] = std::array::from_fn(|i| desired_center[i] - center[i]);
            if displacement.iter().all(|v| v.abs() < 1.0e-6) {
                continue;
            }
            let Some(target_world) = TransformSystem::world_position(world, target) else {
                continue;
            };
            let desired = std::array::from_fn(|i| target_world[i] + offset[i] + displacement[i]);
            let local = world_to_local(world, target, desired);
            if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(target) {
                t.transform.translation = local;
                t.transform.recompute_model();
                changed.push(target);
                self.previous_centers
                    .insert(moving, (home.context, home.point(desired_center)));
                self.body_offsets
                    .insert(target, std::array::from_fn(|i| offset[i] + displacement[i]));
            }
        }
        self.candidates = candidates;
        self.additional = additional;
        self.total_time = started.map(|t| t.elapsed()).unwrap_or_default();
        if profiling {
            self.profile_passes += 1;
            self.profile_worst_maintenance = self.profile_worst_maintenance.max(self.index_update_time);
            for (sum, elapsed) in self.profile_times.iter_mut().zip([
                self.index_update_time,
                self.query_time,
                self.exact_test_time,
                self.total_time,
            ]) {
                *sum += elapsed;
            }
            for (sum, count) in self.profile_counts.iter_mut().zip([
                self.bvh_node_visits,
                self.candidate_pairs,
                self.narrow_phase_tests,
            ]) {
                *sum += count;
            }
            if self.profile_passes == 120 {
                let times = self.profile_times.map(|t| t.as_secs_f64() * 1000.0 / 120.0);
                let line = format!(
                    "[spatial-profile][contact] passes=120 surfaces={} movers={} avg_ms maintenance={:.4} query={:.4} exact={:.4} total={:.4} nodes={} candidates={} exact_tests={} rebuilds={} refits={} full_refreshes={} refreshed={} posed={} worst_maintenance_ms={:.3}",
                    self.broad_phase.len(),
                    self.broad_phase.movers.len(),
                    times[0],
                    times[1],
                    times[2],
                    times[3],
                    self.profile_counts[0],
                    self.profile_counts[1],
                    self.profile_counts[2],
                    self.broad_phase.rebuilds,
                    self.broad_phase.refits,
                    self.broad_phase.full_refreshes,
                    self.broad_phase.refreshed,
                    self.broad_phase.posed,
                    self.profile_worst_maintenance.as_secs_f64() * 1000.0
                );
                eprintln!("{line}");
                crate::utils::profile_log::append("spatial-profile", &line);
                self.profile_passes = 0;
                self.profile_times = [Duration::ZERO; 4];
                self.profile_worst_maintenance = Duration::ZERO;
                self.profile_counts = [0; 3];
            }
        }
        changed
    }

    /// How far to lift a capsule, in its home space, onto the lowest floor
    /// top under its center that it has sunk into by at most SETTLE_HEIGHT.
    #[allow(clippy::too_many_arguments)]
    fn settle_lift(
        &mut self,
        world: &World,
        home: Space,
        center: [f32; 3],
        shape: crate::engine::ecs::component::CollisionShape,
        owner: ComponentId,
        target: ComponentId,
        out: &mut Vec<(usize, usize)>,
    ) -> Option<f32> {
        let crate::engine::ecs::component::CollisionShape::CapsuleY {
            radius,
            half_segment,
        } = shape
        else {
            return None;
        };
        let mut spaces = [None; MAX_SPACES];
        spaces[0] = Some(home);
        self.query_candidates(&spaces, center, center, shape, false, out);
        let local = home.point(center);
        let bottom = local[1] - half_segment - radius;
        let sole = [local[0], bottom, local[2]];
        out.iter()
            .map(|&(_, index)| surface_in(&self.broad_phase, &home, index))
            .filter(|surface| !own_zone(world, surface.zone, owner, target))
            .filter_map(|surface| surface.flat_support(sole, local, bottom, SETTLE_HEIGHT))
            .filter(|&top| top > bottom + 1.0e-4)
            .map(|top| top - bottom)
            .min_by(|a, b| a.total_cmp(b))
    }

    /// Candidates from every space a mover queries, as (space slot, index),
    /// each found with the mover's bounds in that space's coordinates.
    fn query_candidates(
        &mut self,
        spaces: &Spaces,
        previous: [f32; 3],
        center: [f32; 3],
        shape: crate::engine::ecs::component::CollisionShape,
        swept: bool,
        out: &mut Vec<(usize, usize)>,
    ) {
        let started = spatial_profiling().then(Instant::now);
        out.clear();
        for (slot, space) in spaces.iter().enumerate() {
            let Some(space) = space else {
                continue;
            };
            let (mut min, mut max) = shape_aabb(space.point(center), shape);
            if swept {
                let (start_min, start_max) = shape_aabb(space.point(previous), shape);
                for i in 0..3 {
                    min[i] = min[i].min(start_min[i]);
                    max[i] = max[i].max(start_max[i]);
                }
            }
            self.bvh_node_visits += match space.context {
                Some(context) => self.broad_phase.context_query(
                    context,
                    min,
                    max,
                    &mut self.traversal,
                    &mut self.found,
                ),
                None => self
                    .broad_phase
                    .query(min, max, &mut self.traversal, &mut self.found),
            };
            out.extend(self.found.iter().map(|&index| (slot, index)));
        }
        self.query_time += started.map(|t| t.elapsed()).unwrap_or_default();
    }
}

fn surface_in<'a>(
    bvh: &'a CollidableBvh,
    space: &Space,
    index: usize,
) -> &'a super::collidable_bvh::Surface {
    match space.context {
        Some(context) => bvh.context_surface(context, index),
        None => bvh.surface(index),
    }
}

/// A mover never collides with its own zones: those under its query owner
/// (an AVC capsule's avatar) or anywhere under the movement root it drives,
/// such as a hitbox attached beside the avatar on the same rig.
fn own_zone(world: &World, zone: ComponentId, owner: ComponentId, target: ComponentId) -> bool {
    is_body_part(world, zone, owner) || (target != owner && is_body_part(world, zone, target))
}

fn is_body_part(world: &World, zone: ComponentId, target: ComponentId) -> bool {
    let mut current = Some(zone);
    while let Some(id) = current {
        if id == target {
            return true;
        }
        current = world.parent_of(id);
    }
    false
}

fn spatial_profiling() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        matches!(
            std::env::var("CAT_PROFILE_SPATIAL")
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
                .as_str(),
            "1" | "true" | "yes" | "on"
        )
    })
}

/// Only the Velocity directly driving the corrected transform owns this
/// contact. An ancestor locomotion layer must not lose speed by proximity.
#[cfg(test)]
fn remove_inward_velocity(world: &mut World, target: ComponentId, normal: [f32; 3]) {
    resolve_contact_velocity(world, target, normal, 0.0);
}

fn resolve_contact_velocity(
    world: &mut World,
    target: ComponentId,
    normal: [f32; 3],
    friction: f32,
) {
    let Some(owner) = world.parent_of(target) else {
        return;
    };
    if VelocitySystem::driven_transform(world, owner).ok() != Some(target) {
        return;
    }
    let Some(velocity) = world.get_component_by_id_as::<VelocityComponent>(owner) else {
        return;
    };
    if !velocity.enabled {
        return;
    }
    let linear = velocity.linear_local_mps;
    let Ok(rotation) = VelocitySystem::parent_rotation(world, owner) else {
        return;
    };
    let length = crate::utils::math::vec3_len(normal);
    if !length.is_finite() || length < 1.0e-6 {
        return;
    }
    let normal = normal.map(|value| value / length);
    if normal[1] > 0.5 {
        let velocity = world
            .get_component_by_id_as_mut::<VelocityComponent>(owner)
            .unwrap();
        velocity.grounded = true;
        velocity.support_normal_world = Some(crate::utils::math::vec3_add(
            velocity.support_normal_world.unwrap_or([0.0; 3]),
            normal,
        ));
    }
    let mut speed = crate::utils::math::quat_rotate_vec3(rotation, linear);
    let inward = speed
        .iter()
        .zip(normal)
        .map(|(v, n)| v * n)
        .sum::<f32>()
        .min(0.0);
    for axis in 0..3 {
        speed[axis] -= inward * normal[axis];
    }
    // Tangential Coulomb impulse: |delta v_t| <= mu * |delta v_n|.
    // This is surface contact friction, not global or airborne damping.
    if friction.is_finite() && friction > 0.0 && inward < 0.0 {
        let outward = speed.iter().zip(normal).map(|(v, n)| v * n).sum::<f32>();
        let tangent: [f32; 3] = std::array::from_fn(|i| speed[i] - outward * normal[i]);
        let tangent_speed = crate::utils::math::vec3_len(tangent);
        if tangent_speed > 0.0 {
            let reduction = (friction * -inward / tangent_speed).min(1.0);
            for i in 0..3 {
                speed[i] -= tangent[i] * reduction;
            }
        }
    }
    let local =
        crate::utils::math::quat_rotate_vec3(crate::utils::math::quat_conjugate(rotation), speed);
    let _ = world
        .get_component_by_id_as_mut::<VelocityComponent>(owner)
        .unwrap()
        .set_linear_local(local);
}

pub(crate) fn movement_target(
    world: &World,
    id: ComponentId,
    zone: ComponentId,
) -> Option<ComponentId> {
    let c = world.get_component_by_id_as::<CollidableComponent>(id)?;
    let target = if let Some(source) = &c.movement_target_source {
        resolve_component_ref(world, source, Some(id), QueryRootMode::SelfSubtree)?
    } else if let Some(id) = c.movement_target_id {
        id
    } else if c.movement_target_required {
        return None;
    } else {
        let z = world.get_component_by_id_as::<ZoneComponent>(zone)?;
        zone_query::resolve_zone_frame(world, zone, z).ok()?
    };
    world
        .get_component_by_id_as::<TransformComponent>(target)
        .map(|_| target)
}

/// A mover's center (in world space) and shape, with the shape's frame taken
/// in its outbound space. In the world this is `zone_world_shape`; in a
/// context, a capsule upright relative to the deck stays usable while the
/// deck pitches or rolls. A passthrough world query reuses that shape, which
/// ignores the tilt for world obstacles.
fn mover_shape(
    world: &World,
    id: ComponentId,
    space: &Space,
) -> Option<([f32; 3], crate::engine::ecs::component::CollisionShape)> {
    if space.context.is_none() {
        return zone_world_shape(world, id);
    }
    let zone = world.get_component_by_id_as::<ZoneComponent>(id)?;
    let frame = zone_query::resolve_zone_frame(world, id, zone).ok()?;
    let frame = TransformSystem::world_model(world, frame)?;
    let local = crate::utils::math::mat4_mul(space.to_space, frame);
    let (center, shape) = collision_geometry::axis_aligned_world_shape(zone.shape, local)?;
    Some((space.point_to_world(center), shape))
}

fn zone_world_shape(
    world: &World,
    id: ComponentId,
) -> Option<([f32; 3], crate::engine::ecs::component::CollisionShape)> {
    let zone = world.get_component_by_id_as::<ZoneComponent>(id)?;
    let frame = zone_query::resolve_zone_frame(world, id, zone).ok()?;
    collision_geometry::axis_aligned_world_shape(
        zone.shape,
        TransformSystem::world_model(world, frame)?,
    )
}

fn shape_aabb(
    center: [f32; 3],
    shape: crate::engine::ecs::component::CollisionShape,
) -> ([f32; 3], [f32; 3]) {
    use crate::engine::ecs::component::CollisionShape;
    let extent = match shape {
        CollisionShape::Cube { half_extents } => half_extents,
        CollisionShape::Sphere { radius } => [radius; 3],
        CollisionShape::CapsuleY {
            radius,
            half_segment,
        } => [radius, radius + half_segment, radius],
    };
    (
        std::array::from_fn(|i| center[i] - extent[i]),
        std::array::from_fn(|i| center[i] + extent[i]),
    )
}

pub(crate) fn world_to_local(world: &World, transform: ComponentId, desired: [f32; 3]) -> [f32; 3] {
    let mut current = transform;
    while let Some(parent) = world.parent_of(current) {
        if world
            .get_component_by_id_as::<TransformComponent>(parent)
            .is_some()
        {
            if let Some(inverse) =
                TransformSystem::world_model(world, parent).and_then(mat4_inverse)
            {
                let point = mat4_mul_vec4(inverse, [desired[0], desired[1], desired[2], 1.0]);
                return [point[0], point[1], point[2]];
            }
            break;
        }
        current = parent;
    }
    desired
}

#[cfg(test)]
#[path = "static_contact_tests.rs"]
mod tests;

#[cfg(test)]
fn surface_world_shape(
    world: &World,
    id: ComponentId,
) -> Option<([f32; 3], crate::engine::ecs::component::CollisionShape)> {
    if let Some(shape) = zone_world_shape(world, id) {
        return Some(shape);
    }
    let zone = world.get_component_by_id_as::<ZoneComponent>(id)?;
    let frame =
        TransformSystem::world_model(world, zone_query::resolve_zone_frame(world, id, zone).ok()?)?;
    collision_geometry::yaw_box(zone.shape, frame)?;
    let (min, max) = collision_geometry::transformed_aabb(zone.shape, frame);
    Some((
        std::array::from_fn(|i| (min[i] + max[i]) * 0.5),
        crate::engine::ecs::component::CollisionShape::cube_half_extents(std::array::from_fn(
            |i| (max[i] - min[i]) * 0.5,
        )),
    ))
}

#[cfg(test)]
fn surface_translation(
    world: &World,
    surface: ComponentId,
    center: [f32; 3],
    shape: crate::engine::ecs::component::CollisionShape,
) -> Option<[f32; 3]> {
    if let Some((position, surface_shape)) = zone_world_shape(world, surface) {
        return collision_geometry::minimum_translation(
            center,
            shape,
            position,
            surface_shape,
            0.0,
        );
    }
    // Upright capsules and spheres are invariant under yaw. Other moving
    // shapes need a general oriented contact solver, rather than AABB response.
    if !matches!(
        shape,
        crate::engine::ecs::component::CollisionShape::CapsuleY { .. }
            | crate::engine::ecs::component::CollisionShape::Sphere { .. }
    ) {
        return None;
    }
    let zone = world.get_component_by_id_as::<ZoneComponent>(surface)?;
    let frame = TransformSystem::world_model(
        world,
        zone_query::resolve_zone_frame(world, surface, zone).ok()?,
    )?;
    let (position, extents, axes) = collision_geometry::yaw_box(zone.shape, frame)?;
    let relative: [f32; 3] = std::array::from_fn(|i| center[i] - position[i]);
    let local = std::array::from_fn(|i| (0..3).map(|j| relative[j] * axes[i][j]).sum());
    let delta = collision_geometry::minimum_translation(
        local,
        shape,
        [0.0; 3],
        crate::engine::ecs::component::CollisionShape::cube_half_extents(extents),
        0.0,
    )?;
    Some(std::array::from_fn(|i| {
        (0..3).map(|j| delta[j] * axes[j][i]).sum()
    }))
}
