//! Compact transform tree: the propagation index `TransformSystem` keeps
//! over the world's components. See docs/task/compact-transform-tree.md.
//!
//! It holds only the nodes propagation acts on: transforms, transform
//! operators, renderables, 2D/3D cameras and camera-specific anchors. Data
//! leaves and plain interior nodes are skipped; they pass their parent's
//! world through, so a node's tree parent is its nearest included ancestor.
//!
//! Nodes are stored in the order the world walk (`propagate_subtree_walk`)
//! visits them: a popped node visits all its children, then the last child's
//! subtree is processed first. A node's descendants are then one contiguous
//! range `descendants`, parents come before their children, and siblings are
//! visited before either's subtree, exactly as in the walk. `events` records
//! that order including when each special node is popped (evaluated as an
//! operator), since an operator may read a sibling visited before its pop.
//!
//! `bvh_targets` lists the BVH's possible entries, renderables and zones, in
//! walk order, so the ones below a node are one slice (`TreeNode::bvh_targets`);
//! the BVH refit queue reads it instead of walking the world below a moved
//! node. Zones are listed but are not nodes: propagation does not act on them.
//!
//! The tree is kept as one segment per world root, each with its own node,
//! event and target arrays; a node's subtree never leaves its root's segment.
//! `World` notes every component whose record changed (added, reparented,
//! children or label/GUID edited) or that was removed; on the next request
//! the tree rebuilds only the segments of the roots above those components
//! (a patch), so a rocket or effect spawned in a fight rebuilds its own few
//! nodes, not the whole scene. It rebuilds in full when too many changes
//! piled up (a scene load) or a changed node was shared between segments.
//! Patches stop once `PATCH_BUDGET` components were walked in a frame and a
//! full rebuild runs at most once a frame; past either, `range` returns
//! `None` until the next frame and the caller walks the world instead.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::engine::ecs::component::{
    Camera2DComponent, Camera3DComponent, CollidableComponent, CollidableMode,
    LayoutVisualPlacementComponent, MountableComponent, PathConstraintComponent,
    RenderableComponent, TransformComponent, TransformOperatorComponent, VelocityComponent,
    ZoneComponent,
};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::ecs::system::transform_deferral::is_barrier;
use crate::engine::update_cpu_profile::{TransformCount, transform_count};

pub(crate) const NO_PARENT: u32 = u32::MAX;
/// `index` value for a component the walk reaches more than once (a shared
/// declaration with several parents).
const SHARED: u32 = u32::MAX;
/// Marks an event as the pop of a special node rather than a visit.
pub(crate) const POP: u32 = 1 << 31;
/// World components patches may walk in one frame before the tree waits for
/// the next frame (the world walk serves meanwhile).
const PATCH_BUDGET: usize = 16_384;
/// Changes waiting past this many are dropped for a full rebuild.
const PENDING_LIMIT: usize = 8192;

pub(crate) mod flag {
    /// A `TransformComponent`.
    pub(crate) const TRANSFORM: u16 = 1 << 0;
    /// The world-tree parent is a `TransformComponent` (camera updates).
    pub(crate) const WORLD_PARENT_IS_TRANSFORM: u16 = 1 << 1;
    /// A transform with a layout visual placement child or the `__bg` label:
    /// needs `effective_local_model` and the layout traces.
    pub(crate) const LAYOUT: u16 = 1 << 2;
    /// May sit under a traced layout visual root (render-model trace).
    pub(crate) const MAY_TRACE: u16 = 1 << 3;
    /// A transform operator or camera-specific anchor: its subtree goes
    /// through the world walk, which owns operator semantics.
    pub(crate) const SPECIAL: u16 = 1 << 4;
    /// A transform-parent follower: its inherited world comes from its
    /// target, and it is skipped while that target is unresolved.
    pub(crate) const FOLLOWER: u16 = 1 << 5;
    /// A `Camera2DComponent` or `Camera3DComponent`.
    pub(crate) const CAMERA: u16 = 1 << 6;
    /// A `RenderableComponent`.
    pub(crate) const RENDERABLE: u16 = 1 << 7;
    /// Between this node and its tree parent is a `CollisionContext` with a
    /// step barrier: the physics steps leave it and all below it for after
    /// them (transform_deferral.rs). Not set on parts the steps need.
    pub(crate) const HELD: u16 = 1 << 8;
}

#[derive(Debug, Clone)]
pub(crate) struct TreeNode {
    pub(crate) id: ComponentId,
    /// Index of the nearest included ancestor (in the same segment), or
    /// `NO_PARENT`.
    pub(crate) parent: u32,
    /// World-tree parent, as the walk names it to camera updates.
    pub(crate) world_parent: Option<ComponentId>,
    pub(crate) flags: u16,
    /// This node's descendants, in walk order.
    pub(crate) descendants: Range<u32>,
    /// The events after this node's own pop up to the end of its subtree.
    pub(crate) events: Range<u32>,
    /// This node's descendant BVH targets, as indices into `bvh_targets`.
    pub(crate) bvh_targets: Range<u32>,
}

impl TreeNode {
    pub(crate) fn has(&self, flag: u16) -> bool {
        self.flags & flag != 0
    }
}

/// One world root's part of the tree. Indices in it are its own.
#[derive(Debug, Default)]
struct Segment {
    nodes: Vec<TreeNode>,
    /// Walk order: a node index for each visit, `index | POP` for each pop
    /// of a special node.
    events: Vec<u32>,
    /// Renderables and zones in walk order.
    bvh_targets: Vec<ComponentId>,
}

/// Where the walk reached a component: its segment's root and its index
/// there (`SHARED` if reached more than once).
#[derive(Debug, Clone, Copy)]
struct Entry {
    root: ComponentId,
    index: u32,
}

/// What `range` serves: the segment holding `root`, `root`'s index in it,
/// the index range of its descendants and the range of their events.
pub(crate) struct TreeRange<'a> {
    pub(crate) nodes: &'a [TreeNode],
    pub(crate) events: &'a [u32],
    pub(crate) root: usize,
    pub(crate) descendants: Range<usize>,
    pub(crate) event_range: Range<usize>,
}

#[derive(Debug, Default)]
pub(crate) struct TransformTree {
    segments: HashMap<ComponentId, Segment>,
    index: HashMap<ComponentId, Entry>,
    /// Where in the world's topology log the tree is current to; `None`
    /// asks for a full rebuild (also before the first build).
    cursor: Option<u64>,
    built_at: Option<u64>,
    rebuilt_this_frame: bool,
    /// World components walked by patches this frame.
    patched_this_frame: usize,
    /// This frame's upkeep for the frame timings: rebuilds, patches, nodes.
    upkeep: [usize; 3],
}

impl TransformTree {
    /// Report the last frame's upkeep and allow a rebuild and the patch
    /// budget in the new frame.
    pub(crate) fn begin_frame(&mut self) {
        if self.upkeep != [0; 3] {
            let [rebuilds, patches, nodes] = self.upkeep;
            crate::engine::frame_timings::add_transform_tree(rebuilds, patches, nodes);
            self.upkeep = [0; 3];
        }
        self.rebuilt_this_frame = false;
        self.patched_this_frame = 0;
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.segments.values().all(|segment| segment.nodes.is_empty())
    }

    /// `root`'s segment, its index there and the ranges of its descendants
    /// and their events, if the tree can serve it: current, or brought up to
    /// date now (see the module docs), and `root` is reached exactly once by
    /// the walk.
    pub(crate) fn range(&mut self, world: &World, root: ComponentId) -> Option<TreeRange<'_>> {
        if !self.current(world) {
            transform_count(TransformCount::TreeFallbacks, 1);
            return None;
        }
        let (segment, index) = self.node(root)?;
        let node = &segment.nodes[index];
        Some(TreeRange {
            nodes: &segment.nodes,
            events: &segment.events,
            root: index,
            descendants: node.descendants.start as usize..node.descendants.end as usize,
            event_range: node.events.start as usize..node.events.end as usize,
        })
    }

    /// The BVH targets (renderables and zones) at or below `root` (`root`
    /// itself first if it is a renderable), if the tree can serve `root` as
    /// in `range`.
    pub(crate) fn bvh_targets_at_or_below(
        &mut self,
        world: &World,
        root: ComponentId,
    ) -> Option<(Option<ComponentId>, &[ComponentId])> {
        if !self.current(world) {
            return None;
        }
        let (segment, index) = self.node(root)?;
        let node = &segment.nodes[index];
        let own = node.has(flag::RENDERABLE).then_some(node.id);
        let below = node.bvh_targets.start as usize..node.bvh_targets.end as usize;
        Some((own, &segment.bvh_targets[below]))
    }

    /// True when the tree matches `world`, patching or rebuilding it if this
    /// frame's allowance isn't spent.
    fn current(&mut self, world: &World) -> bool {
        if self.built_at == Some(world.query_revision()) {
            return true;
        }
        let patched = match self.cursor.and_then(|cursor| world.topology_changes_since(cursor)) {
            Some(changes) if changes.len() > PENDING_LIMIT => false,
            Some(_) if self.patched_this_frame >= PATCH_BUDGET => return false,
            Some(changes) => self.patch(world, changes),
            None => false,
        };
        if !patched {
            if self.rebuilt_this_frame {
                return false;
            }
            self.rebuild(world);
            self.rebuilt_this_frame = true;
        }
        self.cursor = Some(world.topology_cursor());
        self.built_at = Some(world.query_revision());
        true
    }

    /// `root`'s segment and index there if the walk reaches it exactly once.
    fn node(&self, root: ComponentId) -> Option<(&Segment, usize)> {
        let entry = self.index.get(&root)?;
        if entry.index == SHARED {
            return None;
        }
        Some((self.segments.get(&entry.root)?, entry.index as usize))
    }

    /// Rebuild every segment.
    fn rebuild(&mut self, world: &World) {
        self.segments.clear();
        self.index.clear();
        let mut visited = 0;
        for root in world.world_roots() {
            let segment = Segment::build(world, root, &mut self.index, &mut visited);
            self.segments.insert(root, segment);
        }
        self.upkeep[0] += 1;
        self.upkeep[2] += visited;
        transform_count(TransformCount::TreeRebuilds, 1);
    }

    /// Rebuild the segments of the world roots above `changes` (and drop
    /// those of roots that were removed or gained a parent). False when that
    /// can't be done locally: a node of a dropped segment was shared with
    /// another, so the caller rebuilds everything.
    fn patch(&mut self, world: &World, changes: &[ComponentId]) -> bool {
        let mut dirty = HashSet::new();
        let mut climbed = HashSet::new();
        let mut stack = Vec::new();
        for &id in changes {
            let alive = world.get_component_record(id).is_some();
            if self.segments.contains_key(&id) && (!alive || world.parents_of(id).next().is_some()) {
                dirty.insert(id);
            }
            if !alive {
                continue;
            }
            // Every root above `id` (a shared declaration has several).
            stack.push(id);
            while let Some(node) = stack.pop() {
                if !climbed.insert(node) {
                    continue;
                }
                let before = stack.len();
                stack.extend(world.parents_of(node));
                if stack.len() == before {
                    dirty.insert(node);
                }
            }
        }
        for root in &dirty {
            let Some(segment) = self.segments.remove(root) else {
                continue;
            };
            for node in &segment.nodes {
                match self.index.get(&node.id) {
                    Some(entry) if entry.index == SHARED => return false,
                    Some(entry) if entry.root == *root => {
                        self.index.remove(&node.id);
                    }
                    _ => {}
                }
            }
        }
        let mut visited = 0;
        for root in dirty {
            if world.get_component_record(root).is_none() || world.parents_of(root).next().is_some() {
                continue;
            }
            let segment = Segment::build(world, root, &mut self.index, &mut visited);
            self.segments.insert(root, segment);
        }
        self.patched_this_frame += visited.max(1);
        self.upkeep[1] += 1;
        self.upkeep[2] += visited;
        transform_count(TransformCount::TreePatches, 1);
        true
    }
}

impl Segment {
    /// The segment of world root `root`, in the world walk's order, adding
    /// its nodes to `index` and the components it walks to `visited`.
    fn build(
        world: &World,
        root: ComponentId,
        index: &mut HashMap<ComponentId, Entry>,
        visited: &mut usize,
    ) -> Self {
        enum Step {
            /// Visit `node`'s children, then their subtrees.
            Pop {
                node: ComponentId,
                /// Segment index of `node` if it is included, else of its
                /// nearest included ancestor.
                parent: u32,
                /// Segment index of `node` itself if it is included.
                own: Option<u32>,
                may_trace: bool,
                /// The nearest held node at or above it.
                held: Option<u32>,
            },
            /// `node`'s subtree is done.
            Close(u32),
        }
        let mut segment = Segment::default();
        let mut stack = Vec::new();
        let mut pending = Vec::new();
        *visited += 1;
        let (own, may_trace) = match segment.include(world, index, root, root, None, NO_PARENT, false) {
            Some(own) => (Some(own), segment.nodes[own as usize].has(flag::MAY_TRACE)),
            None => (None, false),
        };
        stack.push(Step::Pop {
            node: root,
            parent: own.unwrap_or(NO_PARENT),
            own,
            may_trace,
            held: None,
        });
        while let Some(step) = stack.pop() {
            let (node, parent, own, may_trace, held) = match step {
                Step::Close(at) => {
                    let ends = segment.ends();
                    let node = &mut segment.nodes[at as usize];
                    node.descendants.end = ends.0;
                    node.events.end = ends.1;
                    node.bvh_targets.end = ends.2;
                    continue;
                }
                Step::Pop {
                    node,
                    parent,
                    own,
                    may_trace,
                    held,
                } => (node, parent, own, may_trace, held),
            };
            if let Some(at) = own {
                if segment.nodes[at as usize].has(flag::SPECIAL) {
                    segment.events.push(at | POP);
                }
                let starts = segment.ends();
                let node = &mut segment.nodes[at as usize];
                node.descendants.start = starts.0;
                node.events.start = starts.1;
                node.bvh_targets.start = starts.2;
                stack.push(Step::Close(at));
            }
            let child_may_trace = may_trace || is_visual_root(world, node);
            let children = world.children_of(node);
            *visited += children.len();
            pending.clear();
            for &child in children {
                let own = segment.include(world, index, root, child, Some(node), parent, child_may_trace);
                let child_held = own
                    .filter(|&at| segment.nodes[at as usize].has(flag::HELD))
                    .or(held);
                if let Some(at) = child_held
                    && needed_by_steps(world, child)
                {
                    segment.release(at);
                }
                // As in the walk: a leaf that is not an operator is done.
                if world.children_of(child).is_empty() && !is_operator(world, child) {
                    if let Some(at) = own {
                        let ends = segment.ends();
                        let node = &mut segment.nodes[at as usize];
                        node.descendants = ends.0..ends.0;
                        node.events = ends.1..ends.1;
                        node.bvh_targets = ends.2..ends.2;
                    }
                    continue;
                }
                pending.push(Step::Pop {
                    node: child,
                    parent: own.unwrap_or(parent),
                    own,
                    may_trace: child_may_trace,
                    held: child_held,
                });
            }
            stack.append(&mut pending);
        }
        segment
    }

    /// Whether a step barrier lies between a node under `world_parent` and its
    /// tree parent, with nothing on the way that a physics step moves.
    fn behind_barrier(&self, world: &World, world_parent: Option<ComponentId>, parent: u32) -> bool {
        let stop = (parent != NO_PARENT).then(|| self.nodes[parent as usize].id);
        let mut found = false;
        let mut cursor = world_parent;
        while let Some(node) = cursor.filter(|&node| Some(node) != stop) {
            if needed_by_steps(world, node) {
                return false;
            }
            found |= is_barrier(world, node);
            cursor = world.parent_of(node);
        }
        found
    }

    /// Something a physics step needs is below `at`: nothing above it can be
    /// held back.
    fn release(&mut self, mut at: u32) {
        while at != NO_PARENT {
            let node = &mut self.nodes[at as usize];
            node.flags &= !flag::HELD;
            at = node.parent;
        }
    }

    /// Current lengths of the node, event and target arrays.
    fn ends(&self) -> (u32, u32, u32) {
        (
            self.nodes.len() as u32,
            self.events.len() as u32,
            self.bvh_targets.len() as u32,
        )
    }

    /// Append `node` if propagation acts on it; returns its index.
    #[allow(clippy::too_many_arguments)]
    fn include(
        &mut self,
        world: &World,
        index: &mut HashMap<ComponentId, Entry>,
        root: ComponentId,
        node: ComponentId,
        world_parent: Option<ComponentId>,
        parent: u32,
        may_trace: bool,
    ) -> Option<u32> {
        let transform = world.get_component_by_id_as::<TransformComponent>(node).is_some();
        let operator = world.get_component_by_id_as::<TransformOperatorComponent>(node);
        let follower = operator.and_then(|operator| operator.parent_settings()).is_some();
        let camera = world.get_component_by_id_as::<Camera2DComponent>(node).is_some()
            || world.get_component_by_id_as::<Camera3DComponent>(node).is_some();
        let renderable = world.get_component_by_id_as::<RenderableComponent>(node).is_some();
        let special = operator.is_some() || is_camera_anchor(world, node);
        if !(transform || special || camera || renderable) {
            // A zone moves with its frame like a renderable; list it for BVH
            // refits without making it a node.
            if world.get_component_by_id_as::<ZoneComponent>(node).is_some() {
                self.bvh_targets.push(node);
            }
            return None;
        }
        let mut flags: u16 = 0;
        let mut set = |condition: bool, bit: u16| {
            if condition {
                flags |= bit;
            }
        };
        set(transform, flag::TRANSFORM);
        set(
            world_parent.is_some_and(|parent| {
                world.get_component_by_id_as::<TransformComponent>(parent).is_some()
            }),
            flag::WORLD_PARENT_IS_TRANSFORM,
        );
        set(transform && is_visual_root(world, node), flag::LAYOUT);
        set(may_trace, flag::MAY_TRACE);
        set(special, flag::SPECIAL);
        set(follower, flag::FOLLOWER);
        set(camera, flag::CAMERA);
        set(renderable, flag::RENDERABLE);
        set(
            self.behind_barrier(world, world_parent, parent) && !needed_by_steps(world, node),
            flag::HELD,
        );
        let (at, event, targets) = self.ends();
        self.nodes.push(TreeNode {
            id: node,
            parent,
            world_parent,
            flags,
            descendants: at..at,
            events: event..event,
            bvh_targets: targets..targets,
        });
        self.events.push(at);
        if renderable {
            self.bvh_targets.push(node);
        }
        index
            .entry(node)
            .and_modify(|existing| existing.index = SHARED)
            .or_insert(Entry { root, index: at });
        Some(at)
    }
}

/// Components the physics steps move, or whose world pose they read.
fn needed_by_steps(world: &World, node: ComponentId) -> bool {
    world.get_component_by_id_as::<VelocityComponent>(node).is_some()
        || world.get_component_by_id_as::<PathConstraintComponent>(node).is_some()
        || world.get_component_by_id_as::<MountableComponent>(node).is_some()
        || world
            .get_component_by_id_as::<CollidableComponent>(node)
            .is_some_and(|collidable| collidable.mode == CollidableMode::Slide)
}

fn is_operator(world: &World, node: ComponentId) -> bool {
    world
        .get_component_by_id_as::<TransformOperatorComponent>(node)
        .is_some()
}

/// A node with a camera-specific operator child; `evaluate_operator` acts
/// on it even though it is not an operator itself.
fn is_camera_anchor(world: &World, node: ComponentId) -> bool {
    world.children_of(node).iter().any(|&child| {
        world
            .get_component_by_id_as::<TransformOperatorComponent>(child)
            .and_then(|operator| operator.camera_settings())
            .is_some()
    })
}

/// What `trace_render_model_handoff` stops at when looking for a traced
/// root: a node with a layout visual placement child, or labelled `__bg`.
fn is_visual_root(world: &World, node: ComponentId) -> bool {
    world.component_label(node) == Some("__bg")
        || world.children_of(node).iter().any(|&child| {
            world
                .get_component_by_id_as::<LayoutVisualPlacementComponent>(child)
                .is_some()
        })
}

#[cfg(test)]
mod tests {
    use super::{NO_PARENT, POP, TransformTree};
    use crate::engine::ecs::{ComponentId, World};
    use crate::engine::ecs::component::{
        PointLightComponent, RenderableComponent, TransformComponent, TransformOperatorComponent,
        ZoneComponent,
    };

    #[test]
    fn bvh_targets_below_a_node_match_a_world_walk() {
        let mut world = World::default();
        let root = world.add_component(TransformComponent::new());
        let arm = world.add_component(TransformComponent::new());
        let interior = world.add_component(PointLightComponent::new());
        let fork = world.add_component(TransformOperatorComponent::fork_trs());
        let tip = world.add_component(TransformComponent::new());
        let [on_root, leaf, under_interior, under_fork, on_tip, outside] =
            [(); 6].map(|_| world.add_component(RenderableComponent::cube()));
        let zone = world.add_component(ZoneComponent::cube([0.5, 0.5, 0.5]));
        for (parent, child) in [
            (root, on_root),
            (root, arm),
            (arm, leaf),
            (arm, interior),
            (interior, under_interior),
            (arm, fork),
            (fork, under_fork),
            (fork, tip),
            (tip, on_tip),
            (arm, zone),
        ] {
            world.add_child(parent, child).unwrap();
        }
        let _ = outside;
        let walk = |from| {
            let mut found = Vec::new();
            let mut stack = vec![from];
            while let Some(node) = stack.pop() {
                if world.get_component_by_id_as::<RenderableComponent>(node).is_some()
                    || world.get_component_by_id_as::<ZoneComponent>(node).is_some()
                {
                    found.push(node);
                }
                stack.extend_from_slice(world.children_of(node));
            }
            found.sort();
            found
        };
        let mut tree = TransformTree::default();
        for from in [root, arm, fork, tip, on_tip] {
            let (own, below) = tree.bvh_targets_at_or_below(&world, from).unwrap();
            let mut listed: Vec<_> = own.into_iter().chain(below.iter().copied()).collect();
            listed.sort();
            assert_eq!(listed, walk(from), "BVH targets at or below {from:?}");
        }
        assert_eq!(walk(arm).len(), 5);
    }

    /// Each descendant with its tree parent and flags, the events, and the
    /// BVH targets: what the tree serves for `id`, by component ids, so trees
    /// built differently compare.
    type Served = (Vec<(ComponentId, Option<ComponentId>, u16)>, Vec<(ComponentId, bool)>, Vec<ComponentId>);

    fn served(tree: &mut TransformTree, world: &World, id: ComponentId) -> Option<Served> {
        let range = tree.range(world, id)?;
        let nodes = range.nodes;
        let parent = |at: u32| (at != NO_PARENT).then(|| nodes[at as usize].id);
        let below = nodes[range.descendants.clone()]
            .iter()
            .map(|node| (node.id, parent(node.parent), node.flags))
            .collect();
        let events = range.events[range.event_range.clone()]
            .iter()
            .map(|&event| (nodes[(event & !POP) as usize].id, event & POP != 0))
            .collect();
        let (own, targets) = tree.bvh_targets_at_or_below(world, id)?;
        let targets = own.into_iter().chain(targets.iter().copied()).collect();
        Some((below, events, targets))
    }

    /// `tree` (patched) serves every component exactly as a fresh full
    /// rebuild does. `tree` is asked first so it takes the noted changes.
    fn assert_matches_rebuild(tree: &mut TransformTree, world: &World) {
        let ids: Vec<_> = world.all_components().collect();
        for id in ids {
            let patched = served(tree, world, id);
            let fresh = served(&mut TransformTree::default(), world, id);
            assert_eq!(patched, fresh, "patched tree differs from a rebuild at {id:?}");
        }
    }

    /// A transform under `parent` with a renderable child; returns the transform.
    fn limb(world: &mut World, parent: ComponentId) -> ComponentId {
        let t = world.add_component(TransformComponent::new());
        let r = world.add_component(RenderableComponent::cube());
        world.add_child(parent, t).unwrap();
        world.add_child(t, r).unwrap();
        t
    }

    #[test]
    fn patches_serve_what_a_full_rebuild_does() {
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        let other = world.add_component(TransformComponent::new());
        let mut arms = Vec::new();
        for _ in 0..4 {
            let arm = limb(&mut world, scene);
            limb(&mut world, arm);
            arms.push(arm);
        }
        let hinge = world.add_component(TransformOperatorComponent::fork_trs());
        world.add_child(arms[0], hinge).unwrap();
        limb(&mut world, hinge);
        let moved = limb(&mut world, other);
        limb(&mut world, moved);
        let zone = world.add_component(ZoneComponent::cube([0.5, 0.5, 0.5]));
        world.add_child(other, zone).unwrap();

        let mut tree = TransformTree::default();
        assert_matches_rebuild(&mut tree, &world);
        assert_eq!(tree.upkeep[0], 1, "the first build is a full one");

        // A spawned effect: a new root with a few nodes.
        let effect = world.add_component(TransformComponent::new());
        limb(&mut world, effect);
        assert_matches_rebuild(&mut tree, &world);
        // Spawned under the scene, deep in an arm.
        limb(&mut world, arms[2]);
        assert_matches_rebuild(&mut tree, &world);
        // Moved from one root to another, and a root that gains a parent.
        world.add_child(arms[1], moved).unwrap();
        world.add_child(scene, effect).unwrap();
        assert_matches_rebuild(&mut tree, &world);
        // Removed: a subtree in the middle and a whole root.
        world.remove_component_subtree(arms[3]).unwrap();
        world.remove_component_subtree(other).unwrap();
        assert_matches_rebuild(&mut tree, &world);
        // A label that makes a layout visual root.
        world.get_component_record_mut(arms[0]).unwrap().name = "__bg".into();
        assert_matches_rebuild(&mut tree, &world);
        // Detached into its own root.
        world.set_parent(moved, None).unwrap();
        assert_matches_rebuild(&mut tree, &world);

        assert_eq!(tree.upkeep[0], 1, "every later change was a patch");
        assert!(tree.upkeep[1] >= 6);
    }

    #[test]
    fn a_new_root_walks_only_its_own_nodes() {
        let mut world = World::default();
        let scene = world.add_component(TransformComponent::new());
        for _ in 0..50 {
            let arm = limb(&mut world, scene);
            limb(&mut world, arm);
        }
        let mut tree = TransformTree::default();
        assert!(tree.range(&world, scene).is_some());
        let built = tree.upkeep[2];
        assert!(built > 200);

        let effect = world.add_component(TransformComponent::new());
        limb(&mut world, effect);
        assert!(tree.range(&world, effect).is_some());
        assert_eq!(tree.upkeep[1], 1);
        assert!(tree.upkeep[2] - built <= 3, "walked {} for a 3-node root", tree.upkeep[2] - built);
        // The scene's segment was left alone and still serves.
        assert!(tree.range(&world, scene).is_some());
        assert_eq!(tree.upkeep[1], 1);
    }
}
