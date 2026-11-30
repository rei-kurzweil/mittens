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
//! The tree is rebuilt when `World::query_revision` changes, at most once
//! per frame; while it is stale after that rebuild, `range` returns `None`
//! and the caller walks the world instead.

use std::collections::HashMap;
use std::ops::Range;

use crate::engine::ecs::component::{
    Camera2DComponent, Camera3DComponent, LayoutVisualPlacementComponent, RenderableComponent,
    TransformComponent, TransformOperatorComponent, ZoneComponent,
};
use crate::engine::ecs::{ComponentId, World};
use crate::engine::update_cpu_profile::{TransformCount, transform_count};

pub(crate) const NO_PARENT: u32 = u32::MAX;
/// `index` value for a component the walk reaches more than once (a shared
/// declaration with several parents).
const SHARED: u32 = u32::MAX;
/// Marks an event as the pop of a special node rather than a visit.
pub(crate) const POP: u32 = 1 << 31;

pub(crate) mod flag {
    /// A `TransformComponent`.
    pub(crate) const TRANSFORM: u8 = 1 << 0;
    /// The world-tree parent is a `TransformComponent` (camera updates).
    pub(crate) const WORLD_PARENT_IS_TRANSFORM: u8 = 1 << 1;
    /// A transform with a layout visual placement child or the `__bg` label:
    /// needs `effective_local_model` and the layout traces.
    pub(crate) const LAYOUT: u8 = 1 << 2;
    /// May sit under a traced layout visual root (render-model trace).
    pub(crate) const MAY_TRACE: u8 = 1 << 3;
    /// A transform operator or camera-specific anchor: its subtree goes
    /// through the world walk, which owns operator semantics.
    pub(crate) const SPECIAL: u8 = 1 << 4;
    /// A transform-parent follower: its inherited world comes from its
    /// target, and it is skipped while that target is unresolved.
    pub(crate) const FOLLOWER: u8 = 1 << 5;
    /// A `Camera2DComponent` or `Camera3DComponent`.
    pub(crate) const CAMERA: u8 = 1 << 6;
    /// A `RenderableComponent`.
    pub(crate) const RENDERABLE: u8 = 1 << 7;
}

#[derive(Debug, Clone)]
pub(crate) struct TreeNode {
    pub(crate) id: ComponentId,
    /// Index of the nearest included ancestor, or `NO_PARENT`.
    pub(crate) parent: u32,
    /// World-tree parent, as the walk names it to camera updates.
    pub(crate) world_parent: Option<ComponentId>,
    pub(crate) flags: u8,
    /// This node's descendants, in walk order.
    pub(crate) descendants: Range<u32>,
    /// The events after this node's own pop up to the end of its subtree.
    pub(crate) events: Range<u32>,
    /// This node's descendant BVH targets, as indices into `bvh_targets`.
    pub(crate) bvh_targets: Range<u32>,
}

impl TreeNode {
    pub(crate) fn has(&self, flag: u8) -> bool {
        self.flags & flag != 0
    }
}

#[derive(Debug, Default)]
pub(crate) struct TransformTree {
    nodes: Vec<TreeNode>,
    /// Walk order: a node index for each visit, `index | POP` for each pop
    /// of a special node.
    events: Vec<u32>,
    /// Renderables and zones in walk order.
    bvh_targets: Vec<ComponentId>,
    index: HashMap<ComponentId, u32>,
    built_at: Option<u64>,
    rebuilt_this_frame: bool,
}

impl TransformTree {
    /// Allow one rebuild in the new frame.
    pub(crate) fn begin_frame(&mut self) {
        self.rebuilt_this_frame = false;
    }

    pub(crate) fn nodes(&self) -> &[TreeNode] {
        &self.nodes
    }

    pub(crate) fn events(&self) -> &[u32] {
        &self.events
    }

    /// Index of `root`, the index range of its descendants and the range of
    /// their events, if the tree can serve it: current, or rebuilt now (once
    /// per frame), and `root` is reached exactly once by the walk.
    pub(crate) fn range(
        &mut self,
        world: &World,
        root: ComponentId,
    ) -> Option<(usize, Range<usize>, Range<usize>)> {
        if !self.current(world) {
            transform_count(TransformCount::TreeFallbacks, 1);
            return None;
        }
        let index = self.node_index(root)?;
        let node = &self.nodes[index];
        Some((
            index as usize,
            node.descendants.start as usize..node.descendants.end as usize,
            node.events.start as usize..node.events.end as usize,
        ))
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
        let node = &self.nodes[self.node_index(root)?];
        let own = node.has(flag::RENDERABLE).then_some(node.id);
        let below = node.bvh_targets.start as usize..node.bvh_targets.end as usize;
        Some((own, &self.bvh_targets[below]))
    }

    /// True when the tree matches `world`, rebuilding it if this frame's
    /// rebuild is not spent.
    fn current(&mut self, world: &World) -> bool {
        if self.built_at == Some(world.query_revision()) {
            return true;
        }
        if self.rebuilt_this_frame {
            return false;
        }
        self.rebuild(world);
        self.rebuilt_this_frame = true;
        true
    }

    /// `root`'s index if the walk reaches it exactly once.
    fn node_index(&self, root: ComponentId) -> Option<usize> {
        let index = *self.index.get(&root)?;
        (index != SHARED).then_some(index as usize)
    }

    fn rebuild(&mut self, world: &World) {
        enum Step {
            /// Visit `node`'s children, then their subtrees.
            Pop {
                node: ComponentId,
                /// Tree index of `node` if it is included, else of its
                /// nearest included ancestor.
                parent: u32,
                /// Tree index of `node` itself if it is included.
                own: Option<u32>,
                may_trace: bool,
            },
            /// `node`'s subtree is done.
            Close(u32),
        }
        self.nodes.clear();
        self.events.clear();
        self.bvh_targets.clear();
        self.index.clear();
        let mut stack = Vec::new();
        for root in world.world_roots() {
            let (own, may_trace) = match self.include(world, root, None, NO_PARENT, false) {
                Some(index) => (Some(index), self.nodes[index as usize].has(flag::MAY_TRACE)),
                None => (None, false),
            };
            stack.push(Step::Pop {
                node: root,
                parent: own.unwrap_or(NO_PARENT),
                own,
                may_trace,
            });
            while let Some(step) = stack.pop() {
                let (node, parent, own, may_trace) = match step {
                    Step::Close(index) => {
                        let ends = self.ends();
                        let node = &mut self.nodes[index as usize];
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
                    } => (node, parent, own, may_trace),
                };
                if let Some(index) = own {
                    if self.nodes[index as usize].has(flag::SPECIAL) {
                        self.events.push(index | POP);
                    }
                    let starts = self.ends();
                    let node = &mut self.nodes[index as usize];
                    node.descendants.start = starts.0;
                    node.events.start = starts.1;
                    node.bvh_targets.start = starts.2;
                    stack.push(Step::Close(index));
                }
                let child_may_trace = may_trace || is_visual_root(world, node);
                let children = world.children_of(node);
                let mut pending = Vec::with_capacity(children.len());
                for &child in children {
                    let own = self.include(world, child, Some(node), parent, child_may_trace);
                    // As in the walk: a leaf that is not an operator is done.
                    if world.children_of(child).is_empty() && !is_operator(world, child) {
                        if let Some(index) = own {
                            let ends = self.ends();
                            let node = &mut self.nodes[index as usize];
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
                    });
                }
                stack.extend(pending);
            }
        }
        self.built_at = Some(world.query_revision());
        transform_count(TransformCount::TreeRebuilds, 1);
    }

    /// Current lengths of the node, event and renderable arrays.
    fn ends(&self) -> (u32, u32, u32) {
        (
            self.nodes.len() as u32,
            self.events.len() as u32,
            self.bvh_targets.len() as u32,
        )
    }

    /// Append `node` if propagation acts on it; returns its index.
    fn include(
        &mut self,
        world: &World,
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
        let mut flags: u8 = 0;
        let mut set = |condition: bool, bit: u8| {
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
        let (index, event, targets) = self.ends();
        self.nodes.push(TreeNode {
            id: node,
            parent,
            world_parent,
            flags,
            descendants: index..index,
            events: event..event,
            bvh_targets: targets..targets,
        });
        self.events.push(index);
        if renderable {
            self.bvh_targets.push(node);
        }
        self.index
            .entry(node)
            .and_modify(|existing| *existing = SHARED)
            .or_insert(index);
        Some(index)
    }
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
    use super::TransformTree;
    use crate::engine::ecs::World;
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
}
