use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::{Component, HumanoidSlot};
use crate::engine::ecs::component::{MorphFactorState, MorphTargetInfo, MorphTargetKey};
use std::collections::BTreeMap;

/// Load and spawn content from a glTF asset.
///
/// Attach this component somewhere under a `TransformComponent` to use that transform as an anchor.
#[derive(Debug, Clone)]
pub struct GLTFComponent {
    /// Path/URI to a `.gltf` or `.glb` asset (currently treated as local filesystem path).
    pub uri: String,

    /// If true, GLTFSystem will give transform-only nodes a small debug renderable.
    ///
    /// This is useful for editor-style workflows where you want to see and grab node transforms
    /// even when the node has no mesh.
    pub with_visualized_transforms: bool,

    /// `[min, max, target]` heights in meters: an asset whose rest pose is
    /// under `min` or over `max` is scaled to `target` by baking one uniform
    /// scale into its loaded data. Assets are expected in meters; this
    /// catches ones that are not.
    pub default_height_if_outside: Option<[f32; 3]>,

    /// Runtime-only: the uniform scale baked into this instance's data (1
    /// unless `default_height_if_outside` applied). Constants authored in the
    /// asset's own units multiply by it; MMS reads it as `import_scale()`.
    pub import_scale: f32,

    /// Runtime-only: used by GLTFSystem to avoid re-spawning the same asset repeatedly.
    pub spawned: bool,

    /// Runtime-only: whether armature visualization should be shown for this instance.
    pub armature_visible: bool,

    /// Runtime-only: whether imported renderable bounds should be visualized.
    pub bounds_visible: bool,

    /// Runtime-only: spawned transform ids for imported glTF nodes in this instance.
    pub spawned_node_transforms: Vec<ComponentId>,

    /// Runtime-only: subset of `spawned_node_transforms` that correspond to skin joints.
    pub armature_joint_transforms: Vec<ComponentId>,
    /// Imported targets for this instance. Kept here, rather than on a shared
    /// CpuMesh, because node overrides and driver ownership are instance data.
    pub morph_targets: Vec<MorphTargetInfo>,
    /// Runtime-only: the resolved humanoid bones, kept by
    /// `HumanoidBoneMapSystem`; MMS reads them as `humanoid_bone(slot)`.
    pub humanoid_bones: BTreeMap<HumanoidSlot, ComponentId>,
    pub morph_factors: BTreeMap<MorphTargetKey, MorphFactorState>,

    component: Option<ComponentId>,
}

impl GLTFComponent {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            with_visualized_transforms: false,
            default_height_if_outside: None,
            import_scale: 1.0,
            spawned: false,
            armature_visible: false,
            bounds_visible: false,
            spawned_node_transforms: Vec::new(),
            armature_joint_transforms: Vec::new(),
            morph_targets: Vec::new(),
            humanoid_bones: BTreeMap::new(),
            morph_factors: BTreeMap::new(),
            component: None,
        }
    }

    pub fn with_visualized_transforms(mut self, with_visualized_transforms: bool) -> Self {
        self.with_visualized_transforms = with_visualized_transforms;
        self
    }

    pub fn default_height_if_outside(mut self, min: f32, max: f32, target: f32) -> Self {
        self.default_height_if_outside = Some([min, max, target]);
        self
    }

    /// Bake a measurable rest height to this target in meters at import.
    pub fn target_height(self, meters: f32) -> Self {
        self.default_height_if_outside(meters, meters, meters)
    }
}

impl Component for GLTFComponent {
    fn name(&self) -> &'static str {
        "gltf"
    }

    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
        let _ = self.component;
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterGLTF {
                component_id: component,
            },
        );
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use crate::engine::ecs::component::ce_helpers::*;
        let mut ce = ce_call("GLTF", meow_meow_script::POSITIONAL_COMPONENT_CONSTRUCTOR, vec![s(&self.uri)]);
        if self.with_visualized_transforms {
            ce = ce.with_call("with_visualized_transforms", vec![b(true)]);
        }
        if let Some([min, max, target]) = self.default_height_if_outside {
            ce = if min == target && max == target {
                ce.with_call("target_height", vec![num(target as f64)])
            } else {
                ce.with_call(
                    "default_height_if_outside",
                    vec![num(min as f64), num(max as f64), num(target as f64)],
                )
            };
        }
        ce
    }
}
