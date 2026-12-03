//! `TOP.fit(size)`: fit an operator's content into a cube by a uniform
//! scale and offset in the transform stream, never touching the content.
//!
//! Measuring needs the render assets, so it happens in `refresh_fits` (once
//! a frame, outside propagation), and only for fits whose direct children
//! changed or whose content couldn't be measured yet (a model still
//! loading). Propagation composes the retained result. A changed result
//! asks the fit to propagate again.
use super::TransformOperatorSystem;
use crate::engine::ecs::component::{TransformFitSettings, TransformOperatorComponent};
use crate::engine::ecs::system::bounds_system::{BoundsSystem, RenderableBoundsMeasure};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter, World};
use crate::engine::graphics::RenderAssets;
use crate::engine::graphics::bounds::Aabb;
use crate::engine::graphics::primitives::TransformMatrix;

#[derive(Debug, Clone, Default)]
pub(super) struct FitState {
    /// The direct children last measured.
    children: Vec<ComponentId>,
    /// False until the current children have been measured.
    measured: bool,
    /// The fit: content offset (after scaling) and uniform scale.
    offset: [f32; 3],
    scale: f32,
}

impl FitState {
    fn new() -> Self {
        Self {
            scale: 1.0,
            ..Default::default()
        }
    }

    pub(super) fn matrix(&self) -> TransformMatrix {
        let s = self.scale;
        [
            [s, 0.0, 0.0, 0.0],
            [0.0, s, 0.0, 0.0],
            [0.0, 0.0, s, 0.0],
            [self.offset[0], self.offset[1], self.offset[2], 1.0],
        ]
    }
}

/// The scale and offset that put `content` (bounds in the fit's frame) into
/// the fit's cube.
pub(super) fn fit_content(settings: &TransformFitSettings, content: &Aabb) -> ([f32; 3], f32) {
    let largest = content.width().max(content.height()).max(content.depth());
    let mut scale = if largest > 1e-6 { settings.size / largest } else { 1.0 };
    if settings.shrink_only {
        scale = scale.min(1.0);
    }
    let center = content.center();
    // Centred on the origin, or resting on it (the content's bottom at 0).
    let target = if settings.on_top {
        [0.0, content.height() * scale / 2.0, 0.0]
    } else {
        [0.0, 0.0, 0.0]
    };
    (
        [
            target[0] - center[0] * scale,
            target[1] - center[1] * scale,
            target[2] - center[2] * scale,
        ],
        scale,
    )
}

impl TransformOperatorSystem {
    /// The fit's retained matrix (identity until measured); registers the fit.
    pub(super) fn fit_matrix(&mut self, root: ComponentId) -> TransformMatrix {
        self.fit_state
            .entry(root)
            .or_insert_with(FitState::new)
            .matrix()
    }

    /// Measure fits whose content changed and ask them to propagate again
    /// when their fit changes. Call once a frame, with the render assets.
    pub fn refresh_fits(
        &mut self,
        world: &World,
        render_assets: &RenderAssets,
        emit: &mut dyn SignalEmitter,
    ) {
        let fits: Vec<ComponentId> = self.fit_state.keys().copied().collect();
        for root in fits {
            let Some(settings) = world
                .get_component_by_id_as::<TransformOperatorComponent>(root)
                .and_then(TransformOperatorComponent::fit_settings)
                .cloned()
            else {
                self.fit_state.remove(&root);
                continue;
            };
            let children = world.children_of(root);
            let state = self.fit_state.get_mut(&root).expect("listed fit");
            if state.measured && state.children.as_slice() == children {
                continue;
            }
            state.children = children.to_vec();
            let (offset, scale) = if children.is_empty() {
                ([0.0; 3], 1.0)
            } else {
                match BoundsSystem::measure_renderable_subtree_bounds(world, render_assets, root) {
                    RenderableBoundsMeasure::Measured(bounds) => fit_content(&settings, &bounds),
                    // Not loaded yet: try again next frame, keeping the last fit.
                    RenderableBoundsMeasure::Unmeasurable => continue,
                }
            };
            state.measured = true;
            if state.offset != offset || state.scale != scale {
                state.offset = offset;
                state.scale = scale;
                emit.push_intent_now(root, IntentValue::UpdateTransformWorld { component_id: root });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(size: f32, shrink_only: bool, on_top: bool) -> TransformFitSettings {
        let mut settings = TransformOperatorComponent::fit(size)
            .unwrap()
            .fit_settings()
            .unwrap()
            .clone();
        settings.shrink_only = shrink_only;
        settings.on_top = on_top;
        settings
    }

    fn content(min: [f32; 3], max: [f32; 3]) -> Aabb {
        Aabb { min, max }
    }

    #[test]
    fn large_content_shrinks_to_its_largest_side_and_centres() {
        // A 1.2 m wide, 0.4 m tall dock, off to one side.
        let (offset, scale) = fit_content(&settings(0.06, true, false), &content([1.0, 0.0, 0.0], [2.2, 0.4, 0.1]));
        assert!((scale - 0.05).abs() < 1e-6);
        // Its centre (1.6, 0.2, 0.05) lands on the origin.
        for (value, center) in offset.iter().zip([1.6, 0.2, 0.05]) {
            assert!((value + center * scale).abs() < 1e-6);
        }
    }

    #[test]
    fn shrink_only_leaves_small_content_alone_and_on_top_rests_it_on_the_origin() {
        let card = content([-0.02, -0.01, -0.02], [0.02, 0.01, 0.02]);
        let (offset, scale) = fit_content(&settings(0.06, true, true), &card);
        assert_eq!(scale, 1.0);
        // Bottom at y = 0: the centre sits half its height up.
        assert!((offset[1] - 0.01).abs() < 1e-6);
        // Without shrink_only it grows to the cube.
        let (_, grown) = fit_content(&settings(0.06, false, false), &card);
        assert!((grown - 1.5).abs() < 1e-6);
    }
}
