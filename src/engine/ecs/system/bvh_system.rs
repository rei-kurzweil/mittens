use crate::engine::ecs::ComponentId;
use crate::engine::ecs::World;
use crate::engine::ecs::component::RenderableComponent;
use crate::engine::ecs::component::{BoundsComponent, RaycastableComponent, ZoneComponent};
use crate::engine::ecs::system::TransformSystem;
use crate::engine::graphics::VisualWorld;
use crate::engine::graphics::primitives::{CpuMeshHandle, TransformMatrix};
use crate::engine::user_input::InputState;
use bvh::aabb::{AABB, Bounded};
use bvh::bounding_hierarchy::BHShape;
use bvh::bvh::BVH;
use bvh::bvh::BVHNode;
use bvh::ray::Ray;
use bvh::{Point3, Vector3};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::time::Instant;

#[path = "raycast_context.rs"]
mod context;

/// The raycast BVH. Its entries are raycast targets: raycastable renderables
/// (bounded by their mesh) and raycastable zones (a Zone with an enabled
/// direct `Raycastable` child, bounded by its analytic shape). Both are
/// stored the same way; the raycast narrow phase tells them apart.
#[derive(Debug, Default)]
pub struct BvhSystem {
    shapes: Vec<RenderableAabb>,
    bvh: Option<BVH>,

    /// Map ECS ComponentId -> shape index in `shapes`.
    index_by_component: HashMap<ComponentId, usize>,

    /// Targets that were registered this frame (via command flush).
    pending_add: Vec<ComponentId>,

    /// Targets whose AABBs need updating due to transform propagation.
    pending_refit: HashSet<ComponentId>,

    /// Zone entries whose frame comes from `frame_source` rather than an
    /// ancestor: a moved ancestor does not list them, so they refit on every
    /// flush.
    sourced_zones: HashSet<ComponentId>,

    /// Shape indices that need refitting in the BVH.
    pending_refit_shape_indices: HashSet<usize>,

    /// True when shapes were added/removed and we need a full rebuild.
    dirty_rebuild: bool,

    /// Moved targets and time, summed over flushes since `take_flush_totals`
    /// (a frame flushes more than once).
    flush_totals: (usize, std::time::Duration),

    /// Targets under a RaycastContext, kept in its frame's coordinates
    /// instead of in `shapes` (raycast_context.rs).
    contexts: context::RaycastContexts,

    /// Per moved transform, the targets below it a move changes: entries in
    /// the world index, and context targets whose context doesn't ride the
    /// move (`queue_moved_targets`). The transform tree lists every renderable
    /// and zone below a node; most aren't entries.
    moved_cache: HashMap<ComponentId, Vec<ComponentId>>,
    /// The world topology and index membership `moved_cache` was built for.
    moved_cache_key: (u64, u64),
    /// Bumped whenever a target joins or leaves the index or a context.
    membership: u64,
}

/// What a BVH entry is, recorded when it is added so queries hand it back
/// without a component lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetKind {
    /// A raycastable renderable, tested against its mesh.
    Renderable,
    /// A raycastable zone, tested against its analytic shape.
    Zone,
}

#[derive(Debug, Clone)]
struct RenderableAabb {
    component: ComponentId,
    kind: TargetKind,
    aabb: AABB,
    node_index: usize,
}

impl RenderableAabb {
    fn new(component: ComponentId, min: [f32; 3], max: [f32; 3]) -> Self {
        let min = Point3::new(min[0], min[1], min[2]);
        let max = Point3::new(max[0], max[1], max[2]);
        Self {
            component,
            kind: TargetKind::Renderable,
            aabb: AABB::with_bounds(min, max),
            node_index: 0,
        }
    }
}

impl Bounded for RenderableAabb {
    fn aabb(&self) -> AABB {
        self.aabb
    }
}

impl BHShape for RenderableAabb {
    fn set_bh_node_index(&mut self, index: usize) {
        self.node_index = index;
    }

    fn bh_node_index(&self) -> usize {
        self.node_index
    }
}

impl BvhSystem {
    pub(crate) fn debug_grid_raycast_enabled() -> bool {
        static ENABLED: OnceLock<bool> = OnceLock::new();
        *ENABLED.get_or_init(|| {
            matches!(
                std::env::var("MITTENS_DEBUG_GRID_RAYCAST")
                    .unwrap_or_default()
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
    }

    /// Actual stored broad-phase bounds, rather than recomputed expected bounds.
    pub(crate) fn debug_renderable_bounds(
        &self,
        component: ComponentId,
    ) -> Option<([f32; 3], [f32; 3])> {
        let shape = self.shapes.get(*self.index_by_component.get(&component)?)?;
        Some((
            [shape.aabb.min.x, shape.aabb.min.y, shape.aabb.min.z],
            [shape.aabb.max.x, shape.aabb.max.y, shape.aabb.max.z],
        ))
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
                &self.shapes,
                |i| super::bvh_snapshot_mesh::in_scope(world, self.shapes[i].component, roots),
                |_, _, _| {},
                out,
            );
        }
    }

    pub fn has_index(&self) -> bool {
        self.bvh.is_some() || !self.contexts.is_empty()
    }

    fn profile_spatial_enabled() -> bool {
        static ENABLED: OnceLock<bool> = OnceLock::new();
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

    pub(crate) fn renderable_is_raycastable(world: &World, renderable_cid: ComponentId) -> bool {
        Self::find_raycastable_for_renderable(world, renderable_cid).is_some()
    }

    /// The enabled `Raycastable` directly under `zone`, which makes it a
    /// raycast target. Unlike renderables, zones do not inherit a marker from
    /// an ancestor; they opt in one by one.
    pub(crate) fn zone_raycastable(world: &World, zone: ComponentId) -> Option<RaycastableComponent> {
        world.get_component_by_id_as::<ZoneComponent>(zone)?;
        world
            .children_of(zone)
            .iter()
            .find_map(|&child| world.get_component_by_id_as::<RaycastableComponent>(child))
            .copied()
            .filter(|marker| marker.enable)
    }

    fn target_is_raycastable(world: &World, cid: ComponentId) -> bool {
        if world.get_component_by_id_as::<ZoneComponent>(cid).is_some() {
            Self::zone_raycastable(world, cid).is_some()
        } else {
            Self::renderable_is_raycastable(world, cid)
        }
    }

    /// Return the `RaycastableComponent` governing a renderable (enabled only).
    ///
    /// Checks children of the renderable first (common panel topology), then walks ancestors.
    pub(crate) fn find_raycastable_for_renderable(
        world: &World,
        renderable_cid: ComponentId,
    ) -> Option<RaycastableComponent> {
        if crate::engine::ecs::component::destroyable::zone_suppressed(world, renderable_cid) {
            return None;
        }
        // Raycastable is commonly authored as a sidecar of a transform/layout node rather
        // than as a structural ancestor of the renderable generated for that node's Style.
        // Treat an immediate child marker as belonging to its owner at every ancestry level.
        // Nearest owner still wins, so a row can override its containing panel.
        let mut owner = Some(renderable_cid);
        let mut governing = None;
        let mut inherited_priority = 0;
        while let Some(component_id) = owner {
            if let Some(rc) = raycastable_marker_on_node(world, component_id) {
                if governing.is_none() {
                    if !rc.enable {
                        return None;
                    }
                    governing = Some(rc);
                }
                if rc.enable {
                    inherited_priority = inherited_priority.max(rc.interaction_priority);
                }
            }
            owner = world.parent_of(component_id);
        }

        governing.map(|mut rc| {
            // A close control owns enable/pointer-event behavior, while a containing interaction
            // layer can raise its priority over scene geometry.
            rc.interaction_priority = inherited_priority;
            rc
        })
    }

    pub fn queue_renderable_added(&mut self, component: ComponentId) {
        if self.index_by_component.contains_key(&component) || self.contexts.contains(component) {
            return;
        }
        if self.pending_add.contains(&component) {
            return;
        }
        self.pending_add.push(component);
    }

    /// Add or drop `zone` as a BVH entry after its `Raycastable` marker
    /// changed.
    pub(crate) fn queue_zone_changed(&mut self, world: &World, zone: ComponentId) {
        if Self::zone_raycastable(world, zone).is_some() {
            self.queue_renderable_added(zone);
        } else {
            self.queue_renderable_removed(zone);
        }
    }

    pub fn queue_renderable_removed(&mut self, component: ComponentId) {
        // If it's still pending add (not committed to shapes yet), just drop it.
        self.pending_add.retain(|&c| c != component);
        self.pending_refit.remove(&component);
        self.sourced_zones.remove(&component);
        if self.contexts.remove(component) {
            self.membership += 1;
            return;
        }

        let Some(index) = self.index_by_component.remove(&component) else {
            return;
        };
        self.membership += 1;

        // Remove by swap_remove to keep O(1).
        let last_index = self.shapes.len().saturating_sub(1);
        self.shapes.swap_remove(index);
        if index != last_index {
            // We swapped some other shape into `index`; fix its index mapping.
            if let Some(swapped) = self.shapes.get(index) {
                self.index_by_component.insert(swapped.component, index);
            }
        }

        self.dirty_rebuild = true;
        self.pending_refit_shape_indices.clear();
    }

    /// Queue targets (renderables and zones) for BVH refit, such as those the
    /// transform tree lists below a moved node. Ones that are not entries are
    /// skipped at flush.
    pub(crate) fn queue_targets(&mut self, targets: impl IntoIterator<Item = ComponentId>) {
        let mut queued = 0;
        for target in targets {
            queued += 1;
            self.pending_refit.insert(target);
        }
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::BvhNodes,
            queued,
        );
    }

    /// As `queue_targets`, for the targets below `moved`, a transform that
    /// moved, queueing only those the move changes: entries in the world
    /// index, and targets in a RaycastContext whose frame isn't `moved` or
    /// below it (those keep their local bounds: a moving vehicle refits
    /// nothing in its context). The selection is cached per moved transform
    /// until the world's topology or the index's membership changes, so a
    /// vehicle moving every frame queues its few entries directly, not every
    /// renderable and zone it holds.
    pub(crate) fn queue_moved_targets(
        &mut self,
        world: &World,
        moved: ComponentId,
        targets: impl IntoIterator<Item = ComponentId>,
    ) {
        let key = (world.query_revision(), self.membership);
        if self.moved_cache_key != key {
            self.moved_cache.clear();
            self.moved_cache_key = key;
        }
        if !self.moved_cache.contains_key(&moved) {
            let mut riding = None;
            let changed = targets
                .into_iter()
                .filter(|&target| {
                    self.index_by_component.contains_key(&target)
                        || (self.contexts.contains(target)
                            && !self.contexts.rides(world, moved, target, &mut riding))
                })
                .collect();
            self.moved_cache.insert(moved, changed);
        }
        let changed = &self.moved_cache[&moved];
        self.pending_refit.extend(changed.iter().copied());
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::BvhNodes,
            changed.len(),
        );
    }

    /// Queue all renderables and zones under the given transform subtree for
    /// BVH refit, walking the world below it.
    pub fn queue_transform_subtree(&mut self, world: &World, transform_root: ComponentId) {
        let mut riding = None;
        let mut stack = vec![transform_root];
        let mut visited = 0;
        while let Some(node) = stack.pop() {
            visited += 1;
            if (world
                .get_component_by_id_as::<RenderableComponent>(node)
                .is_some()
                || world.get_component_by_id_as::<ZoneComponent>(node).is_some())
                && !self.contexts.rides(world, transform_root, node, &mut riding)
            {
                self.pending_refit.insert(node);
            }
            stack.extend_from_slice(world.children_of(node));
        }
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::BvhNodes,
            visited,
        );
    }

    fn placeholder_aabb() -> AABB {
        // Far away and tiny so it won't get hit.
        let p = 1.0e9_f32;
        AABB::with_bounds(
            Point3::new(p, p, p),
            Point3::new(p + 0.001, p + 0.001, p + 0.001),
        )
    }

    fn compute_aabb_for_target(world: &World, cid: ComponentId) -> Option<AABB> {
        Self::compute_aabb_in(world, cid, None)
    }

    /// A target's bounds in world space, or with `to_space` in that space
    /// (a raycast context's frame).
    fn compute_aabb_in(
        world: &World,
        cid: ComponentId,
        to_space: Option<TransformMatrix>,
    ) -> Option<AABB> {
        let into = |m: TransformMatrix| match to_space {
            Some(to_space) => crate::utils::math::mat4_mul(to_space, m),
            None => m,
        };
        if world.get_component_by_id_as::<ZoneComponent>(cid).is_some() {
            let (shape, frame) =
                crate::engine::ecs::system::zone_query::zone_shape_frame(world, cid).ok()?;
            let frame = into(frame);
            let (min, max) =
                crate::engine::ecs::system::collision_geometry::transformed_aabb(shape, frame);
            return Some(AABB::with_bounds(
                Point3::new(min[0], min[1], min[2]),
                Point3::new(max[0], max[1], max[2]),
            ));
        }
        let r = world.get_component_by_id_as::<RenderableComponent>(cid)?;
        let model = into(TransformSystem::world_model(world, cid)?);

        if let Some(local) = world.children_of(cid).iter().find_map(|&child| {
            world
                .get_component_by_id_as::<BoundsComponent>(child)
                .map(|bounds| bounds.local)
        }) {
            let world_bounds = local.transformed(model);
            return Some(AABB::with_bounds(
                Point3::new(
                    world_bounds.min[0],
                    world_bounds.min[1],
                    world_bounds.min[2],
                ),
                Point3::new(
                    world_bounds.max[0],
                    world_bounds.max[1],
                    world_bounds.max[2],
                ),
            ));
        }

        // Use base mesh so UV-baked variants (text glyphs) still behave like their primitive.
        let mesh = r.renderable.base_mesh;
        let (min, max) = aabb_from_world_matrix_for_mesh(mesh, model)?;

        Some(AABB::with_bounds(
            Point3::new(min[0], min[1], min[2]),
            Point3::new(max[0], max[1], max[2]),
        ))
    }

    fn rebuild_from_shapes(&mut self) {
        if self.shapes.is_empty() {
            self.bvh = None;
            return;
        }

        // Build the BVH in-place (sets node indices on shapes).
        self.bvh = Some(BVH::build(&mut self.shapes));
    }

    /// Refresh ancestor bounds without changing the BVH topology. `bvh 0.7`'s
    /// rotation-based `optimize` can panic when several moving leaves cause a
    /// queued ancestor's depth to change during the same optimization sweep.
    fn refit_changed_shapes(bvh: &mut BVH, shapes: &[RenderableAabb], changed: &HashSet<usize>) {
        super::spatial_bvh::refit(bvh, shapes, changed);
    }

    /// Targets (renderables and zones) in the index.
    pub fn target_count(&self) -> usize {
        self.shapes.len()
    }

    /// Targets kept in RaycastContexts, out of the world index.
    pub fn context_target_count(&self) -> usize {
        self.contexts.len()
    }

    /// Moved targets (refitted, or rebuilt with the rest) and time, summed
    /// over every flush since the last call, for profiles.
    pub fn take_flush_totals(&mut self) -> (usize, std::time::Duration) {
        std::mem::take(&mut self.flush_totals)
    }

    /// Apply any queued add/remove/refit requests.
    ///
    /// Intended to be called once after `CommandQueue::flush` completes.
    pub fn flush_pending(&mut self, world: &World) {
        let started = Instant::now();
        let moved = self.pending_refit.len() + self.sourced_zones.len();
        self.apply_pending(world);
        self.contexts.finish_flush(world);
        self.flush_totals.0 += moved;
        self.flush_totals.1 += started.elapsed();
    }

    fn apply_pending(&mut self, world: &World) {
        let profile = Self::profile_spatial_enabled();
        let started = profile.then(Instant::now);
        let queued_adds = self.pending_add.len();
        let queued_refits = self.pending_refit.len();
        let rebuilding = self.dirty_rebuild || queued_adds > 0;
        // Commit pending adds.
        let mut added_world = false;
        if !self.pending_add.is_empty() {
            for cid in std::mem::take(&mut self.pending_add) {
                if self.index_by_component.contains_key(&cid) {
                    continue;
                }

                if !Self::target_is_raycastable(world, cid) {
                    if Self::debug_grid_raycast_enabled() {
                        eprintln!(
                            "grid_raycast_trace phase=bvh_add_rejected renderable={cid:?} reason=no_enabled_marker"
                        );
                    }
                    continue;
                }

                let kind = if world.get_component_by_id_as::<ZoneComponent>(cid).is_some() {
                    TargetKind::Zone
                } else {
                    TargetKind::Renderable
                };
                if self.contexts.contains(cid) {
                    continue;
                }
                self.membership += 1;
                if self.contexts.add(world, cid, kind) {
                    continue;
                }
                added_world = true;

                let aabb = Self::compute_aabb_for_target(world, cid)
                    .unwrap_or_else(Self::placeholder_aabb);

                if Self::debug_grid_raycast_enabled() {
                    eprintln!(
                        "grid_raycast_trace phase=bvh_add renderable={cid:?} bounds={aabb:?} computed_bounds={}",
                        Self::compute_aabb_for_target(world, cid).is_some()
                    );
                }
                if world
                    .get_component_by_id_as::<ZoneComponent>(cid)
                    .is_some_and(|zone| zone.frame_source.is_some())
                {
                    self.sourced_zones.insert(cid);
                }
                let idx = self.shapes.len();
                let mut shape = RenderableAabb {
                    component: cid,
                    kind,
                    aabb,
                    node_index: 0,
                };
                // If we already have a BVH, this will be overwritten by rebuild.
                shape.set_bh_node_index(0);

                self.shapes.push(shape);
                self.index_by_component.insert(cid, idx);
            }

            self.dirty_rebuild |= added_world;
        }

        // Update AABBs for moved targets.
        self.pending_refit.extend(self.sourced_zones.iter().copied());
        if !self.pending_refit.is_empty() {
            let moved = std::mem::take(&mut self.pending_refit);
            for cid in moved {
                if self.contexts.contains(cid) {
                    self.contexts.refit(world, cid);
                    continue;
                }
                let Some(&shape_index) = self.index_by_component.get(&cid) else {
                    continue;
                };

                // If the renderable or zone disappeared, drop it.
                if world
                    .get_component_by_id_as::<RenderableComponent>(cid)
                    .is_none()
                    && world.get_component_by_id_as::<ZoneComponent>(cid).is_none()
                {
                    self.queue_renderable_removed(cid);
                    continue;
                }

                let new_aabb = Self::compute_aabb_for_target(world, cid)
                    .unwrap_or_else(Self::placeholder_aabb);

                if let Some(s) = self.shapes.get_mut(shape_index) {
                    s.aabb = new_aabb;
                    self.pending_refit_shape_indices.insert(shape_index);
                }
            }
        }

        // Rebuild if topology changed.
        if self.dirty_rebuild {
            // If any shapes were removed via swap_remove, their indices changed; safest is to
            // refit nothing and rebuild.
            self.pending_refit_shape_indices.clear();
            self.rebuild_from_shapes();
            self.dirty_rebuild = false;
            if let Some(started) = started {
                let line = format!(
                    "[spatial-profile][bvh] shapes={} add={} refit={} rebuild=true elapsed_ms={:.3}",
                    self.shapes.len(),
                    queued_adds,
                    queued_refits,
                    started.elapsed().as_secs_f64() * 1000.0
                );
                eprintln!("{line}");
                crate::utils::profile_log::append("spatial-profile", &line);
            }
            return;
        }

        // Otherwise, update the existing BVH's AABBs without rotating nodes.
        if !self.pending_refit_shape_indices.is_empty() {
            match self.bvh.as_mut() {
                None => {
                    self.rebuild_from_shapes();
                }
                Some(bvh) => {
                    Self::refit_changed_shapes(
                        bvh,
                        &self.shapes,
                        &self.pending_refit_shape_indices,
                    );
                }
            }
            self.pending_refit_shape_indices.clear();
        }

        if let Some(started) = started
            && (queued_adds > 0 || queued_refits > 0 || rebuilding)
        {
            let line = format!(
                "[spatial-profile][bvh] shapes={} add={} refit={} rebuild={} elapsed_ms={:.3}",
                self.shapes.len(),
                queued_adds,
                queued_refits,
                rebuilding,
                started.elapsed().as_secs_f64() * 1000.0
            );
            eprintln!("{line}");
            crate::utils::profile_log::append("spatial-profile", &line);
        }
    }

    pub fn raycast_renderables(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
    ) -> Option<(ComponentId, f32)> {
        let Some(bvh) = &self.bvh else {
            return None;
        };

        let origin = Point3::new(origin[0], origin[1], origin[2]);
        let dir = Vector3::new(dir[0], dir[1], dir[2]);
        let ray = Ray::new(origin, dir);

        let candidates = bvh.traverse(&ray, &self.shapes);

        let mut best: Option<(ComponentId, f32)> = None;
        for s in candidates {
            let min = [s.aabb.min.x, s.aabb.min.y, s.aabb.min.z];
            let max = [s.aabb.max.x, s.aabb.max.y, s.aabb.max.z];

            let Some(t) = ray_aabb(
                [origin.x, origin.y, origin.z],
                [dir.x, dir.y, dir.z],
                min,
                max,
            ) else {
                continue;
            };

            if t < 0.0 || t > max_distance {
                continue;
            }

            match best {
                None => best = Some((s.component, t)),
                Some((_, bt)) if t < bt => best = Some((s.component, t)),
                _ => {}
            }
        }

        best
    }

    /// Return ray/AABB hit candidates (sorted by ascending t), renderables and
    /// zones alike.
    ///
    /// This is intended to support narrow-phase hit tests that may reject the closest AABB hit
    /// and need to fall through to the next-best candidates.
    pub fn raycast_renderables_candidates(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
        limit: usize,
    ) -> Vec<(ComponentId, f32)> {
        self.raycast_target_candidates(origin, dir, max_distance, limit)
            .into_iter()
            .map(|(component, t, _)| (component, t))
            .collect()
    }

    /// As `raycast_target_candidates`, adding the targets of every raycast
    /// context whose reach zone holds `origin` (sorted together by t).
    pub(crate) fn raycast_target_candidates_in(
        &self,
        world: &World,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
    ) -> Vec<(ComponentId, f32, TargetKind)> {
        let mut hits = self.raycast_target_candidates(origin, dir, max_distance, 0);
        if !self.contexts.is_empty() {
            self.contexts
                .candidates(world, origin, dir, max_distance, &mut hits);
            hits.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        }
        hits
    }

    /// As `raycast_renderables_candidates`, with each entry's kind.
    pub(crate) fn raycast_target_candidates(
        &self,
        origin: [f32; 3],
        dir: [f32; 3],
        max_distance: f32,
        limit: usize,
    ) -> Vec<(ComponentId, f32, TargetKind)> {
        let Some(bvh) = &self.bvh else {
            return Vec::new();
        };

        let origin_p = Point3::new(origin[0], origin[1], origin[2]);
        let dir_v = Vector3::new(dir[0], dir[1], dir[2]);
        let ray = Ray::new(origin_p, dir_v);

        let candidates = bvh.traverse(&ray, &self.shapes);

        let mut hits: Vec<(ComponentId, f32, TargetKind)> = Vec::new();
        for s in candidates {
            let min = [s.aabb.min.x, s.aabb.min.y, s.aabb.min.z];
            let max = [s.aabb.max.x, s.aabb.max.y, s.aabb.max.z];

            let Some(t) = ray_aabb(origin, dir, min, max) else {
                continue;
            };

            if !t.is_finite() || t < 0.0 || t > max_distance {
                continue;
            }
            hits.push((s.component, t, s.kind));
        }

        hits.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        if limit > 0 && hits.len() > limit {
            hits.truncate(limit);
        }
        hits
    }

    pub fn query_point(&self, point: [f32; 3]) -> Vec<ComponentId> {
        let Some(bvh) = &self.bvh else {
            return Vec::new();
        };

        if self.shapes.is_empty() || bvh.nodes.is_empty() {
            return Vec::new();
        }

        let p = Point3::new(point[0], point[1], point[2]);

        let mut hits = Vec::new();
        let mut stack = vec![0usize];
        while let Some(node_index) = stack.pop() {
            match bvh.nodes[node_index] {
                BVHNode::Node {
                    child_l_index,
                    child_l_aabb,
                    child_r_index,
                    child_r_aabb,
                    ..
                } => {
                    if child_l_aabb.contains(&p) {
                        stack.push(child_l_index);
                    }
                    if child_r_aabb.contains(&p) {
                        stack.push(child_r_index);
                    }
                }
                BVHNode::Leaf { shape_index, .. } => {
                    if let Some(s) = self.shapes.get(shape_index) {
                        if s.aabb.contains(&p) {
                            hits.push(s.component);
                        }
                    }
                }
            }
        }

        hits
    }

    pub fn query_aabb(&self, min: [f32; 3], max: [f32; 3]) -> Vec<ComponentId> {
        let Some(bvh) = &self.bvh else {
            return Vec::new();
        };

        if self.shapes.is_empty() || bvh.nodes.is_empty() {
            return Vec::new();
        }

        let query = AABB::with_bounds(
            Point3::new(min[0], min[1], min[2]),
            Point3::new(max[0], max[1], max[2]),
        );

        let mut hits = Vec::new();
        let mut stack = vec![0usize];
        while let Some(node_index) = stack.pop() {
            match bvh.nodes[node_index] {
                BVHNode::Node {
                    child_l_index,
                    child_l_aabb,
                    child_r_index,
                    child_r_aabb,
                    ..
                } => {
                    if aabb_overlap_bvh(&query, &child_l_aabb) {
                        stack.push(child_l_index);
                    }
                    if aabb_overlap_bvh(&query, &child_r_aabb) {
                        stack.push(child_r_index);
                    }
                }
                BVHNode::Leaf { shape_index, .. } => {
                    if let Some(s) = self.shapes.get(shape_index) {
                        if aabb_overlap_bvh(&query, &s.aabb) {
                            hits.push(s.component);
                        }
                    }
                }
            }
        }

        hits
    }
}

fn raycastable_marker_on_node(
    world: &World,
    component_id: ComponentId,
) -> Option<RaycastableComponent> {
    world
        .get_component_by_id_as::<RaycastableComponent>(component_id)
        .copied()
        .or_else(|| {
            world.children_of(component_id).iter().find_map(|&child| {
                world
                    .get_component_by_id_as::<RaycastableComponent>(child)
                    .copied()
            })
        })
}

fn aabb_overlap_bvh(a: &AABB, b: &AABB) -> bool {
    !(a.max.x < b.min.x
        || a.min.x > b.max.x
        || a.max.y < b.min.y
        || a.min.y > b.max.y
        || a.max.z < b.min.z
        || a.min.z > b.max.z)
}

impl crate::engine::ecs::system::System for BvhSystem {
    fn tick(
        &mut self,
        world: &mut World,
        _visuals: &mut VisualWorld,
        _input: &InputState,
        _dt_sec: f32,
    ) {
        self.flush_pending(world);
    }
}

fn aabb_from_world_matrix_for_mesh(
    mesh: CpuMeshHandle,
    m: TransformMatrix,
) -> Option<([f32; 3], [f32; 3])> {
    let local = crate::engine::graphics::bounds::mesh_local_aabb(mesh)?;
    let world = local.transformed(m);
    Some((world.min, world.max))
}

fn ray_aabb(
    origin: [f32; 3],
    dir: [f32; 3],
    aabb_min: [f32; 3],
    aabb_max: [f32; 3],
) -> Option<f32> {
    // Slab test. Returns nearest positive t.
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;

    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        let min = aabb_min[axis];
        let max = aabb_max[axis];

        if d.abs() < 1e-6 {
            if o < min || o > max {
                return None;
            }
            continue;
        }

        let inv_d = 1.0 / d;
        let mut t0 = (min - o) * inv_d;
        let mut t1 = (max - o) * inv_d;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        tmin = tmin.max(t0);
        tmax = tmax.min(t1);
        if tmax < tmin {
            return None;
        }
    }

    if tmin >= 0.0 {
        Some(tmin)
    } else if tmax >= 0.0 {
        Some(tmax)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{BvhSystem, RenderableAabb};
    use crate::engine::ecs::World;
    use crate::engine::ecs::component::{
        BoundsComponent, RaycastableComponent, RenderableComponent, TransformComponent,
    };
    use crate::engine::graphics::bounds::Aabb;
    use crate::engine::graphics::primitives::{CpuMeshHandle, MaterialHandle, Renderable};
    use bvh::ray::Ray;
    use bvh::{Point3, Vector3};
    use std::collections::HashSet;

    #[test]
    fn refit_moving_raycastables_keeps_queries_current() {
        let mut bvh_system = BvhSystem::default();
        let mut world = World::default();
        for index in 0..8 {
            let component = world.add_component(TransformComponent::new());
            let x = index as f32 * 10.0;
            bvh_system.shapes.push(RenderableAabb::new(
                component,
                [x, 0.0, 0.0],
                [x + 1.0, 1.0, 1.0],
            ));
        }
        bvh_system.rebuild_from_shapes();

        for step in 0..32 {
            let shift = if step % 2 == 0 { 100.0 } else { 0.0 };
            for &index in &[0, 7] {
                let x = index as f32 * 10.0 + shift;
                bvh_system.shapes[index].aabb = bvh::aabb::AABB::with_bounds(
                    Point3::new(x, 0.0, 0.0),
                    Point3::new(x + 1.0, 1.0, 1.0),
                );
            }
            BvhSystem::refit_changed_shapes(
                bvh_system.bvh.as_mut().unwrap(),
                &bvh_system.shapes,
                &HashSet::from([0, 7]),
            );

            for &index in &[0, 3, 7] {
                let x = index as f32 * 10.0 + if index == 3 { 0.0 } else { shift };
                let ray = Ray::new(Point3::new(x + 0.5, 0.5, -5.0), Vector3::new(0.0, 0.0, 1.0));
                let hits = bvh_system
                    .bvh
                    .as_ref()
                    .unwrap()
                    .traverse(&ray, &bvh_system.shapes);
                assert_eq!(hits.len(), 1, "step {step}, shape {index}");
                assert_eq!(hits[0].component, bvh_system.shapes[index].component);
            }
        }
    }

    #[test]
    fn imported_renderable_uses_cached_local_bounds() {
        let mut world = World::default();
        let mut pose = TransformComponent::new().with_position(2.0, 3.0, 4.0);
        // This fixture bypasses normal propagation; BVH reads the cached world pose.
        pose.transform.set_matrix_world(pose.transform.model);
        let transform = world.add_component(pose);
        let renderable = world.add_component(RenderableComponent::new(Renderable::new(
            CpuMeshHandle(999),
            MaterialHandle::TOON_MESH,
        )));
        let bounds = world.add_component(BoundsComponent::new(Aabb {
            min: [-1.0, -2.0, -3.0],
            max: [1.0, 2.0, 3.0],
        }));
        let _ = world.add_child(transform, renderable);
        let _ = world.add_child(renderable, bounds);

        let aabb = BvhSystem::compute_aabb_for_target(&world, renderable)
            .expect("cached imported bounds should produce a BVH shape");
        assert_eq!([aabb.min.x, aabb.min.y, aabb.min.z], [1.0, 1.0, 1.0]);
        assert_eq!([aabb.max.x, aabb.max.y, aabb.max.z], [3.0, 5.0, 7.0]);
    }

    #[test]
    fn transform_raycastable_sidecar_governs_generated_descendant_renderable() {
        let mut world = World::default();
        let panel_row = world.add_component(TransformComponent::new());
        let raycastable = world.add_component(RaycastableComponent::click_only());
        let generated_style_transform = world.add_component(TransformComponent::new());
        let generated_background = world.add_component(RenderableComponent::cube());
        world.add_child(panel_row, raycastable).unwrap();
        world
            .add_child(panel_row, generated_style_transform)
            .unwrap();
        world
            .add_child(generated_style_transform, generated_background)
            .unwrap();

        let governing = BvhSystem::find_raycastable_for_renderable(&world, generated_background)
            .expect("panel row sidecar should govern its generated background");
        assert_eq!(
            governing.pointer_events,
            crate::engine::ecs::component::PointerEvents::ClickOnly
        );
    }

    #[test]
    fn nearest_raycastable_sidecar_can_disable_parent_opt_in() {
        let mut world = World::default();
        let panel = world.add_component(TransformComponent::new());
        let panel_raycastable = world.add_component(RaycastableComponent::enabled());
        let marker = world.add_component(TransformComponent::new());
        let marker_raycastable = world.add_component(RaycastableComponent::disabled());
        let renderable = world.add_component(RenderableComponent::cube());
        world.add_child(panel, panel_raycastable).unwrap();
        world.add_child(panel, marker).unwrap();
        world.add_child(marker, marker_raycastable).unwrap();
        world.add_child(marker, renderable).unwrap();

        assert!(BvhSystem::find_raycastable_for_renderable(&world, renderable).is_none());
    }

    #[test]
    fn nearest_control_inherits_containing_interaction_layer_priority() {
        let mut world = World::default();
        let panel = world.add_component(TransformComponent::new());
        let panel_layer =
            world.add_component(RaycastableComponent::enabled().with_interaction_priority(100));
        let row = world.add_component(TransformComponent::new());
        let row_click = world.add_component(RaycastableComponent::click_only());
        let renderable = world.add_component(RenderableComponent::cube());
        world.add_child(panel, panel_layer).unwrap();
        world.add_child(panel, row).unwrap();
        world.add_child(row, row_click).unwrap();
        world.add_child(row, renderable).unwrap();

        let governing = BvhSystem::find_raycastable_for_renderable(&world, renderable).unwrap();
        assert_eq!(
            governing.pointer_events,
            crate::engine::ecs::component::PointerEvents::ClickOnly
        );
        assert_eq!(governing.interaction_priority, 100);
    }
}
