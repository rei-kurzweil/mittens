use crate::engine::ecs::ComponentId;
use crate::engine::ecs::World;
use crate::engine::ecs::component::{
    Camera2DComponent, Camera3DComponent, LayoutBoundsComponent, LayoutVisualPlacementComponent,
    RenderableComponent, TransformComponent, TransformOperatorComponent,
};
use crate::engine::ecs::system::System;
use crate::engine::ecs::system::TransformOperatorSystem;
use crate::engine::ecs::system::bounds_system::BoundsSystem;
use crate::engine::ecs::system::transform_tree::{POP, TransformTree, TreeNode, TreeRange, flag};
use crate::engine::graphics::VisualWorld;
use crate::engine::graphics::primitives::InstanceHandle;
use crate::engine::transform::{TransformMatrix, TransformTrs, TransformTrsError};
use crate::engine::user_input::InputState;

/// System responsible for
/// syncing `TransformComponent` changes into `VisualWorld`.
/// applying side effects to direct children of transforms
/// and calculating world matrices for descendant transform components.
///
/// Key points:
/// - A `TransformComponent` can parent other transforms to form groups.
/// - Instances in `VisualWorld` are created per `RenderableComponent` under transforms.
#[derive(Debug, Default)]
pub struct TransformSystem {
    /// Propagation index over the world (docs/task/compact-transform-tree.md).
    tree: TransformTree,
    /// Tests compare range propagation against the world walk.
    #[cfg(test)]
    pub(crate) world_walk_only: bool,
}

/// Which per-child steps can apply to a node. The world walk checks
/// everything; the tree knows from its flags which steps can't apply.
#[derive(Debug, Clone, Copy)]
struct ChildSteps {
    follower: bool,
    layout: bool,
    camera: bool,
    renderable: bool,
    may_trace: bool,
    /// It only catches up with its CollisionContext's frame
    /// (`transform_deferral::settling`).
    rode: bool,
}

/// Where the world walk starts: a node to pop, or a node the caller already
/// evaluated, with the children it outputs.
#[derive(Debug)]
enum WalkStart {
    Node(ComponentId, TransformMatrix),
    Evaluated {
        node: ComponentId,
        world: TransformMatrix,
        children: Vec<ComponentId>,
    },
}

impl ChildSteps {
    const ALL: Self = Self {
        follower: true,
        layout: true,
        camera: true,
        renderable: true,
        may_trace: true,
        rode: false,
    };

    fn for_node(node: &TreeNode) -> Self {
        Self {
            follower: node.has(flag::FOLLOWER),
            layout: node.has(flag::LAYOUT),
            camera: node.has(flag::CAMERA),
            renderable: node.has(flag::RENDERABLE),
            may_trace: node.has(flag::MAY_TRACE),
            rode: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformAccessError {
    NotTransform(ComponentId),
    InvalidWorldMatrix(TransformTrsError),
    InvalidDesiredTrs(TransformTrsError),
    UnresolvedTransformParent(ComponentId),
    TransformOperatorOwned(ComponentId),
    SingularEffectiveParent(ComponentId),
    InvalidLocalMatrix(TransformTrsError),
}

impl std::fmt::Display for TransformAccessError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotTransform(component) => {
                write!(formatter, "component {component:?} is not a transform")
            }
            Self::InvalidWorldMatrix(error) => {
                write!(formatter, "invalid world transform: {error}")
            }
            Self::InvalidDesiredTrs(error) => write!(formatter, "invalid desired TRS: {error}"),
            Self::UnresolvedTransformParent(component) => write!(
                formatter,
                "transform-parent boundary {component:?} has no resolved target"
            ),
            Self::TransformOperatorOwned(component) => write!(
                formatter,
                "world transform for {component:?} is owned by a transform operator boundary"
            ),
            Self::SingularEffectiveParent(component) => write!(
                formatter,
                "effective parent of transform {component:?} is not invertible"
            ),
            Self::InvalidLocalMatrix(error) => {
                write!(
                    formatter,
                    "world pose cannot be represented as local TRS: {error}"
                )
            }
        }
    }
}

impl std::error::Error for TransformAccessError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidWorldMatrix(error)
            | Self::InvalidDesiredTrs(error)
            | Self::InvalidLocalMatrix(error) => Some(error),
            Self::NotTransform(_)
            | Self::UnresolvedTransformParent(_)
            | Self::TransformOperatorOwned(_)
            | Self::SingularEffectiveParent(_) => None,
        }
    }
}

impl TransformSystem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Allow the transform tree one rebuild this frame.
    pub fn begin_frame(&mut self) {
        self.tree.begin_frame();
    }

    /// The BVH targets (renderables and zones) at or below `root` (`root`
    /// itself first if it is a renderable), from the transform tree; `None`
    /// when the tree can't serve `root`, and the caller walks the world.
    pub(crate) fn bvh_targets_at_or_below(
        &mut self,
        world: &World,
        root: ComponentId,
    ) -> Option<(Option<ComponentId>, &[ComponentId])> {
        #[cfg(test)]
        if self.world_walk_only {
            return None;
        }
        self.tree.bvh_targets_at_or_below(world, root)
    }

    fn mat4_identity() -> TransformMatrix {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn mat4_mul(a: TransformMatrix, b: TransformMatrix) -> TransformMatrix {
        let mut out = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                out[c][r] =
                    a[0][r] * b[c][0] + a[1][r] * b[c][1] + a[2][r] * b[c][2] + a[3][r] * b[c][3];
            }
        }
        out
    }

    pub(super) fn effective_local_model(
        world: &World,
        transform_id: ComponentId,
        authored_local: TransformMatrix,
    ) -> TransformMatrix {
        let placements: Vec<[f32; 3]> = world
            .children_of(transform_id)
            .iter()
            .filter_map(|&child| {
                world
                    .get_component_by_id_as::<LayoutVisualPlacementComponent>(child)
                    .map(|placement| placement.translation_parent_local)
            })
            .collect();
        debug_assert!(
            placements.len() <= 1,
            "a transform may have at most one layout visual placement"
        );
        let Some([x, y, z]) = placements.first().copied() else {
            return authored_local;
        };
        let translation = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, y, z, 1.0],
        ];
        Self::mat4_mul(translation, authored_local)
    }

    fn nearest_transform_self_or_ancestor(world: &World, cid: ComponentId) -> Option<ComponentId> {
        if world
            .get_component_by_id_as::<TransformComponent>(cid)
            .is_some()
        {
            return Some(cid);
        }
        let mut cur = cid;
        while let Some(parent) = world.parent_of(cur) {
            if world
                .get_component_by_id_as::<TransformComponent>(parent)
                .is_some()
            {
                return Some(parent);
            }
            cur = parent;
        }
        None
    }

    /// Recompute world matrices below `root_node` from `inherited_world` and
    /// push them to cameras and renderables. Uses the transform tree's range
    /// for `root_node` when it can, else walks the world.
    fn propagate_subtree(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        root_node: ComponentId,
        inherited_world: TransformMatrix,
        transform_operator: &mut TransformOperatorSystem,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
    ) {
        #[cfg(test)]
        let use_tree = !self.world_walk_only;
        // MITTENS_TRANSFORM_WALK=1 propagates by walking the world instead of
        // the compact tree, for comparison.
        #[cfg(not(test))]
        let use_tree = {
            static WALK: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            !*WALK.get_or_init(|| std::env::var("MITTENS_TRANSFORM_WALK").is_ok_and(|v| v == "1"))
        };
        let range = if use_tree { self.tree.range(world, root_node) } else { None };
        let Some(TreeRange {
            nodes,
            events: tree_events,
            root,
            descendants,
            event_range,
        }) = range
        else {
            Self::propagate_subtree_walk(
                world,
                visuals,
                root_node,
                inherited_world,
                transform_operator,
                camera_system,
            );
            return;
        };

        let root_world = if nodes[root].has(flag::SPECIAL) {
            match Self::evaluate_special(world, transform_operator, root_node, inherited_world) {
                Ok(world_for_children) => world_for_children,
                Err(start) => {
                    Self::walk(world, visuals, start, transform_operator, camera_system);
                    return;
                }
            }
        } else {
            inherited_world
        };

        // What each descendant passes to its children. Parents are visited
        // before their children, and a special node is evaluated at its pop
        // event, which comes before its children's visits, as in the walk.
        #[derive(Clone, Copy)]
        enum Passed {
            /// Skipped (unresolved follower) or handed to the walk: so is its
            /// subtree.
            None,
            /// A special node visited but not yet popped.
            Pending(TransformMatrix),
            Ready(TransformMatrix),
        }
        let base = descendants.start;
        let mut passed = vec![Passed::None; descendants.len()];
        let mut visited = 0;
        let holding = super::transform_deferral::holding();
        // After held steps: which descendants are at or below a held node.
        let settling = super::transform_deferral::settling();
        let mut rode = vec![false; if settling { descendants.len() } else { 0 }];
        for &event in &tree_events[event_range] {
            let index = (event & !POP) as usize;
            if event & POP != 0 {
                if let Passed::Pending(next_world) = passed[index - base] {
                    passed[index - base] = match Self::evaluate_special(
                        world,
                        transform_operator,
                        nodes[index].id,
                        next_world,
                    ) {
                        Ok(world_for_children) => Passed::Ready(world_for_children),
                        Err(start) => {
                            Self::walk(world, visuals, start, transform_operator, camera_system);
                            Passed::None
                        }
                    };
                }
                continue;
            }
            let node = &nodes[index];
            if holding && node.has(flag::HELD) {
                // Its subtree is skipped with it: `passed` stays `None`.
                continue;
            }
            let parent = node.parent as usize;
            let current_world = if parent == root {
                root_world
            } else {
                debug_assert!(descendants.contains(&parent), "tree parent outside range");
                match passed.get(parent.wrapping_sub(base)) {
                    Some(Passed::Ready(parent_world)) => *parent_world,
                    _ => continue,
                }
            };
            visited += 1;
            let mut steps = ChildSteps::for_node(node);
            if settling {
                steps.rode = node.has(flag::HELD) || (parent != root && rode[parent - base]);
                rode[index - base] = steps.rode;
            }
            let Some(next_world) = Self::visit_child(
                world,
                visuals,
                camera_system,
                node.world_parent.unwrap_or(root_node),
                node.has(flag::WORLD_PARENT_IS_TRANSFORM),
                node.id,
                current_world,
                steps,
            ) else {
                continue;
            };
            passed[index - base] = if node.has(flag::SPECIAL) {
                Passed::Pending(next_world)
            } else {
                Passed::Ready(next_world)
            };
        }
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::PropagateNodes,
            visited,
        );
    }

    /// `propagate_subtree` over the world tree; owns operator semantics.
    fn propagate_subtree_walk(
        world: &mut World,
        visuals: &mut VisualWorld,
        root_node: ComponentId,
        inherited_world: TransformMatrix,
        transform_operator: &mut TransformOperatorSystem,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
    ) {
        Self::walk(
            world,
            visuals,
            WalkStart::Node(root_node, inherited_world),
            transform_operator,
            camera_system,
        );
    }

    /// The walk's step for a popped `node`: evaluate it as an operator (camera
    /// anchors included). An operator caches its output on `node` and may
    /// output other children than the world's. Returns the world its children
    /// inherit and the operator's outputs, if it is one.
    fn evaluate_node(
        world: &mut World,
        transform_operator: &mut TransformOperatorSystem,
        node: ComponentId,
        current_world: TransformMatrix,
    ) -> (TransformMatrix, Option<Vec<ComponentId>>) {
        match transform_operator.evaluate_operator(world, node, current_world) {
            Some((processed_world, outputs)) => {
                // Camera-specific anchors own the effective cached matrix as well as the
                // inherited basis supplied to their direct children.
                if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(node) {
                    t.transform.set_matrix_world(processed_world);
                }
                (processed_world, Some(outputs))
            }
            None => (current_world, None),
        }
    }

    /// Evaluate a special tree node (operator or camera anchor) once. `Ok`
    /// with the world its children inherit when they are exactly its world
    /// children, so the tree range continues below it; otherwise `Err` with
    /// where the walk must continue (its own outputs), without evaluating it
    /// again: operators keep state between evaluations.
    fn evaluate_special(
        world: &mut World,
        transform_operator: &mut TransformOperatorSystem,
        node: ComponentId,
        current_world: TransformMatrix,
    ) -> Result<TransformMatrix, WalkStart> {
        let (world_for_children, outputs) =
            Self::evaluate_node(world, transform_operator, node, current_world);
        match outputs {
            Some(children) if children.as_slice() != world.children_of(node) => {
                Err(WalkStart::Evaluated {
                    node,
                    world: world_for_children,
                    children,
                })
            }
            _ => Ok(world_for_children),
        }
    }

    fn walk(
        world: &mut World,
        visuals: &mut VisualWorld,
        start: WalkStart,
        transform_operator: &mut TransformOperatorSystem,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
    ) {
        let mut stack: Vec<(ComponentId, TransformMatrix)> = Vec::new();
        let mut evaluated = match start {
            WalkStart::Node(node, inherited_world) => {
                stack.push((node, inherited_world));
                None
            }
            WalkStart::Evaluated {
                node,
                world,
                children,
            } => Some((node, world, children)),
        };
        let mut visited = 0;
        loop {
            let (node, current_world, children) = match evaluated.take() {
                Some(step) => step,
                None => {
                    let Some((node, current_world)) = stack.pop() else {
                        break;
                    };
                    visited += 1;
                    let (current_world, outputs) =
                        Self::evaluate_node(world, transform_operator, node, current_world);
                    let children = outputs.unwrap_or_else(|| world.children_of(node).to_vec());
                    (node, current_world, children)
                }
            };
            let node_is_transform = world
                .get_component_by_id_as::<TransformComponent>(node)
                .is_some();
            for child in children {
                let Some(next_world) = Self::visit_child(
                    world,
                    visuals,
                    camera_system,
                    node,
                    node_is_transform,
                    child,
                    current_world,
                    ChildSteps::ALL,
                ) else {
                    continue;
                };

                // A leaf that is not an operator is done: popping it would find
                // no operator (`evaluate_operator` acts on operators and on
                // camera anchors, which have children) and no children. Most
                // nodes under an avatar are such leaves (serialize, rest pose,
                // texture, keyframe, bounds), about 3 in 4.
                if world.children_of(child).is_empty()
                    && world
                        .get_component_by_id_as::<TransformOperatorComponent>(child)
                        .is_none()
                {
                    visited += 1;
                } else {
                    stack.push((child, next_world));
                }
            }
        }
        crate::engine::update_cpu_profile::transform_count(
            crate::engine::update_cpu_profile::TransformCount::PropagateNodes,
            visited,
        );
    }

    /// Process `child` of `node` during propagation: its inherited world
    /// (a transform-parent follower's comes from its target), its own world
    /// matrix if it is a transform, and camera and renderable updates.
    /// Returns the world its children inherit, or `None` for a follower whose
    /// target is unresolved (its subtree is skipped). `steps` limits which
    /// checks run; skipping a step must not change the result.
    #[allow(clippy::too_many_arguments)]
    fn visit_child(
        world: &mut World,
        visuals: &mut VisualWorld,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
        node: ComponentId,
        node_is_transform: bool,
        child: ComponentId,
        current_world: TransformMatrix,
        steps: ChildSteps,
    ) -> Option<TransformMatrix> {
        // During physics substeps only matrices are wanted; the frame's
        // full change after the steps updates cameras and renderables.
        let steps = if super::transform_deferral::matrices_only() {
            ChildSteps {
                camera: false,
                renderable: false,
                may_trace: false,
                ..steps
            }
        } else {
            steps
        };
        let follower = steps
            .follower
            .then(|| {
                world
                    .get_component_by_id_as::<TransformOperatorComponent>(child)
                    .and_then(|operator| operator.parent_settings())
                    .map(|tp| tp.resolve_target_component(world))
            })
            .flatten();
        let inherited = match follower {
            Some(target) => Self::world_model(world, target?)?,
            None => current_world,
        };
        let next_world = if let Some(authored_local) = world
            .get_component_by_id_as::<TransformComponent>(child)
            .map(|t| t.transform.model)
        {
            let effective_local = if steps.layout {
                Self::effective_local_model(world, child, authored_local)
            } else {
                authored_local
            };
            let w = Self::mat4_mul(inherited, effective_local);
            let written = if steps.rode {
                world.ridden_transform_mut(child)
            } else {
                world.get_component_by_id_as_mut::<TransformComponent>(child)
            };
            if let Some(t) = written {
                t.transform.set_matrix_world(w);
            }
            if steps.layout {
                Self::trace_resolved_visual_placement(world, child, inherited, w);
                Self::trace_resolved_layout_background(world, child, inherited, w);
            }
            w
        } else {
            inherited
        };

        if node_is_transform && steps.camera {
            if world
                .get_component_by_id_as::<Camera2DComponent>(child)
                .is_some()
            {
                camera_system.update_camera_2d_from_parent_transform(world, visuals, child, node);
            }

            if world
                .get_component_by_id_as::<Camera3DComponent>(child)
                .is_some()
            {
                camera_system.update_camera_3d_from_parent_transform(world, visuals, child, node);
            }
        }

        if steps.renderable
            && let Some(handle) = world
                .get_component_by_id_as::<RenderableComponent>(child)
                .and_then(|r| r.get_handle())
        {
            visuals.update_model(handle, next_world);
            if steps.may_trace {
                Self::trace_render_model_handoff(world, visuals, child, handle, next_world);
            }
        }
        Some(next_world)
    }

    fn trace_resolved_visual_placement(
        world: &World,
        transform_id: ComponentId,
        parent_world: TransformMatrix,
        resolved_world: TransformMatrix,
    ) {
        let Some(placement) = world.children_of(transform_id).iter().find_map(|&child| {
            world
                .get_component_by_id_as::<LayoutVisualPlacementComponent>(child)
                .copied()
        }) else {
            return;
        };

        if !crate::engine::ecs::system::layout::visual_placement_trace_enabled(world, transform_id)
        {
            return;
        }

        let [x, y, z] = placement.translation_parent_local;
        let placement_matrix = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, y, z, 1.0],
        ];
        let predicted_world = placement
            .source_bounds_parent_local
            .transformed(Self::mat4_mul(parent_world, placement_matrix));
        let actual_world =
            BoundsSystem::measure_cached_renderable_subtree_bounds(world, transform_id, |node| {
                world
                    .component_label(node)
                    .is_some_and(|label| label.starts_with("__"))
            })
            .map(|bounds_root_local| bounds_root_local.transformed(resolved_world));

        eprintln!(
            "[InspectLayout][visual-transform] visual={}({transform_id:?}) parent_world_pos={:?} resolved_world_pos={:?} predicted_world={predicted_world:?} actual_world={actual_world:?}",
            world.component_label(transform_id).unwrap_or("<unnamed>"),
            [parent_world[3][0], parent_world[3][1], parent_world[3][2]],
            [
                resolved_world[3][0],
                resolved_world[3][1],
                resolved_world[3][2]
            ],
        );
    }

    fn trace_resolved_layout_background(
        world: &World,
        transform_id: ComponentId,
        parent_world: TransformMatrix,
        resolved_world: TransformMatrix,
    ) {
        if world.component_label(transform_id) != Some("__bg") {
            return;
        }
        let Some(item_id) = world.parent_of(transform_id) else {
            return;
        };
        if !crate::engine::ecs::system::layout::visual_placement_trace_enabled(world, item_id) {
            return;
        }
        let Some(layout_bounds) = world.children_of(item_id).iter().find_map(|&child| {
            world
                .get_component_by_id_as::<LayoutBoundsComponent>(child)
                .copied()
        }) else {
            return;
        };

        let expected_world = layout_bounds.padding_local.transformed(parent_world);
        let actual_world =
            BoundsSystem::measure_cached_renderable_subtree_bounds(world, transform_id, |_| false)
                .map(|bounds_local| bounds_local.transformed(resolved_world));

        eprintln!(
            "[InspectLayout][background-transform] item={}({item_id:?}) background={transform_id:?} expected_world={expected_world:?} actual_world={actual_world:?}",
            world.component_label(item_id).unwrap_or("<unnamed>"),
        );
    }

    fn trace_render_model_handoff(
        world: &World,
        visuals: &VisualWorld,
        renderable_id: ComponentId,
        handle: InstanceHandle,
        submitted_world: TransformMatrix,
    ) {
        let mut current = world.parent_of(renderable_id);
        let mut traced_root = None;
        while let Some(node) = current {
            let is_visual_root = world.children_of(node).iter().any(|&child| {
                world
                    .get_component_by_id_as::<LayoutVisualPlacementComponent>(child)
                    .is_some()
            });
            if is_visual_root || world.component_label(node) == Some("__bg") {
                traced_root = Some(node);
                break;
            }
            current = world.parent_of(node);
        }
        let Some(traced_root) = traced_root else {
            return;
        };
        if !crate::engine::ecs::system::layout::visual_placement_trace_enabled(world, traced_root) {
            return;
        }

        let stored_world = visuals
            .instance(handle)
            .map(|instance| instance.transform.model);
        let max_abs_diff = stored_world.map(|stored| {
            let mut max_diff = 0.0_f32;
            for column in 0..4 {
                for row in 0..4 {
                    max_diff =
                        max_diff.max((stored[column][row] - submitted_world[column][row]).abs());
                }
            }
            max_diff
        });

        eprintln!(
            "[InspectLayout][render-model] root={}({traced_root:?}) renderable={renderable_id:?} handle={handle:?} submitted_pos={:?} stored_pos={:?} max_abs_diff={max_abs_diff:?}",
            world.component_label(traced_root).unwrap_or("<unnamed>"),
            [
                submitted_world[3][0],
                submitted_world[3][1],
                submitted_world[3][2]
            ],
            stored_world.map(|stored| [stored[3][0], stored[3][1], stored[3][2]]),
        );
    }

    fn update_transform_parent_dependents(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        changed_component: ComponentId,
        transform_operator: &mut TransformOperatorSystem,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
        light_system: &mut crate::engine::ecs::system::LightSystem,
    ) {
        let dependents = transform_operator.transform_parent_dependents(world, changed_component);
        for (dependent, target) in dependents {
            let Some(inherited_world) = Self::world_model(world, target) else {
                continue;
            };

            self.propagate_subtree(
                world,
                visuals,
                dependent,
                inherited_world,
                transform_operator,
                camera_system,
            );

            let child_transform_roots: Vec<ComponentId> = world
                .children_of(dependent)
                .iter()
                .copied()
                .filter(|&cid| {
                    world
                        .get_component_by_id_as::<TransformComponent>(cid)
                        .is_some()
                })
                .collect();
            for root in child_transform_roots {
                light_system.transform_changed(world, visuals, root);
            }
        }
    }

    fn update_inverse_local_dependents(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        changed_component: ComponentId,
        transform_operator: &mut TransformOperatorSystem,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
        light_system: &mut crate::engine::ecs::system::LightSystem,
    ) {
        let dependents = transform_operator.inverse_local_dependents(changed_component);

        for dependent in dependents {
            let Some(inherited_world) = transform_operator.inverse_local_cached_input(dependent)
            else {
                continue;
            };
            self.propagate_subtree(
                world,
                visuals,
                dependent,
                inherited_world,
                transform_operator,
                camera_system,
            );
            let children = world.children_of(dependent).to_vec();
            for child in children {
                light_system.transform_changed(world, visuals, child);
            }
        }
    }

    fn operator_refresh_basis(
        world: &World,
        owner: ComponentId,
        operators: &TransformOperatorSystem,
    ) -> (ComponentId, TransformMatrix) {
        if world
            .get_component_by_id_as::<TransformOperatorComponent>(owner)
            .is_some_and(|operator| operator.inverse_local_settings().is_some())
        {
            if let Some(input) = operators.inverse_local_cached_input(owner) {
                return (owner, input);
            }
        }
        // New/reparented operators must honor intervening operators before
        // composing downstream offsets (e.g. a fork's rotation/scale drops).
        let mut root = owner;
        while let Some(parent) = world.parent_of(root) {
            if let Some(transform) = world.get_component_by_id_as::<TransformComponent>(parent) {
                return (root, transform.transform.matrix_world());
            }
            root = parent;
        }
        (root, Self::mat4_identity())
    }

    /// World matrix of `cid` if it is a `TransformComponent`, else `None`.
    ///
    /// Code outside `TransformSystem` reads world matrices only through this,
    /// `parent_world` and `world_model`, so a later body-space boundary
    /// (docs/bugs/transform-change-fan-out.md) can compose them here.
    pub fn transform_world(world: &World, cid: ComponentId) -> Option<TransformMatrix> {
        world
            .get_component_by_id_as::<TransformComponent>(cid)
            .map(|t| t.transform.matrix_world())
    }

    /// World matrix of the nearest `TransformComponent` strictly above `cid`
    /// (single-parent chain), or `None` if there is none.
    pub fn parent_world(world: &World, cid: ComponentId) -> Option<TransformMatrix> {
        let mut cur = cid;
        while let Some(parent) = world.parent_of(cur) {
            if let Some(matrix) = Self::transform_world(world, parent) {
                return Some(matrix);
            }
            cur = parent;
        }
        None
    }

    /// Overwrite the cached world matrix of a transform, for writers that set
    /// its local and world values together ahead of propagation. Returns
    /// false if `cid` is not a transform.
    pub fn set_cached_world(world: &mut World, cid: ComponentId, matrix: TransformMatrix) -> bool {
        let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(cid) else {
            return false;
        };
        t.transform.set_matrix_world(matrix);
        true
    }

    /// World matrix of `cid` if it is a transform, otherwise of the nearest
    /// ancestor transform.
    ///
    /// Returns `None` if there are no ancestor transforms.
    pub fn world_model(world: &World, cid: ComponentId) -> Option<TransformMatrix> {
        Self::transform_world(world, cid).or_else(|| Self::parent_world(world, cid))
    }

    /// Compute the world-space position (translation) for a component.
    pub fn world_position(world: &World, cid: ComponentId) -> Option<[f32; 3]> {
        let model = Self::world_model(world, cid)?;
        // Column-major translation lives in the last column.
        let p = model[3];
        Some([p[0], p[1], p[2]])
    }

    fn strict_world_model(
        world: &World,
        component: ComponentId,
    ) -> Result<TransformMatrix, TransformAccessError> {
        Self::transform_world(world, component).ok_or(TransformAccessError::NotTransform(component))
    }

    /// Read the cached world-space translation of an actual transform component.
    pub fn world_translation(
        world: &World,
        component: ComponentId,
    ) -> Result<[f32; 3], TransformAccessError> {
        let matrix = Self::strict_world_model(world, component)?;
        let translation = [matrix[3][0], matrix[3][1], matrix[3][2]];
        if translation.into_iter().all(f32::is_finite) {
            Ok(translation)
        } else {
            Err(TransformAccessError::InvalidWorldMatrix(
                TransformTrsError::NonFiniteValue,
            ))
        }
    }

    /// Decompose one coherent cached world matrix into strict TRS channels.
    pub fn world_trs(
        world: &World,
        component: ComponentId,
    ) -> Result<TransformTrs, TransformAccessError> {
        TransformTrs::from_matrix(Self::strict_world_model(world, component)?)
            .map_err(TransformAccessError::InvalidWorldMatrix)
    }

    pub fn world_rotation_quat_xyzw(
        world: &World,
        component: ComponentId,
    ) -> Result<[f32; 4], TransformAccessError> {
        Ok(Self::world_trs(world, component)?.rotation_quat_xyzw)
    }

    pub fn world_scale(
        world: &World,
        component: ComponentId,
    ) -> Result<[f32; 3], TransformAccessError> {
        Ok(Self::world_trs(world, component)?.scale)
    }

    /// Convert a desired world-space TRS into the local TRS which produces it.
    ///
    /// The effective parent follows the same structural, TransformParent, and
    /// transform operator boundaries used by transform propagation. A transform
    /// directly owned by a transform operator is rejected because changing its
    /// local value cannot promise a stable world result.
    pub fn world_to_local_trs(
        world: &World,
        transform_operator: &TransformOperatorSystem,
        component: ComponentId,
        desired_world: TransformTrs,
    ) -> Result<TransformTrs, TransformAccessError> {
        if world
            .get_component_by_id_as::<TransformComponent>(component)
            .is_none()
        {
            return Err(TransformAccessError::NotTransform(component));
        }

        let desired_matrix = desired_world
            .to_matrix()
            .map_err(TransformAccessError::InvalidDesiredTrs)?;
        let mut probe = component;
        let effective_parent = loop {
            let Some(parent) = world.parent_of(probe) else {
                break Self::mat4_identity();
            };
            if let Some(transform) = world.get_component_by_id_as::<TransformComponent>(parent) {
                break transform.transform.matrix_world();
            }
            if let Some(transform_parent) = world
                .get_component_by_id_as::<TransformOperatorComponent>(parent)
                .and_then(|operator| operator.parent_settings())
            {
                let Some(target) = transform_parent.resolve_target_component(world) else {
                    return Err(TransformAccessError::UnresolvedTransformParent(parent));
                };
                let Some(target_world) = Self::world_model(world, target) else {
                    return Err(TransformAccessError::UnresolvedTransformParent(parent));
                };
                break target_world;
            }
            if transform_operator.is_operator_boundary(world, parent) {
                return Err(TransformAccessError::TransformOperatorOwned(component));
            }
            probe = parent;
        };

        let inverse_parent = crate::utils::math::mat4_inverse(effective_parent)
            .ok_or(TransformAccessError::SingularEffectiveParent(component))?;
        let local_matrix = crate::utils::math::mat4_mul(inverse_parent, desired_matrix);
        TransformTrs::from_matrix(local_matrix).map_err(TransformAccessError::InvalidLocalMatrix)
    }

    /// Called by TransformComponent when its values change.
    ///
    /// This updates camera translation if the transform has a Camera2D child, and updates
    /// VisualWorld instance model matrices for any `RenderableComponent` descendants.
    pub fn transform_changed(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        component: ComponentId,
        transform_operator: &mut TransformOperatorSystem,
        camera_system: &mut crate::engine::ecs::system::CameraSystem,
        light_system: &mut crate::engine::ecs::system::LightSystem,
    ) {
        // The first T below a sampler, fit or hinge must recompose local edits from
        // the current operator output. Replay intervening operators first.
        if world
            .get_component_by_id_as::<TransformComponent>(component)
            .is_some()
        {
            let mut ancestor = world.parent_of(component);
            while let Some(id) = ancestor {
                if world
                    .get_component_by_id_as::<TransformComponent>(id)
                    .is_some()
                {
                    break;
                }
                if world
                    .get_component_by_id_as::<TransformOperatorComponent>(id)
                    .is_some_and(|operator| {
                        operator.sample_translation_settings().is_some()
                            || operator.hinge_settings().is_some()
                            || operator.fit_settings().is_some()
                    })
                {
                    self.transform_changed(
                        world,
                        visuals,
                        id,
                        transform_operator,
                        camera_system,
                        light_system,
                    );
                    // This is still a write to `component`: preserve the
                    // existing refresh of parent/inverse consumers of that T.
                    self.update_transform_parent_dependents(
                        world,
                        visuals,
                        component,
                        transform_operator,
                        camera_system,
                        light_system,
                    );
                    self.update_inverse_local_dependents(
                        world,
                        visuals,
                        component,
                        transform_operator,
                        camera_system,
                        light_system,
                    );
                    return;
                }
                ancestor = world.parent_of(id);
            }
        }
        if let Some(operator) = world
            .get_component_by_id_as::<TransformOperatorComponent>(component)
            .filter(|operator| {
                operator.inverse_local_settings().is_some()
                    || operator.sample_translation_settings().is_some()
                    || operator.fork_trs_settings().is_some()
                    || operator.hinge_settings().is_some()
                    || operator.fit_settings().is_some()
            })
        {
            let hinge = operator.hinge_settings().is_some();
            let (root, inherited_world) =
                Self::operator_refresh_basis(world, component, transform_operator);
            self.propagate_subtree(
                world,
                visuals,
                root,
                inherited_world,
                transform_operator,
                camera_system,
            );
            let children = world.children_of(component).to_vec();
            for child in children {
                light_system.transform_changed(world, visuals, child);
            }
            if hinge {
                self.update_transform_parent_dependents(
                    world, visuals, component, transform_operator, camera_system, light_system,
                );
            }
            return;
        }
        if let Some(inherited_world) = world
            .get_component_by_id_as::<TransformOperatorComponent>(component)
            .and_then(|operator| operator.parent_settings())
            .and_then(|tp| tp.resolve_target_component(world))
            .and_then(|target| Self::world_model(world, target))
        {
            self.propagate_subtree(
                world,
                visuals,
                component,
                inherited_world,
                transform_operator,
                camera_system,
            );
            light_system.transform_changed(world, visuals, component);
        }
        if world
            .get_component_by_id_as::<TransformOperatorComponent>(component)
            .and_then(|operator| operator.parent_settings())
            .is_some()
        {
            return;
        }
        // Recompute cached world matrices for this transform and all descendant transforms.
        // Then update any dependent renderables/cameras under the subtree.

        // Build the chain of ancestor transforms (including `component`) from root -> leaf,
        // stopping at any TC whose immediate non-TC ancestors include a transform operator
        // boundary node. Such a TC's `matrix_world` is owned by that boundary's computed
        // basis: walking further up and recomputing from local matrices would bypass the
        // operator and overwrite its output with incorrect values. Instead we treat that TC
        // as the chain root and start the chain-world from its cached `matrix_world`.
        let mut transform_chain: Vec<ComponentId> = Vec::new();
        let mut operator_boundary = false; // true → transform_chain[0] is operator-managed
        let mut transform_parent_basis = None;
        let mut transform_parent_boundary = false;
        let mut cur = component;
        'chain: loop {
            if world
                .get_component_by_id_as::<TransformComponent>(cur)
                .is_some()
            {
                transform_chain.push(cur);
                // Check whether this TC sits directly under a transform operator boundary node
                // (i.e., any non-TC node on the path to the next TC ancestor changes the
                // inherited world basis). If so, its world is operator-managed — stop here.
                let mut probe = cur;
                while let Some(p) = world.parent_of(probe) {
                    if let Some(tp) = world
                        .get_component_by_id_as::<TransformOperatorComponent>(p)
                        .and_then(|operator| operator.parent_settings())
                    {
                        transform_parent_boundary = true;
                        transform_parent_basis = tp
                            .resolve_target_component(world)
                            .and_then(|target| Self::world_model(world, target));
                        break 'chain;
                    }
                    if transform_operator.is_operator_boundary(world, p) {
                        operator_boundary = true;
                        break 'chain;
                    }
                    if world
                        .get_component_by_id_as::<TransformComponent>(p)
                        .is_some()
                    {
                        break; // reached next TC ancestor without finding a operator boundary
                    }
                    probe = p;
                }
            }
            let Some(parent) = world.parent_of(cur) else {
                break;
            };
            cur = parent;
        }
        transform_chain.reverse();

        // An unresolved follower boundary cannot safely fall back to structural ancestry:
        // retain the follower's last effective world matrix until its target resolves.
        if transform_parent_boundary && transform_parent_basis.is_none() {
            return;
        }

        // Compute world matrices down the chain and write them back.
        //
        // If `operator_boundary` is set, transform_chain[0] is under a transform operator.
        // Its cached `matrix_world` is stream-managed — use it as the starting world and
        // skip recomputing it from local matrices (which would bypass the operator).
        let (start_idx, mut chain_world) = if let Some(basis) = transform_parent_basis {
            (0, basis)
        } else if operator_boundary && !transform_chain.is_empty() {
            let cached = world
                .get_component_by_id_as::<TransformComponent>(transform_chain[0])
                .map(|t| t.transform.matrix_world())
                .unwrap_or_else(Self::mat4_identity);
            (1, cached)
        } else {
            (0, Self::mat4_identity())
        };
        for tid in transform_chain[start_idx..].iter().copied() {
            let authored_local = match world
                .get_component_by_id_as::<TransformComponent>(tid)
                .map(|t| t.transform.model)
            {
                Some(m) => m,
                None => continue,
            };
            let effective_local = Self::effective_local_model(world, tid, authored_local);
            chain_world = Self::mat4_mul(chain_world, effective_local);
            if let Some(t) = world.get_component_by_id_as_mut::<TransformComponent>(tid) {
                t.transform.set_matrix_world(chain_world);
            }
        }

        // Start propagation from this transform's world matrix.
        let root_world = match world
            .get_component_by_id_as::<TransformComponent>(component)
            .map(|t| t.transform.matrix_world())
        {
            Some(m) => m,
            None => return,
        };

        self.propagate_subtree(
            world,
            visuals,
            component,
            root_world,
            transform_operator,
            camera_system,
        );

        // If any point lights live under this transform, update their world-space position.
        // LightSystem uses TransformSystem::world_position(), which now reads cached matrices.
        light_system.transform_changed(world, visuals, component);
        self.update_transform_parent_dependents(
            world,
            visuals,
            component,
            transform_operator,
            camera_system,
            light_system,
        );
        self.update_inverse_local_dependents(
            world,
            visuals,
            component,
            transform_operator,
            camera_system,
            light_system,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{TransformAccessError, TransformSystem};
    use crate::engine::ecs::World;
    use crate::engine::ecs::component::{
        ComponentRef, LayoutVisualPlacementComponent, TransformComponent,
        TransformOperatorComponent,
    };
    use crate::engine::ecs::system::{CameraSystem, LightSystem, TransformOperatorSystem};
    use crate::engine::graphics::VisualWorld;
    use crate::engine::graphics::bounds::Aabb;
    use crate::engine::transform::{TransformTrs, TransformTrsError};

    #[test]
    fn tree_range_propagation_matches_the_world_walk() {
        use crate::engine::ecs::component::PointLightComponent;
        use crate::engine::ecs::component::transform_operator::{TransformChannel, TranslationAxes};
        use crate::engine::ecs::system::SystemWorld;
        let run = |world_walk_only: bool| {
            let mut world = World::default();
            let mut systems = SystemWorld::default();
            let mut visuals = VisualWorld::default();
            systems.transform.world_walk_only = world_walk_only;
            let mut add = |c| world.add_component(c);
            let root = add(TransformComponent::new()
                .with_position(1.0, 0.0, 0.0)
                .with_rotation_euler(0.0, 0.5, 0.0));
            let a = add(TransformComponent::new().with_position(0.0, 2.0, 0.0));
            let d = add(TransformComponent::new().with_position(1.0, 1.0, 1.0));
            let b = add(TransformComponent::new()
                .with_position(0.0, 0.0, 3.0)
                .with_scale(2.0, 2.0, 2.0));
            let c = add(TransformComponent::new().with_position(1.0, 0.0, 0.0));
            let e = add(TransformComponent::new().with_position(0.0, 1.0, 0.0));
            let f = add(TransformComponent::new().with_position(2.0, 0.0, 0.0));
            let leaf = world.add_component(PointLightComponent::new());
            let interior = world.add_component(PointLightComponent::new());
            let fork = world.add_component(
                TransformOperatorComponent::fork_trs().with_drop(TransformChannel::Rotation),
            );
            // Samples `e`, a later sibling: the walk evaluates the sampler when
            // it pops it, after `e` has been visited.
            let sampler = world.add_component(
                TransformOperatorComponent::sample_translation(ComponentRef::Guid(
                    world.get_component_record(e).unwrap().guid,
                ))
                .with_axes(TranslationAxes::Y),
            );
            let g = world.add_component(TransformComponent::new().with_position(0.0, 0.5, 0.0));
            for (parent, child) in [
                (root, a),
                (a, leaf),
                (a, fork),
                (fork, d),
                (root, interior),
                (interior, b),
                (b, c),
                (root, sampler),
                (sampler, g),
                (root, e),
                (e, f),
            ] {
                world.add_child(parent, child).unwrap();
            }
            world
                .get_component_by_id_as_mut::<TransformComponent>(root)
                .unwrap()
                .transform
                .translation = [5.0, 0.0, 0.0];
            world
                .get_component_by_id_as_mut::<TransformComponent>(root)
                .unwrap()
                .transform
                .recompute_model();
            systems.transform_changed(&mut world, &mut visuals, root);
            assert_eq!(!systems.transform.tree.is_empty(), !world_walk_only);
            [a, d, b, c, e, f, g].map(|id| TransformSystem::transform_world(&world, id).unwrap())
        };
        let (tree, walk) = (run(false), run(true));
        for (tree, walk) in tree.iter().zip(&walk) {
            for (t, w) in tree.iter().flatten().zip(walk.iter().flatten()) {
                assert!((t - w).abs() < 1e-5, "tree {tree:?} != walk {walk:?}");
            }
        }
        // The move reached the subtree: `a` sits 2 above the moved root.
        assert!((walk[0][3][0] - 5.0).abs() < 1e-5 && (walk[0][3][1] - 2.0).abs() < 1e-5);
    }

    #[test]
    fn world_matrix_accessors_read_transforms_and_skip_other_components() {
        let mut world = World::default();
        let root = world.add_component(TransformComponent::new());
        let fork = world.add_component(TransformOperatorComponent::fork_trs());
        let leaf = world.add_component(TransformComponent::new());
        world.add_child(root, fork).unwrap();
        world.add_child(fork, leaf).unwrap();
        let moved = TransformTrs::new([1.0, 2.0, 3.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3])
            .to_matrix()
            .unwrap();

        assert!(TransformSystem::set_cached_world(&mut world, root, moved));
        assert!(!TransformSystem::set_cached_world(&mut world, fork, moved));
        assert_eq!(TransformSystem::transform_world(&world, root), Some(moved));
        assert_eq!(TransformSystem::transform_world(&world, fork), None);
        assert_eq!(TransformSystem::world_model(&world, fork), Some(moved));
        assert_eq!(TransformSystem::parent_world(&world, leaf), Some(moved));
        assert_eq!(TransformSystem::parent_world(&world, root), None);
    }

    #[test]
    fn translation_sample_propagates_once_and_recomposes_direct_edits() {
        use crate::engine::ecs::component::transform_operator::{
            TransformChannel, TranslationAxes,
        };
        use crate::engine::ecs::system::{
            SystemWorld, transform_operator::TranslationSampleStatus,
        };
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let source =
            world.add_component(TransformComponent::new().with_position(100.0, 200.0, 300.0));
        let input = world.add_component(
            TransformComponent::new()
                .with_position(10.0, 20.0, 30.0)
                .with_scale(2.0, 2.0, 2.0),
        );
        let fork = world.add_component(
            TransformOperatorComponent::fork_trs()
                .with_drop(TransformChannel::Rotation)
                .with_drop(TransformChannel::Scale),
        );
        let sample = world.add_component(
            TransformOperatorComponent::sample_translation(ComponentRef::Guid(
                world.get_component_record(source).unwrap().guid,
            ))
            .with_axes(TranslationAxes::Y),
        );
        let capsule = world.add_component(TransformComponent::new().with_position(0.0, 1.0, 0.0));
        let descendant = world.add_component(TransformComponent::new());
        for (parent, child) in [
            (source, input),
            (input, fork),
            (fork, sample),
            (sample, capsule),
            (capsule, descendant),
        ] {
            world.add_child(parent, child).unwrap();
        }
        let follower_route = world.add_component(TransformOperatorComponent::parent().with_source(
            ComponentRef::Guid(world.get_component_record(capsule).unwrap().guid),
        ));
        let follower = world.add_component(TransformComponent::new().with_position(0.0, 0.0, 2.0));
        world.add_child(follower_route, follower).unwrap();
        systems.transform_changed(&mut world, &mut visuals, source);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([110.0, 201.0, 330.0])
        );
        assert_eq!(systems.transform_operator.sample_evaluation_count, 1);
        world
            .get_component_by_id_as_mut::<TransformComponent>(source)
            .unwrap()
            .set_position(&mut systems.rx, 100.0, 500.0, 300.0);
        systems.transform_changed(&mut world, &mut visuals, source);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([110.0, 501.0, 330.0])
        );
        assert_eq!(systems.transform_operator.sample_evaluation_count, 2);
        assert_eq!(systems.transform_operator.sample_resolution_count, 1);
        // A direct capsule-local edit must retain the fork's unit scale and
        // sampled Y, then compose its new offset instead of reusing cached world.
        world
            .get_component_by_id_as_mut::<TransformComponent>(capsule)
            .unwrap()
            .set_position(&mut systems.rx, 1.0, 2.0, 3.0);
        systems.transform_changed(&mut world, &mut visuals, capsule);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([111.0, 502.0, 333.0])
        );
        assert_eq!(
            TransformSystem::world_position(&world, follower),
            Some([111.0, 502.0, 335.0])
        );
        world
            .get_component_by_id_as_mut::<TransformComponent>(descendant)
            .unwrap()
            .set_position(&mut systems.rx, 4.0, 5.0, 6.0);
        systems.transform_changed(&mut world, &mut visuals, descendant);
        assert_eq!(
            TransformSystem::world_position(&world, descendant),
            Some([115.0, 507.0, 339.0])
        );
        let settings = world
            .get_component_by_id_as_mut::<TransformOperatorComponent>(sample)
            .unwrap()
            .sample_translation_settings_mut()
            .unwrap();
        settings.axes = TranslationAxes::XYZ;
        systems.transform_changed(&mut world, &mut visuals, sample);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([101.0, 502.0, 303.0])
        );
        world
            .get_component_by_id_as_mut::<TransformOperatorComponent>(fork)
            .unwrap()
            .fork_trs_settings_mut()
            .unwrap()
            .set_channel(TransformChannel::Scale, false);
        systems.transform_changed(&mut world, &mut visuals, fork);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([102.0, 504.0, 306.0])
        );
        // Reparent to a different valid ancestor; reevaluate through the fork.
        let replacement =
            world.add_component(TransformComponent::new().with_position(40.0, 50.0, 60.0));
        systems.transform_changed(&mut world, &mut visuals, replacement);
        world.add_child(replacement, input).unwrap();
        let reference = ComponentRef::Guid(world.get_component_record(replacement).unwrap().guid);
        world
            .get_component_by_id_as_mut::<TransformOperatorComponent>(sample)
            .unwrap()
            .sample_translation_settings_mut()
            .unwrap()
            .source = Some(reference);
        systems.transform_changed(&mut world, &mut visuals, sample);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([42.0, 54.0, 66.0])
        );
        // An external source is diagnosed and never schedules this consumer.
        let reference = ComponentRef::Guid(world.get_component_record(source).unwrap().guid);
        world
            .get_component_by_id_as_mut::<TransformOperatorComponent>(sample)
            .unwrap()
            .sample_translation_settings_mut()
            .unwrap()
            .source = Some(reference);
        systems.transform_changed(&mut world, &mut visuals, sample);
        assert_eq!(
            systems
                .transform_operator
                .translation_sample_status(&world, sample),
            TranslationSampleStatus::UnsupportedSource
        );
        let evaluations = systems.transform_operator.sample_evaluation_count;
        systems.transform_changed(&mut world, &mut visuals, source);
        assert_eq!(
            systems.transform_operator.sample_evaluation_count,
            evaluations
        );
    }

    #[test]
    fn translation_sample_reads_ancestor_y_through_parent_and_inverse_routes() {
        use crate::engine::ecs::component::transform_operator::{
            TransformChannel, TranslationAxes,
        };
        use crate::engine::ecs::system::SystemWorld;
        let mut world = World::default();
        let mut systems = SystemWorld::default();
        let mut visuals = VisualWorld::default();
        let frame =
            world.add_component(TransformComponent::new().with_position(100.0, 200.0, 300.0));
        let carrier =
            world.add_component(TransformComponent::new().with_position(40.0, 50.0, 60.0));
        let tracking =
            world.add_component(TransformComponent::new().with_position(10.0, 20.0, 30.0));
        world.add_child(carrier, tracking).unwrap();
        let tracking_ref = ComponentRef::Guid(world.get_component_record(tracking).unwrap().guid);
        let parent = world
            .add_component(TransformOperatorComponent::parent().with_source(tracking_ref.clone()));
        let inverse = world.add_component(TransformOperatorComponent::inverse_local(tracking_ref));
        let fork = world.add_component(
            TransformOperatorComponent::fork_trs()
                .with_drop(TransformChannel::Rotation)
                .with_drop(TransformChannel::Scale),
        );
        let sample = world.add_component(
            TransformOperatorComponent::sample_translation(ComponentRef::Guid(
                world.get_component_record(frame).unwrap().guid,
            ))
            .with_axes(TranslationAxes::Y),
        );
        let capsule = world.add_component(TransformComponent::new().with_position(0.0, 1.0, 0.0));
        for (p, child) in [
            (frame, parent),
            (parent, inverse),
            (inverse, fork),
            (fork, sample),
            (sample, capsule),
        ] {
            world.add_child(p, child).unwrap();
        }
        systems.transform_changed(&mut world, &mut visuals, carrier);
        systems.transform_changed(&mut world, &mut visuals, frame);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([40.0, 201.0, 60.0])
        );
        world
            .get_component_by_id_as_mut::<TransformComponent>(frame)
            .unwrap()
            .set_position(&mut systems.rx, 100.0, 500.0, 300.0);
        let evaluations = systems.transform_operator.sample_evaluation_count;
        systems.transform_changed(&mut world, &mut visuals, frame);
        assert_eq!(
            systems.transform_operator.sample_evaluation_count,
            evaluations + 1
        );
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([40.0, 501.0, 60.0])
        );
        world
            .get_component_by_id_as_mut::<TransformComponent>(carrier)
            .unwrap()
            .set_position(&mut systems.rx, 45.0, 55.0, 65.0);
        systems.transform_changed(&mut world, &mut visuals, carrier);
        assert_eq!(
            TransformSystem::world_position(&world, capsule),
            Some([45.0, 501.0, 65.0])
        );
    }

    #[test]
    fn inverse_local_source_edit_refreshes_the_compensated_branch() {
        let mut world = World::default();
        let mut visuals = VisualWorld::default();
        let mut transform_system = TransformSystem::new();
        let mut transform_operator = TransformOperatorSystem::new();
        let mut camera_system = CameraSystem::new();
        let mut light_system = LightSystem::new();

        let driver = world.add_component(TransformComponent::new().with_position(10.0, 0.0, 0.0));
        let source = world.add_component(TransformComponent::new().with_position(0.0, 3.0, 0.0));
        let source_guid = world.get_component_record(source).unwrap().guid;
        let operator = world.add_component(TransformOperatorComponent::inverse_local(
            ComponentRef::Guid(source_guid),
        ));
        let car = world.add_component(TransformComponent::new().with_position(0.0, 0.1, 0.0));
        world.add_child(driver, source).unwrap();
        world.add_child(driver, operator).unwrap();
        world.add_child(operator, car).unwrap();

        transform_system.transform_changed(
            &mut world,
            &mut visuals,
            driver,
            &mut transform_operator,
            &mut camera_system,
            &mut light_system,
        );
        assert_eq!(
            TransformSystem::world_position(&world, car),
            Some([10.0, -2.9, 0.0])
        );

        world
            .get_component_by_id_as_mut::<TransformComponent>(source)
            .unwrap()
            .transform = TransformComponent::new()
            .with_position(0.0, 17.0, 0.0)
            .transform;
        transform_system.transform_changed(
            &mut world,
            &mut visuals,
            source,
            &mut transform_operator,
            &mut camera_system,
            &mut light_system,
        );
        assert_eq!(
            TransformSystem::world_position(&world, car),
            Some([10.0, -16.9, 0.0])
        );
    }

    #[test]
    fn transform_parent_updates_cross_tree_child_when_target_changes() {
        let mut world = World::default();
        let mut visuals = VisualWorld::default();
        let mut transform_system = TransformSystem::new();
        let mut transform_operator = TransformOperatorSystem::new();
        let mut camera_system = CameraSystem::new();
        let mut light_system = LightSystem::new();

        let source = world.add_component(TransformComponent::new().with_position(1.0, 0.0, 0.0));
        let dependent_root = world.add_component(TransformComponent::new());
        let transform_parent =
            world.add_component(TransformOperatorComponent::parent().with_source(
                crate::engine::ecs::component::ComponentRef::Query("#source".to_string()),
            ));
        let child = world.add_component(TransformComponent::new().with_position(0.0, 2.0, 0.0));

        world.get_component_record_mut(source).unwrap().name = "source".to_string();
        world.add_child(dependent_root, transform_parent).unwrap();
        world.add_child(transform_parent, child).unwrap();

        transform_system.transform_changed(
            &mut world,
            &mut visuals,
            source,
            &mut transform_operator,
            &mut camera_system,
            &mut light_system,
        );

        assert_eq!(
            TransformSystem::world_position(&world, child),
            Some([1.0, 2.0, 0.0])
        );
    }

    #[test]
    fn strict_world_getters_read_only_transform_components() {
        let mut world = World::default();
        let root = world.add_component(
            TransformComponent::new()
                .with_position(1.0, 2.0, 3.0)
                .with_rotation_quat([
                    0.0,
                    std::f32::consts::FRAC_1_SQRT_2,
                    0.0,
                    std::f32::consts::FRAC_1_SQRT_2,
                ])
                .with_scale(2.0, 3.0, 4.0),
        );
        let root_transform = world
            .get_component_by_id_as_mut::<TransformComponent>(root)
            .unwrap();
        root_transform.transform.set_matrix_world(root_transform.transform.model);
        let non_transform = world.add_component(TransformOperatorComponent::parent());

        assert_eq!(
            TransformSystem::world_translation(&world, root),
            Ok([1.0, 2.0, 3.0])
        );
        let world_trs = TransformSystem::world_trs(&world, root).unwrap();
        assert_eq!(world_trs.translation, [1.0, 2.0, 3.0]);
        for (actual, expected) in world_trs.scale.into_iter().zip([2.0, 3.0, 4.0]) {
            assert!((actual - expected).abs() < 1e-5);
        }
        let world_scale = TransformSystem::world_scale(&world, root).unwrap();
        for (actual, expected) in world_scale.into_iter().zip([2.0, 3.0, 4.0]) {
            assert!((actual - expected).abs() < 1e-5);
        }
        assert_eq!(
            TransformSystem::world_rotation_quat_xyzw(&world, root),
            Ok(world_trs.rotation_quat_xyzw)
        );
        assert_eq!(
            TransformSystem::world_trs(&world, non_transform),
            Err(TransformAccessError::NotTransform(non_transform))
        );
    }

    #[test]
    fn layout_visual_placement_composes_outside_authored_local_transform() {
        let mut world = World::default();
        let mut visuals = VisualWorld::default();
        let mut transform_system = TransformSystem::new();
        let mut transform_operator = TransformOperatorSystem::new();
        let mut camera_system = CameraSystem::new();
        let mut light_system = LightSystem::new();

        let root = world.add_component(TransformComponent::new());
        let visual = world.add_component(
            TransformComponent::new()
                .with_position(1.0, 2.0, 0.0)
                .with_scale(2.0, 3.0, 1.0),
        );
        let placement = world.add_component(LayoutVisualPlacementComponent::new(
            Aabb {
                min: [0.0, 0.0, 0.0],
                max: [2.0, 3.0, 1.0],
            },
            [4.0, -6.0, 0.0],
        ));
        world.add_child(root, visual).unwrap();
        world.add_child(visual, placement).unwrap();

        transform_system.transform_changed(
            &mut world,
            &mut visuals,
            visual,
            &mut transform_operator,
            &mut camera_system,
            &mut light_system,
        );

        let authored = world
            .get_component_by_id_as::<TransformComponent>(visual)
            .unwrap();
        assert_eq!(authored.transform.translation, [1.0, 2.0, 0.0]);
        assert_eq!(authored.transform.scale, [2.0, 3.0, 1.0]);
        assert_eq!(
            TransformSystem::world_position(&world, visual),
            Some([5.0, -4.0, 0.0])
        );
    }

    #[test]
    fn strict_world_trs_rejects_shear_but_translation_remains_exact() {
        let mut world = World::default();
        let transform = world.add_component(TransformComponent::new());
        let matrix = {
            let component = world
                .get_component_by_id_as_mut::<TransformComponent>(transform)
                .unwrap();
            component.transform.matrix_world_mut()[1][0] = 0.25;
            component.transform.matrix_world_mut()[3] = [4.0, 5.0, 6.0, 1.0];
            component.transform.matrix_world()
        };

        assert_eq!(
            TransformSystem::world_translation(&world, transform),
            Ok([4.0, 5.0, 6.0])
        );
        assert_eq!(
            TransformSystem::world_trs(&world, transform),
            Err(TransformAccessError::InvalidWorldMatrix(
                TransformTrsError::ShearNotRepresentable
            ))
        );
        assert_eq!(
            TransformTrs::from_matrix(matrix),
            Err(TransformTrsError::ShearNotRepresentable)
        );
    }

    #[test]
    fn world_to_local_trs_compensates_for_the_effective_parent() {
        let mut world = World::default();
        let parent = world.add_component(
            TransformComponent::new()
                .with_position(10.0, 1.0, -2.0)
                .with_rotation_euler(0.0, std::f32::consts::FRAC_PI_2, 0.0),
        );
        let child = world.add_component(TransformComponent::new());
        world.add_child(parent, child).unwrap();
        let parent_component = world
            .get_component_by_id_as_mut::<TransformComponent>(parent)
            .unwrap();
        parent_component.transform.set_matrix_world(parent_component.transform.model);

        let desired = TransformTrs::new([4.0, 5.0, 6.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0]);
        let local = TransformSystem::world_to_local_trs(
            &world,
            &TransformOperatorSystem::new(),
            child,
            desired,
        )
        .unwrap();
        let recomposed = crate::utils::math::mat4_mul(
            world
                .get_component_by_id_as::<TransformComponent>(parent)
                .unwrap()
                .transform
                .matrix_world(),
            local.to_matrix().unwrap(),
        );
        let desired_matrix = desired.to_matrix().unwrap();
        for (actual, expected) in recomposed
            .into_iter()
            .flatten()
            .zip(desired_matrix.into_iter().flatten())
        {
            assert!((actual - expected).abs() < 1e-4, "{actual} != {expected}");
        }
    }
}

impl System for TransformSystem {
    fn tick(
        &mut self,
        _world: &mut World,
        _visuals: &mut VisualWorld,
        _input: &InputState,
        _dt_sec: f32,
    ) {
        // No-op. Transform updates are event-driven via `transform_changed`.
    }
}
