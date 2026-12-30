//! Retained static and read-only moving-zone broad phase, synchronized before queries.
use super::{TransformSystem, collision_geometry, spatial_bvh, zone_query};
use crate::engine::ecs::component::{
    CollidableComponent, CollidableMode, CollidableRole, CollisionContextComponent, CollisionResponse,
    CollisionShape, TransformComponent, ZoneComponent,
};
use crate::engine::ecs::{ComponentId, World};
use crate::utils::math::{mat4_inverse, mat4_mul};
use bvh::Point3;
use bvh::aabb::{AABB, Bounded};
use bvh::bounding_hierarchy::BHShape;
use bvh::bvh::BVH;
use std::collections::{BTreeMap, HashMap, HashSet};

type Frame = [[f32; 4]; 4];
type AxisShape = ([f32; 3], CollisionShape);
type YawBox = ([f32; 3], [f32; 3], [[f32; 3]; 3]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SupportFace {
    BoxTop([[f32; 3]; 4]),
    Triangle([[f32; 3]; 3]),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SupportSurface {
    pub zone: ComponentId,
    pub point: [f32; 3],
    pub bounds: [[f32; 3]; 2],
    pub face: SupportFace,
}

fn inclined_box_mesh(
    shape: CollisionShape,
    mut frame: Frame,
) -> Option<std::sync::Arc<super::triangle_collision::TriangleMesh>> {
    use super::triangle_collision::TriangleMesh;

    let CollisionShape::Cube { half_extents } = shape else {
        return None;
    };
    // Use the retained triangle narrow phase for capsules and spheres on a slope.
    static CUBE: std::sync::OnceLock<TriangleMesh> = std::sync::OnceLock::new();
    let cube =
        CUBE.get_or_init(|| TriangleMesh::new(&crate::engine::graphics::mesh::MeshFactory::cube()));
    for (column, extent) in frame.iter_mut().zip(half_extents) {
        for value in column {
            *value *= 2.0 * extent;
        }
    }
    Some(std::sync::Arc::new(cube.transformed(frame)))
}

#[derive(Debug, Clone)]
pub(crate) struct Surface {
    pub collidable: ComponentId,
    pub zone: ComponentId,
    pub frame_id: ComponentId,
    pub friction: f32,
    motion: CollidableMode,
    response: CollisionResponse,
    /// Movement, foot support or both: `query` leaves out support-only
    /// surfaces, `query_support` movement-only ones.
    role: CollidableRole,
    mesh: Option<std::sync::Arc<super::triangle_collision::TriangleMesh>>,
    local_mesh: Option<std::sync::Arc<super::triangle_collision::TriangleMesh>>,
    shape: CollisionShape,
    frame: Frame,
    axis_shape: Option<AxisShape>,
    yaw_box: Option<YawBox>,
    oriented_box: Option<super::box_sweep::OrientedBox>,
    bounds: AABB,
    node: usize,
}
impl Bounded for Surface {
    fn aabb(&self) -> AABB {
        self.bounds
    }
}
impl BHShape for Surface {
    fn set_bh_node_index(&mut self, index: usize) {
        self.node = index;
    }
    fn bh_node_index(&self) -> usize {
        self.node
    }
}
impl Surface {
    pub fn observes_contacts(&self) -> bool {
        self.motion == CollidableMode::Slide && self.response == CollisionResponse::ReadOnly
    }

    /// Horizontal top face containing this X/Z point. Broad-phase bounds alone
    /// are insufficient, particularly for yawed boxes and stacked geometry.
    pub fn flat_support(
        &self,
        sole: [f32; 3],
        center: [f32; 3],
        bottom: f32,
        margin: f32,
    ) -> Option<f32> {
        self.flat_support_hit::<false>(sole, center, bottom, margin)
            .map(|(height, _)| height)
    }

    pub fn flat_support_hit<const FACE: bool>(
        &self,
        sole: [f32; 3],
        capsule_center: [f32; 3],
        bottom: f32,
        margin: f32,
    ) -> Option<(f32, usize)> {
        if self.motion != CollidableMode::Static {
            return None;
        }
        if let Some(mesh) = &self.mesh {
            let origin = [sole[0], bottom + margin, sole[2]];
            let (distance, triangle) = mesh.ray_hit::<FACE>(origin, [0., -1., 0.])?;
            let height = origin[1] - distance;
            return ((height - bottom).abs() <= margin && height < capsule_center[1])
                .then_some((height, triangle));
        }
        let (center, extents, axes) = self.yaw_box?;
        let height = center[1] + extents[1];
        if center[1] >= capsule_center[1] || (height - bottom).abs() > margin {
            return None;
        }
        let relative = [sole[0] - center[0], 0.0, sole[2] - center[2]];
        for axis in [0, 2] {
            let coordinate: f32 = (0..3).map(|i| relative[i] * axes[axis][i]).sum();
            if coordinate.abs() > extents[axis] + 1e-5 {
                return None;
            }
        }
        Some((height, 0))
    }

    pub fn support_surface(&self, point: [f32; 3], triangle: usize) -> Option<SupportSurface> {
        let face = if let Some(mesh) = &self.mesh {
            SupportFace::Triangle(mesh.triangle(triangle)?)
        } else {
            let (center, half, axes) = self.yaw_box?;
            SupportFace::BoxTop([[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]].map(|[x, z]| {
                let offset =
                    |axis: usize| x * half[0] * axes[0][axis] + z * half[2] * axes[2][axis];
                [center[0] + offset(0), point[1], center[2] + offset(2)]
            }))
        };
        Some(SupportSurface {
            zone: self.zone,
            point,
            bounds: [self.bounds.min.into(), self.bounds.max.into()],
            face,
        })
    }

    /// Continuous sphere contact against retained damaged meshes or box surfaces.
    pub(crate) fn sphere_sweep(
        &self,
        moving: ComponentId,
        start: [f32; 3],
        end: [f32; 3],
        radius: f32,
    ) -> Option<zone_query::ZoneSweepHit> {
        if let Some(mesh) = &self.mesh {
            return mesh.sweep(
                moving,
                self.zone,
                end,
                CollisionShape::Sphere { radius },
                start,
            );
        }
        let (center, extents, axes) = self.yaw_box?;
        let motion = std::array::from_fn::<_, 3, _>(|i| end[i] - start[i]);
        let speed = motion.iter().map(|v| v * v).sum::<f32>().sqrt();
        let mut t = 0.0;
        for _ in 0..64 {
            let position = std::array::from_fn::<_, 3, _>(|i| start[i] + motion[i] * t);
            let relative = std::array::from_fn::<_, 3, _>(|i| position[i] - center[i]);
            let mut point = center;
            for axis in 0..3 {
                let d = (0..3)
                    .map(|i| relative[i] * axes[axis][i])
                    .sum::<f32>()
                    .clamp(-extents[axis], extents[axis]);
                for i in 0..3 {
                    point[i] += axes[axis][i] * d;
                }
            }
            let delta = std::array::from_fn::<_, 3, _>(|i| position[i] - point[i]);
            let distance = delta.iter().map(|v| v * v).sum::<f32>().sqrt();
            if distance <= radius + 1e-5 {
                let normal = if distance > 1e-6 {
                    delta.map(|v| v / distance)
                } else if speed > 1e-6 {
                    motion.map(|v| -v / speed)
                } else {
                    [0.0, 1.0, 0.0]
                };
                return Some(zone_query::ZoneSweepHit {
                    moving,
                    surface: self.zone,
                    fraction: t,
                    point,
                    normal,
                });
            }
            if speed < 1e-7 {
                return None;
            }
            t += (distance - radius) / speed;
            if t > 1.0 {
                return None;
            }
        }
        None
    }

    /// Continuous contact of an upright capsule or a sphere against a mesh or
    /// an upright box, from any side. Other surfaces report none.
    pub(crate) fn capsule_cast(
        &self,
        moving: ComponentId,
        start: [f32; 3],
        end: [f32; 3],
        shape: CollisionShape,
    ) -> Option<zone_query::ZoneSweepHit> {
        if let Some(mesh) = &self.mesh {
            return mesh.sweep(moving, self.zone, end, shape, start);
        }
        let (radius, half_segment) = match shape {
            CollisionShape::CapsuleY {
                radius,
                half_segment,
            } => (radius, half_segment),
            CollisionShape::Sphere { radius } => (radius, 0.0),
            CollisionShape::Cube { .. } => return None,
        };
        let hit = super::box_sweep::capsule_cast(
            start,
            end,
            radius,
            half_segment,
            self.yaw_box.as_ref()?,
        )?;
        Some(zone_query::ZoneSweepHit {
            moving,
            surface: self.zone,
            fraction: hit.fraction,
            point: hit.point,
            normal: hit.normal,
        })
    }

    /// Continuous oriented-box contact against box surfaces. Damaged meshes
    /// and non-box shapes are not box-swept; they report no contact.
    pub(crate) fn box_sweep(
        &self,
        moving: ComponentId,
        start: &super::box_sweep::OrientedBox,
        delta: [f32; 3],
    ) -> Option<zone_query::ZoneSweepHit> {
        if self.local_mesh.is_some() {
            return None;
        }
        let hit = super::box_sweep::sweep(start, delta, self.oriented_box.as_ref()?)?;
        Some(zone_query::ZoneSweepHit {
            moving,
            surface: self.zone,
            fraction: hit.fraction,
            point: hit.point,
            normal: hit.normal,
        })
    }

    pub fn translation(&self, center: [f32; 3], shape: CollisionShape) -> Option<[f32; 3]> {
        if let Some(mesh) = &self.mesh {
            return mesh.translation(center, shape);
        }
        if let Some((position, surface_shape)) = self.axis_shape {
            return collision_geometry::minimum_translation(
                center,
                shape,
                position,
                surface_shape,
                0.0,
            );
        }
        if !matches!(
            shape,
            CollisionShape::CapsuleY { .. } | CollisionShape::Sphere { .. }
        ) {
            return None;
        }
        let (position, extents, axes) = self.yaw_box?;
        let relative: [f32; 3] = std::array::from_fn(|i| center[i] - position[i]);
        let local = std::array::from_fn(|i| (0..3).map(|j| relative[j] * axes[i][j]).sum());
        let delta = collision_geometry::minimum_translation(
            local,
            shape,
            [0.0; 3],
            CollisionShape::cube_half_extents(extents),
            0.0,
        )?;
        Some(std::array::from_fn(|i| {
            (0..3).map(|j| delta[j] * axes[j][i]).sum()
        }))
    }
    pub fn floor_sweep(
        &self,
        moving: ComponentId,
        end: [f32; 3],
        shape: CollisionShape,
        previous: [f32; 3],
    ) -> Option<zone_query::ZoneSweepHit> {
        if let Some(mesh) = &self.mesh {
            return mesh.sweep(moving, self.zone, end, shape, previous);
        }
        zone_query::sweep_capsule_floor_geometry(
            moving, self.zone, end, shape, self.shape, self.frame, previous,
        )
        .ok()
        .flatten()
    }
}

/// One collision context's surfaces, stored once in its frame's local
/// coordinates (the bottom level of a two-level hierarchy). A mover switches
/// to it by id; moving the context's frame changes no local geometry, so a
/// driving vehicle never rebuilds or refits it. Small sets are scanned
/// directly; only a large one gets a BVH, built on its first query.
#[derive(Debug)]
pub(crate) struct ContextSet {
    pub frame: ComponentId,
    surfaces: Vec<Surface>,
    indices: HashMap<ComponentId, usize>,
    bvh: Option<BVH>,
    dirty: bool,
}

impl ContextSet {
    fn remove(&mut self, id: ComponentId) {
        if let Some(index) = self.indices.remove(&id) {
            self.surfaces.swap_remove(index);
            if let Some(swapped) = self.surfaces.get(index) {
                self.indices.insert(swapped.collidable, index);
            }
            self.dirty = true;
        }
    }
}

/// The CollisionContext a zone lives in (its nearest enabled ancestor), with
/// that context's frame: the nearest transform at or above the context.
pub(crate) fn home_context(world: &World, zone: ComponentId) -> Option<(ComponentId, ComponentId)> {
    let mut current = world.parent_of(zone);
    while let Some(id) = current {
        if world
            .get_component_by_id_as::<CollisionContextComponent>(id)
            .is_some_and(|context| context.enabled)
        {
            let frame = super::pointer_system::nearest_ancestor_transform(world, id)?;
            return Some((id, frame));
        }
        current = world.parent_of(id);
    }
    None
}

/// Whether `frame` is behind a step barrier that `zone` is not.
fn framed_in_barrier(world: &World, zone: ComponentId, frame: ComponentId) -> bool {
    let above = |node: ComponentId| {
        std::iter::successors(world.parent_of(node), move |&id| world.parent_of(id))
    };
    above(frame).any(|id| {
        super::transform_deferral::is_barrier(world, id) && !above(zone).any(|other| other == id)
    })
}

fn role_of(world: &World, id: ComponentId) -> CollidableRole {
    world
        .get_component_by_id_as::<CollidableComponent>(id)
        .map(|collidable| collidable.role)
        .unwrap_or_default()
}

/// A context with at most this many surfaces is scanned instead of indexed.
const SCANNED_CONTEXT_SURFACES: usize = 32;

/// Whether two context-local frames are the same within float noise. They come
/// from world matrices, whose translations round more coarsely the farther
/// `world` (the surface's world frame) is from the origin.
fn frames_match(a: &Frame, b: &Frame, world: &Frame) -> bool {
    let far = world[3][..3].iter().fold(0.0f32, |far, v| far.max(v.abs()));
    let translation = 1.0e-5f32.max(far * 5.0e-7);
    a.iter().zip(b).enumerate().all(|(column, (a, b))| {
        let tolerance = if column == 3 { translation } else { 1.0e-5 };
        a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tolerance)
    })
}

#[allow(clippy::too_many_arguments)]
fn build_surface(
    id: ComponentId,
    zone: ComponentId,
    frame_id: ComponentId,
    shape: CollisionShape,
    frame: Frame,
    friction: f32,
    motion: CollidableMode,
    response: CollisionResponse,
    role: CollidableRole,
    local_mesh: Option<std::sync::Arc<super::triangle_collision::TriangleMesh>>,
    node: usize,
) -> Option<Surface> {
    let axis_shape = collision_geometry::axis_aligned_world_shape(shape, frame);
    let yaw_box = collision_geometry::yaw_box(shape, frame);
    let oriented_box = super::box_sweep::oriented_box(shape, frame);
    let world_mesh = local_mesh
        .as_ref()
        .map(|mesh| mesh.world(frame))
        .or_else(|| {
            if axis_shape.is_none()
                && yaw_box.is_none()
                && oriented_box.is_some()
                && motion == CollidableMode::Static
            {
                return inclined_box_mesh(shape, frame);
            }
            None
        });
    let (min, max) = world_mesh
        .as_ref()
        .map(|mesh| (mesh.bounds.min, mesh.bounds.max))
        .unwrap_or_else(|| collision_geometry::transformed_aabb(shape, frame));
    if !min.into_iter().chain(max).all(f32::is_finite) {
        return None;
    }
    Some(Surface {
        collidable: id,
        zone,
        frame_id,
        shape,
        frame,
        friction,
        motion,
        response,
        role,
        mesh: world_mesh,
        local_mesh,
        axis_shape,
        yaw_box,
        oriented_box,
        bounds: bounds(min, max),
        node,
    })
}

#[derive(Debug, Default)]
pub(crate) struct CollidableBvh {
    surfaces: Vec<Surface>,
    indices: HashMap<ComponentId, usize>,
    bvh: Option<BVH>,
    /// Only the movement-contact index keeps context surfaces apart. Other
    /// indexes (projectiles, swept zone events, spring bones) see them in the
    /// world like any zone, so rockets and sensors still hit decks.
    split_contexts: bool,
    /// Surfaces under a CollisionContext, by context component; never in `bvh`.
    contexts: HashMap<ComponentId, ContextSet>,
    context_of: HashMap<ComponentId, ComponentId>,
    /// Register dependencies even for disabled/unresolved collidables, so edits can activate them.
    dependencies: HashMap<ComponentId, Vec<ComponentId>>,
    dependents: HashMap<ComponentId, HashSet<ComponentId>>,
    pub movers: BTreeMap<ComponentId, ComponentId>,
    /// This index's contact feed in the world (`World::contact_feed`),
    /// taken at the first sync.
    feed: Option<usize>,
    /// The world's topology log position this index is current to; `None`
    /// refreshes every collidable.
    cursor: Option<u64>,
    /// The last sync's contact changes, kept for the set's capacity.
    changes: HashSet<ComponentId>,
    /// The query revision of the last full refresh, with
    /// MITTENS_COLLIDER_FULL_REFRESH (`legacy_full_refresh`).
    legacy_revision: Option<u64>,
    /// Collidables whose zone names its frame (`frame_source`): a rename or
    /// add anywhere may resolve it elsewhere, so any topology change
    /// re-resolves them.
    ref_framed: HashSet<ComponentId>,
    /// Collidables outside a step barrier whose zone names a frame inside
    /// one. That frame's moves with its context aren't noted
    /// (`transform_deferral::settling`), so they are checked every sync.
    framed_in_barrier: HashSet<ComponentId>,
    /// Collidables synced while step barriers held, when parts behind one
    /// can lag the frame above them: checked again by the next sync.
    recheck: HashSet<ComponentId>,
    pub rebuilds: u64,
    pub refits: u64,
    pub refreshed: u64,
    /// Collidables whose surface followed a moved frame without being
    /// re-resolved (`follow_pose`).
    pub posed: u64,
    /// Syncs that re-resolved every collidable: the first, and any after the
    /// topology log or the contact feed outran the index.
    pub full_refreshes: u64,
}

fn legacy_full_refresh() -> bool {
    static LEGACY: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *LEGACY.get_or_init(|| std::env::var("MITTENS_COLLIDER_FULL_REFRESH").is_ok_and(|v| v == "1"))
}

/// Topology changes a sync follows (re-resolving the collidables below each
/// changed node); more refresh every collidable instead.
const TOPOLOGY_PATCH_LIMIT: usize = 4096;

/// Add the collidables at or below each live node of `nodes` to `out`,
/// walking each subtree once.
fn collidables_below(world: &World, nodes: &[ComponentId], out: &mut HashSet<ComponentId>) {
    let mut visited = HashSet::new();
    let mut stack = Vec::new();
    for &node in nodes {
        if world.get_component_record(node).is_none() {
            continue;
        }
        stack.push(node);
        while let Some(id) = stack.pop() {
            if !visited.insert(id) {
                continue;
            }
            if world
                .get_component_by_id_as::<CollidableComponent>(id)
                .is_some()
            {
                out.insert(id);
            }
            stack.extend_from_slice(world.children_of(id));
        }
    }
}
impl CollidableBvh {
    /// An index that keeps CollisionContext surfaces in their own local sets
    /// (the movement-contact index); see `split_contexts`.
    pub(crate) fn with_contexts() -> Self {
        Self {
            split_contexts: true,
            ..Self::default()
        }
    }

    pub(crate) fn snapshot(
        &self,
        world: &World,
        roots: &[ComponentId],
        out: &mut super::bvh_snapshot_mesh::SnapshotBoxes,
    ) {
        if let Some(bvh) = &self.bvh {
            super::bvh_snapshot_mesh::collect(
                bvh,
                &self.surfaces,
                |i| super::bvh_snapshot_mesh::in_scope(world, self.surfaces[i].zone, roots),
                |i, depth, out| {
                    if let Some(mesh) = &self.surfaces[i].mesh {
                        mesh.snapshot(out, depth + 1);
                    }
                },
                out,
            );
        }
    }
    pub fn len(&self) -> usize {
        self.surfaces.len()
    }
    pub fn surface(&self, index: usize) -> &Surface {
        &self.surfaces[index]
    }
    /// Re-resolve the collidables that may have changed since the last sync:
    /// those depending on a component with contact changes (itself, its
    /// zone, its zone's frame), those below a node whose topology changed
    /// (their zone frame, context or suppression may resolve differently),
    /// and on any topology change those with a named frame.
    pub fn sync(&mut self, world: &World) {
        let feed = *self.feed.get_or_insert_with(|| world.contact_feed(self.split_contexts));
        let mut dirty = std::mem::take(&mut self.changes);
        let fed = world.take_contact_changes(feed, &mut dirty);
        let mut topology = self
            .cursor
            .and_then(|cursor| world.topology_changes_since(cursor))
            .filter(|changes| fed && changes.len() <= TOPOLOGY_PATCH_LIMIT);
        // MITTENS_COLLIDER_FULL_REFRESH=1: the behaviour before incremental
        // syncs, for comparison: every collidable re-resolved whenever the
        // world's query revision moved, no pose-only path.
        let legacy = legacy_full_refresh();
        if legacy && self.legacy_revision != Some(world.query_revision()) {
            self.legacy_revision = Some(world.query_revision());
            topology = None;
        }
        let mut affected = HashSet::new();
        let mut moved = HashSet::new();
        if let Some(topology) = topology {
            let structural: HashSet<ComponentId> = topology.iter().copied().collect();
            for &id in &dirty {
                // A transform write with no topology change only moves the
                // frames it is: the collidables on them keep their zone,
                // frame, context and mesh, so their surfaces just follow.
                let pose = !legacy
                    && !structural.contains(&id)
                    && world.get_component_by_id_as::<TransformComponent>(id).is_some();
                if let Some(dependents) = self.dependents.get(&id) {
                    if pose {
                        moved.extend(dependents);
                    } else {
                        affected.extend(dependents);
                    }
                }
                if world
                    .get_component_by_id_as::<CollidableComponent>(id)
                    .is_some()
                {
                    affected.insert(id);
                }
            }
            if !topology.is_empty() {
                collidables_below(world, topology, &mut affected);
                affected.extend(self.ref_framed.iter().copied());
            }
        } else {
            self.full_refreshes += 1;
            affected.extend(world.collidable_ids());
            affected.extend(self.dependencies.keys().copied());
        }
        self.cursor = Some(world.topology_cursor());
        self.changes = dirty;
        if self.split_contexts {
            moved.extend(self.recheck.drain());
            moved.extend(self.framed_in_barrier.iter().copied());
            if super::transform_deferral::holding() {
                self.recheck.extend(moved.iter().chain(&affected).copied());
            }
        }
        let mut rebuild = false;
        let mut changed = HashSet::new();
        let mut moved: Vec<_> = moved.difference(&affected).copied().collect();
        moved.sort();
        let mut inverses = HashMap::new();
        for id in moved {
            if self.follow_pose(world, id, &mut changed, &mut inverses) {
                self.posed += 1;
            } else {
                affected.insert(id);
            }
        }
        // Stable insertion/order independent of hash iteration.
        let mut affected: Vec<_> = affected.into_iter().collect();
        affected.sort();
        for id in affected {
            self.refreshed += 1;
            let previous = self.dependencies.remove(&id).unwrap_or_default();
            for dependency in previous {
                if let Some(ids) = self.dependents.get_mut(&dependency) {
                    ids.remove(&id);
                    if ids.is_empty() {
                        self.dependents.remove(&dependency);
                    }
                }
            }
            self.movers.remove(&id);
            self.framed_in_barrier.remove(&id);
            if world
                .parent_of(id)
                .and_then(|zone| world.get_component_by_id_as::<ZoneComponent>(zone))
                .is_some_and(|zone| zone.frame_source.is_some())
            {
                self.ref_framed.insert(id);
            } else {
                self.ref_framed.remove(&id);
            }
            let mut dependencies = vec![id];
            let resolved = world
                .get_component_by_id_as::<CollidableComponent>(id)
                .filter(|c| c.mode != CollidableMode::Sensor)
                .and_then(|c| {
                    let zone_id = world.parent_of(id)?;
                    dependencies.push(zone_id);
                    let z = world.get_component_by_id_as::<ZoneComponent>(zone_id)?;
                    let frame_id = zone_query::resolve_zone_frame(world, zone_id, z).ok();
                    // Depend on the frame even when it doesn't resolve yet
                    // (a singular world matrix): its first good pose then
                    // re-resolves this collidable.
                    if let Some(frame) =
                        frame_id.or_else(|| zone_query::zone_frame_candidate(world, zone_id, z))
                    {
                        dependencies.push(frame);
                        if z.frame_source.is_some() && framed_in_barrier(world, zone_id, frame) {
                            self.framed_in_barrier.insert(id);
                        }
                    }
                    if !c.enabled
                        || !z.enabled
                        || crate::engine::ecs::component::destroyable::zone_suppressed(
                            world, zone_id,
                        )
                    {
                        return None;
                    }
                    // The contact index has no use for what only shots hit; the
                    // projectile and zone-sweep indexes keep it.
                    if self.split_contexts && c.role == CollidableRole::HitOnly {
                        return None;
                    }
                    if c.mode == CollidableMode::Slide {
                        self.movers.insert(id, zone_id);
                        // Read-only moving geometry is queryable as an obstacle,
                        // while retaining its independent mover/response identity.
                        if c.response != CollisionResponse::ReadOnly || c.mover_only {
                            return None;
                        }
                    }
                    Some((
                        zone_id,
                        frame_id?,
                        z.shape,
                        TransformSystem::world_model(world, frame_id?)?,
                        c.friction,
                        c.mode,
                        c.response,
                    ))
                });
            if world
                .get_component_by_id_as::<CollidableComponent>(id)
                .is_some()
            {
                for &dependency in &dependencies {
                    self.dependents.entry(dependency).or_default().insert(id);
                }
                self.dependencies.insert(id, dependencies);
            }
            // A zone under a CollisionContext lives only in that context's
            // local tree; leaving or changing context removes it from the old one.
            let home = resolved
                .as_ref()
                .filter(|_| self.split_contexts)
                .and_then(|resolved| home_context(world, resolved.0));
            if let Some(previous) = self.context_of.get(&id).copied()
                && home.map(|(context, _)| context) != Some(previous)
            {
                if let Some(tree) = self.contexts.get_mut(&previous) {
                    tree.remove(id);
                }
                self.context_of.remove(&id);
            }
            if let (Some((context, context_frame)), Some(resolved)) = (home, resolved.as_ref()) {
                if let Some(index) = self.indices.remove(&id) {
                    self.surfaces.swap_remove(index);
                    if let Some(swapped) = self.surfaces.get(index) {
                        self.indices.insert(swapped.collidable, index);
                    }
                    rebuild = true;
                }
                self.upsert_context_surface(world, context, context_frame, id, *resolved);
                continue;
            }
            let Some((zone, frame_id, shape, frame, friction, motion, response)) = resolved else {
                if let Some(index) = self.indices.remove(&id) {
                    self.surfaces.swap_remove(index);
                    if let Some(swapped) = self.surfaces.get(index) {
                        self.indices.insert(swapped.collidable, index);
                    }
                    rebuild = true;
                }
                continue;
            };
            let local_mesh = super::triangle_collision::on(world, zone);
            let role = role_of(world, id);
            let existing = self.indices.get(&id).copied();
            if existing.is_some_and(|i| {
                let s = &self.surfaces[i];
                s.zone == zone
                    && s.frame_id == frame_id
                    && s.shape == shape
                    && s.frame == frame
                    && s.friction == friction
                    && s.motion == motion
                    && s.response == response
                    && s.role == role
                    && match (&s.local_mesh, &local_mesh) {
                        (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                        (None, None) => true,
                        _ => false,
                    }
            }) {
                continue;
            }
            let Some(surface) = build_surface(
                id,
                zone,
                frame_id,
                shape,
                frame,
                friction,
                motion,
                response,
                role,
                local_mesh,
                existing.map(|i| self.surfaces[i].node).unwrap_or(0),
            ) else {
                if let Some(index) = self.indices.remove(&id) {
                    self.surfaces.swap_remove(index);
                    if let Some(swapped) = self.surfaces.get(index) {
                        self.indices.insert(swapped.collidable, index);
                    }
                    rebuild = true;
                }
                continue;
            };
            if let Some(index) = existing {
                self.surfaces[index] = surface;
                changed.insert(index);
            } else {
                self.indices.insert(id, self.surfaces.len());
                self.surfaces.push(surface);
                rebuild = true;
            }
        }
        self.contexts.retain(|_, tree| !tree.surfaces.is_empty());
        if rebuild {
            self.bvh = if self.surfaces.is_empty() {
                None
            } else {
                Some(BVH::build(&mut self.surfaces))
            };
            self.rebuilds += 1;
        } else if !changed.is_empty() {
            if let Some(bvh) = &mut self.bvh {
                spatial_bvh::refit(bvh, &self.surfaces, &changed);
            }
            self.refits += 1;
        }
    }
    /// Move `id`'s stored surface to its frame's current pose, keeping
    /// everything else it resolved to. True when that was all it needed
    /// (including a mover with no surface); false when it must be
    /// re-resolved: it has no surface, or its frame lost its transform or
    /// became singular.
    fn follow_pose(
        &mut self,
        world: &World,
        id: ComponentId,
        changed: &mut HashSet<usize>,
        inverses: &mut HashMap<ComponentId, Option<Frame>>,
    ) -> bool {
        let world_frame = |frame_id| {
            TransformSystem::world_model(world, frame_id).filter(|m| mat4_inverse(*m).is_some())
        };
        if let Some(&index) = self.indices.get(&id) {
            let s = &self.surfaces[index];
            let Some(frame) = world_frame(s.frame_id) else {
                return false;
            };
            if frame == s.frame {
                return true;
            }
            let Some(surface) = build_surface(
                id,
                s.zone,
                s.frame_id,
                s.shape,
                frame,
                s.friction,
                s.motion,
                s.response,
                s.role,
                s.local_mesh.clone(),
                s.node,
            ) else {
                return false;
            };
            self.surfaces[index] = surface;
            changed.insert(index);
            return true;
        }
        if let Some(&context) = self.context_of.get(&id) {
            let Some(tree) = self.contexts.get_mut(&context) else {
                return false;
            };
            let Some(&index) = tree.indices.get(&id) else {
                return false;
            };
            let s = &tree.surfaces[index];
            // One inverse per vehicle and sync, not one per surface.
            let inverse = *inverses.entry(tree.frame).or_insert_with(|| {
                TransformSystem::world_model(world, tree.frame).and_then(mat4_inverse)
            });
            let (Some(inverse), Some(frame)) =
                (inverse, TransformSystem::world_model(world, s.frame_id))
            else {
                return false;
            };
            let local_frame = mat4_mul(inverse, frame);
            // A vehicle moving carries its surfaces: equal local poses
            // within float noise leave the context untouched.
            if frames_match(&s.frame, &local_frame, &frame) {
                return true;
            }
            if mat4_inverse(frame).is_none() {
                return false;
            }
            let Some(surface) = build_surface(
                id,
                s.zone,
                s.frame_id,
                s.shape,
                local_frame,
                s.friction,
                s.motion,
                s.response,
                s.role,
                s.local_mesh.clone(),
                0,
            ) else {
                return false;
            };
            tree.surfaces[index] = surface;
            tree.dirty = true;
            return true;
        }
        self.movers.contains_key(&id)
    }

    #[allow(clippy::type_complexity)]
    fn upsert_context_surface(
        &mut self,
        world: &World,
        context: ComponentId,
        context_frame: ComponentId,
        id: ComponentId,
        resolved: (
            ComponentId,
            ComponentId,
            CollisionShape,
            Frame,
            f32,
            CollidableMode,
            CollisionResponse,
        ),
    ) {
        let (zone, frame_id, shape, frame, friction, motion, response) = resolved;
        let tree = self.contexts.entry(context).or_insert_with(|| ContextSet {
            frame: context_frame,
            surfaces: Vec::new(),
            indices: HashMap::new(),
            bvh: None,
            dirty: true,
        });
        if tree.frame != context_frame {
            tree.frame = context_frame;
            tree.dirty = true;
        }
        let local_frame = TransformSystem::world_model(world, context_frame)
            .and_then(mat4_inverse)
            .map(|inverse| mat4_mul(inverse, frame));
        let Some(local_frame) = local_frame else {
            tree.remove(id);
            self.context_of.remove(&id);
            return;
        };
        let local_mesh = super::triangle_collision::on(world, zone);
        let role = role_of(world, id);
        let existing = tree.indices.get(&id).copied();
        // World poses are recomputed as the vehicle moves; equal local poses
        // within float noise leave the tree untouched.
        if existing.is_some_and(|i| {
            let s = &tree.surfaces[i];
            s.zone == zone
                && s.frame_id == frame_id
                && s.shape == shape
                && frames_match(&s.frame, &local_frame, &frame)
                && s.friction == friction
                && s.motion == motion
                && s.response == response
                && s.role == role
                && match (&s.local_mesh, &local_mesh) {
                    (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                    (None, None) => true,
                    _ => false,
                }
        }) {
            self.context_of.insert(id, context);
            return;
        }
        let Some(surface) = build_surface(
            id,
            zone,
            frame_id,
            shape,
            local_frame,
            friction,
            motion,
            response,
            role,
            local_mesh,
            0,
        ) else {
            tree.remove(id);
            self.context_of.remove(&id);
            return;
        };
        if let Some(index) = existing {
            tree.surfaces[index] = surface;
        } else {
            tree.indices.insert(id, tree.surfaces.len());
            tree.surfaces.push(surface);
        }
        tree.dirty = true;
        self.context_of.insert(id, context);
    }

    /// Build a large context's local BVH if it changed since its last query.
    /// Contexts nobody queries are never built; small ones never need one.
    pub fn prepare_context(&mut self, context: ComponentId) {
        if let Some(tree) = self.contexts.get_mut(&context)
            && tree.dirty
        {
            tree.bvh = if tree.surfaces.len() <= SCANNED_CONTEXT_SURFACES {
                None
            } else {
                Some(BVH::build(&mut tree.surfaces))
            };
            tree.dirty = false;
            self.rebuilds += 1;
        }
    }

    /// Every context with surfaces.
    pub(crate) fn context_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.contexts.keys().copied()
    }

    /// The frame whose local coordinates a context's surfaces use.
    pub fn context_frame(&self, context: ComponentId) -> Option<ComponentId> {
        self.contexts.get(&context).map(|tree| tree.frame)
    }

    pub fn context_surface(&self, context: ComponentId, index: usize) -> &Surface {
        &self.contexts[&context].surfaces[index]
    }

    /// Neighborhood query in a context's local coordinates; call
    /// `prepare_context` after syncing.
    pub fn context_query(
        &self,
        context: ComponentId,
        min: [f32; 3],
        max: [f32; 3],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
    ) -> u64 {
        self.context_query_roles(context, min, max, stack, out, CollidableRole::SupportOnly)
    }

    /// `query_support` in a context's local coordinates: surfaces feet may
    /// stand on (movement-only ones left out); call `prepare_context` after
    /// syncing.
    pub fn context_query_support(
        &self,
        context: ComponentId,
        min: [f32; 3],
        max: [f32; 3],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
    ) -> u64 {
        self.context_query_roles(context, min, max, stack, out, CollidableRole::MovementOnly)
    }

    fn context_query_roles(
        &self,
        context: ComponentId,
        min: [f32; 3],
        max: [f32; 3],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
        excluded: CollidableRole,
    ) -> u64 {
        out.clear();
        let Some(tree) = self.contexts.get(&context) else {
            return 0;
        };
        let query = bounds(min, max);
        // An unprepared change leaves the old tree's indices stale: scan.
        let Some(bvh) = tree.bvh.as_ref().filter(|_| !tree.dirty) else {
            out.extend(
                tree.surfaces
                    .iter()
                    .enumerate()
                    .filter(|(_, surface)| {
                        surface.role != excluded
                            && spatial_bvh::overlaps(&surface.bounds, &query)
                    })
                    .map(|(index, _)| index),
            );
            out.sort_unstable_by_key(|&i| tree.surfaces[i].collidable);
            return tree.surfaces.len() as u64;
        };
        let visits = spatial_bvh::query(bvh, &tree.surfaces, &query, stack, out);
        out.retain(|&i| tree.surfaces[i].role != excluded);
        out.sort_unstable_by_key(|&i| tree.surfaces[i].collidable);
        visits
    }

    /// Neighborhood query only: exact support/contact remains consumer-owned.
    /// Surfaces overlapping the box, for movement, sweeps and projectiles:
    /// support-only surfaces (steps drawn for feet) are left out.
    pub fn query(
        &self,
        min: [f32; 3],
        max: [f32; 3],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
    ) -> u64 {
        self.query_roles(min, max, stack, out, CollidableRole::SupportOnly)
    }

    /// Surfaces overlapping the box that feet may stand on: movement-only
    /// surfaces (a stair's fine rises for the capsule) are left out.
    pub fn query_support(
        &self,
        min: [f32; 3],
        max: [f32; 3],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
    ) -> u64 {
        self.query_roles(min, max, stack, out, CollidableRole::MovementOnly)
    }

    fn query_roles(
        &self,
        min: [f32; 3],
        max: [f32; 3],
        stack: &mut Vec<usize>,
        out: &mut Vec<usize>,
        excluded: CollidableRole,
    ) -> u64 {
        out.clear();
        let Some(bvh) = &self.bvh else {
            return 0;
        };
        let visits = spatial_bvh::query(bvh, &self.surfaces, &bounds(min, max), stack, out);
        out.retain(|&i| self.surfaces[i].role != excluded);
        out.sort_unstable_by_key(|&i| self.surfaces[i].collidable);
        visits
    }
}
fn bounds(min: [f32; 3], max: [f32; 3]) -> AABB {
    AABB::with_bounds(
        Point3::new(min[0], min[1], min[2]),
        Point3::new(max[0], max[1], max[2]),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::component::{ComponentRef, TransformComponent};
    use crate::engine::ecs::system::{CameraSystem, LightSystem, TransformOperatorSystem};
    use crate::engine::graphics::VisualWorld;

    fn surface(world: &mut World, x: f32) -> (ComponentId, ComponentId, ComponentId) {
        let frame = world.add_component(TransformComponent::new().with_position(x, 0.0, 0.0));
        let zone = world.add_component(ZoneComponent::cube([0.5; 3]));
        let collider = world.add_component(CollidableComponent::static_());
        world.add_child(frame, zone).unwrap();
        world.add_child(zone, collider).unwrap();
        propagate(world, frame);
        (frame, zone, collider)
    }
    fn propagate(world: &mut World, frame: ComponentId) {
        world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap()
            .transform
            .recompute_model();
        TransformSystem::new().transform_changed(
            world,
            &mut VisualWorld::default(),
            frame,
            &mut TransformOperatorSystem::new(),
            &mut CameraSystem::new(),
            &mut LightSystem::new(),
        );
    }
    fn neighborhood(index: &CollidableBvh, x: f32) -> Vec<ComponentId> {
        let mut result = Vec::new();
        index.query(
            [x - 0.1, -0.1, -0.1],
            [x + 0.1, 0.1, 0.1],
            &mut Vec::new(),
            &mut result,
        );
        result.into_iter().map(|i| index.surface(i).zone).collect()
    }
    #[test]
    fn movement_queries_skip_support_only_and_support_queries_skip_movement_only() {
        let mut world = World::default();
        let (_, both, _) = surface(&mut world, 0.0);
        let (_, glide, glide_collider) = surface(&mut world, 0.2);
        let (_, tread, tread_collider) = surface(&mut world, 0.4);
        world
            .get_component_by_id_as_mut::<CollidableComponent>(glide_collider)
            .unwrap()
            .role = CollidableRole::MovementOnly;
        world
            .get_component_by_id_as_mut::<CollidableComponent>(tread_collider)
            .unwrap()
            .role = CollidableRole::SupportOnly;
        let mut index = CollidableBvh::default();
        index.sync(&world);
        let zones = |support: bool| {
            let (mut stack, mut out) = (Vec::new(), Vec::new());
            if support {
                index.query_support([-1.0; 3], [1.0; 3], &mut stack, &mut out);
            } else {
                index.query([-1.0; 3], [1.0; 3], &mut stack, &mut out);
            }
            let mut zones: Vec<_> = out.iter().map(|&i| index.surface(i).zone).collect();
            zones.sort();
            zones
        };
        let mut movement = vec![both, glide];
        movement.sort();
        let mut support = vec![both, tread];
        support.sort();
        assert_eq!(zones(false), movement);
        assert_eq!(zones(true), support);
    }

    #[test]
    fn hit_only_colliders_are_there_for_shots_but_not_for_contacts() {
        let mut world = World::default();
        let (_, _, wall) = surface(&mut world, 0.0);
        let (_, _, hitbox) = surface(&mut world, 0.2);
        let mut collider = CollidableComponent::slide()
            .with_response(CollisionResponse::ReadOnly)
            .unwrap();
        collider.role = CollidableRole::HitOnly;
        *world
            .get_component_by_id_as_mut::<CollidableComponent>(hitbox)
            .unwrap() = collider;
        let found = |mut index: CollidableBvh| {
            index.sync(&world);
            let mut out = Vec::new();
            index.query([-1.0; 3], [1.0; 3], &mut Vec::new(), &mut out);
            let movers = index.movers.contains_key(&hitbox);
            let mut found: Vec<_> = out.iter().map(|&i| index.surface(i).collidable).collect();
            found.sort();
            (found, movers)
        };
        let mut both = vec![wall, hitbox];
        both.sort();
        assert_eq!(found(CollidableBvh::default()), (both, true));
        assert_eq!(found(CollidableBvh::with_contexts()), (vec![wall], false));
    }

    #[test]
    fn context_frames_match_within_the_noise_of_a_far_world_position() {
        let mut local = crate::utils::math::mat4_identity();
        let near = local;
        local[3][0] = 2.0e-4;
        let mut far = near;
        far[3][2] = 1000.0;
        assert!(!frames_match(&near, &local, &near));
        assert!(frames_match(&near, &local, &far));
        local[3][0] = 2.0e-3;
        assert!(!frames_match(&near, &local, &far));
    }

    #[test]
    fn lifecycle_updates_registry_bounds_and_reuses_unchanged_tree() {
        let mut world = World::default();
        let (frame, zone, collider) = surface(&mut world, 0.0);
        let mut index = CollidableBvh::default();
        index.sync(&world);
        assert_eq!(neighborhood(&index, 0.0), vec![zone]);
        let rebuilds = index.rebuilds;
        let refreshed = index.refreshed;
        index.sync(&world);
        assert_eq!(
            index.refreshed, refreshed,
            "unchanged index performs no geometry work"
        );
        world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap()
            .transform
            .translation[0] = 10.0;
        propagate(&mut world, frame);
        index.sync(&world);
        assert!(neighborhood(&index, 0.0).is_empty());
        assert_eq!(neighborhood(&index, 10.0), vec![zone]);
        assert_eq!(index.rebuilds, rebuilds);
        assert_eq!(index.refits, 1);
        assert_eq!(
            (index.posed, index.refreshed),
            (1, refreshed),
            "a moved frame carries its surface without re-resolving it"
        );
        world
            .get_component_by_id_as_mut::<ZoneComponent>(zone)
            .unwrap()
            .shape = CollisionShape::cube_half_extents([3.0; 3]);
        index.sync(&world);
        assert_eq!(neighborhood(&index, 12.0), vec![zone]);
        world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap()
            .enabled = false;
        index.sync(&world);
        assert!(neighborhood(&index, 10.0).is_empty());
        world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap()
            .enabled = true;
        index.sync(&world);
        assert_eq!(neighborhood(&index, 10.0), vec![zone]);
        world
            .get_component_by_id_as_mut::<ZoneComponent>(zone)
            .unwrap()
            .enabled = false;
        index.sync(&world);
        assert_eq!(index.len(), 0);
        world
            .get_component_by_id_as_mut::<ZoneComponent>(zone)
            .unwrap()
            .enabled = true;
        index.sync(&world);
        world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap()
            .mode = CollidableMode::Slide;
        world
            .get_component_by_id_as_mut::<CollidableComponent>(collider)
            .unwrap()
            .response = CollisionResponse::Slide;
        index.sync(&world);
        assert_eq!(index.len(), 0);
        assert_eq!(index.movers.get(&collider), Some(&zone));
        world.remove_component_subtree(frame).unwrap();
        index.sync(&world);
        assert!(index.movers.is_empty());
        assert!(world.collidable_ids().next().is_none());
        let (_, new_zone, _) = surface(&mut world, 0.0);
        index.sync(&world);
        assert_eq!(neighborhood(&index, 0.0), vec![new_zone]);
    }
    #[test]
    fn ancestor_reparenting_and_referenced_frames_refresh_at_current_pose() {
        let mut world = World::default();
        let (frame, zone, _) = surface(&mut world, 0.0);
        let parent = world.add_component(TransformComponent::new().with_position(20.0, 0.0, 0.0));
        let reference =
            world.add_component(TransformComponent::new().with_position(40.0, 0.0, 0.0));
        propagate(&mut world, reference);
        let mut index = CollidableBvh::default();
        index.sync(&world);
        world.add_child(parent, frame).unwrap();
        propagate(&mut world, parent);
        index.sync(&world);
        assert!(neighborhood(&index, 0.0).is_empty());
        assert_eq!(neighborhood(&index, 20.0), vec![zone]);
        let guid = world.get_component_record(reference).unwrap().guid;
        world
            .get_component_by_id_as_mut::<ZoneComponent>(zone)
            .unwrap()
            .frame_source = Some(ComponentRef::Guid(guid));
        index.sync(&world);
        assert!(neighborhood(&index, 20.0).is_empty());
        assert_eq!(neighborhood(&index, 40.0), vec![zone]);
        world
            .get_component_by_id_as_mut::<TransformComponent>(reference)
            .unwrap()
            .transform
            .translation[0] = 60.0;
        propagate(&mut world, reference);
        index.sync(&world);
        assert!(neighborhood(&index, 40.0).is_empty());
        assert_eq!(neighborhood(&index, 60.0), vec![zone]);
        world.remove_component_subtree(reference).unwrap();
        index.sync(&world);
        assert!(neighborhood(&index, 60.0).is_empty());
        world
            .get_component_by_id_as_mut::<ZoneComponent>(zone)
            .unwrap()
            .frame_source = None;
        index.sync(&world);
        assert_eq!(neighborhood(&index, 20.0), vec![zone]);
    }
    #[test]
    fn churn_elsewhere_refreshes_only_its_subtree_and_every_index_sees_changes() {
        let mut world = World::default();
        let (frame, zone, _) = surface(&mut world, 0.0);
        let mut contact = CollidableBvh::default();
        let mut projectiles = CollidableBvh::default();
        contact.sync(&world);
        projectiles.sync(&world);
        let refreshed = contact.refreshed;

        // A rocket with its own collider comes and goes elsewhere.
        let (rocket, rocket_zone, _) = surface(&mut world, 5.0);
        contact.sync(&world);
        assert_eq!(neighborhood(&contact, 5.0), vec![rocket_zone]);
        world.remove_component_subtree(rocket).unwrap();
        contact.sync(&world);
        assert!(neighborhood(&contact, 5.0).is_empty());
        assert_eq!(contact.full_refreshes, 1);
        assert_eq!(
            contact.refreshed,
            refreshed + 2,
            "only the rocket's collider re-resolved, once per sync"
        );

        // A reparent moves a collider by its ancestors alone.
        let carrier = world.add_component(TransformComponent::new().with_position(30.0, 0.0, 0.0));
        propagate(&mut world, carrier);
        world.add_child(carrier, frame).unwrap();
        propagate(&mut world, carrier);
        contact.sync(&world);
        assert_eq!(neighborhood(&contact, 30.0), vec![zone]);

        // The other index didn't sync meanwhile and still sees all of it.
        projectiles.sync(&world);
        assert_eq!(neighborhood(&projectiles, 30.0), vec![zone]);
        assert!(neighborhood(&projectiles, 0.0).is_empty());
        assert!(neighborhood(&projectiles, 5.0).is_empty());
        assert_eq!(projectiles.full_refreshes, 1);
    }
    #[test]
    fn neighborhood_matches_brute_force_with_large_and_rotated_bounds() {
        let mut world = World::default();
        for i in 0..256 {
            surface(&mut world, i as f32 * 3.0);
        }
        let (large, zone, _) = surface(&mut world, -100.0);
        world
            .get_component_by_id_as_mut::<ZoneComponent>(zone)
            .unwrap()
            .shape = CollisionShape::cube_half_extents([200.0, 0.2, 2.0]);
        world
            .get_component_by_id_as_mut::<TransformComponent>(large)
            .unwrap()
            .transform
            .rotation = crate::utils::math::quat_from_axis_angle([0.0, 1.0, 0.0], 0.2);
        propagate(&mut world, large);
        let mut index = CollidableBvh::default();
        index.sync(&world);
        for x in -20..200 {
            let min = [x as f32 - 0.2, -1.0, -1.0];
            let max = [x as f32 + 0.2, 1.0, 1.0];
            let mut found = Vec::new();
            index.query(min, max, &mut Vec::new(), &mut found);
            let actual: HashSet<_> = found.into_iter().map(|i| index.surface(i).zone).collect();
            let expected: HashSet<_> = world
                .collidable_ids()
                .filter_map(|id| {
                    let zone = world.parent_of(id)?;
                    let z = world.get_component_by_id_as::<ZoneComponent>(zone)?;
                    let frame = zone_query::resolve_zone_frame(&world, zone, z).ok()?;
                    let (lo, hi) = collision_geometry::transformed_aabb(
                        z.shape,
                        TransformSystem::world_model(&world, frame)?,
                    );
                    (0..3)
                        .all(|i| lo[i] <= max[i] && min[i] <= hi[i])
                        .then_some(zone)
                })
                .collect();
            assert_eq!(actual, expected, "query at {x}");
        }
    }
}
