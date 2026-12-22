use super::{Component, ComponentRef, ce_helpers::*};
use crate::engine::ecs::ComponentId;
use crate::scripting::ast::Expression;

fn ref_expr(value: &ComponentRef) -> Expression {
    match value {
        ComponentRef::Guid(guid) => Expression::String(format!("@uuid:{guid}")),
        ComponentRef::Query(query) => Expression::String(query.clone()),
    }
}

fn ref_surface(value: &ComponentRef) -> String {
    match value {
        ComponentRef::Guid(guid) => format!("@uuid:{guid}"),
        ComponentRef::Query(query) => query.clone(),
    }
}

#[derive(Debug, Clone, Default)]
pub struct SecondaryMotionComponent {
    component: Option<ComponentId>,
    pub paused: bool,
}
impl SecondaryMotionComponent {
    pub fn new() -> Self {
        Self::default()
    }
}
impl Component for SecondaryMotionComponent {
    fn name(&self) -> &'static str {
        "secondary_motion"
    }
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
    }
    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterSecondaryMotion {
                component_id: component,
            },
        );
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        ce("SecondaryMotion")
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpringCollidersComponent {
    component: Option<ComponentId>,
}
impl SpringCollidersComponent {
    pub fn new() -> Self {
        Self::default()
    }
}
impl Component for SpringCollidersComponent {
    fn name(&self) -> &'static str {
        "spring_colliders"
    }
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
    }
    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterSecondaryMotion {
                component_id: component,
            },
        );
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        ce("SpringColliders")
    }
}

#[derive(Debug, Clone)]
pub struct SpringColliderComponent {
    pub targets: Vec<ComponentRef>,
    pub radius: f32,
    component: Option<ComponentId>,
}
impl SpringColliderComponent {
    pub fn sphere(target: ComponentRef, radius: f32) -> Self {
        Self::spheres(vec![target], radius)
    }
    pub fn spheres(targets: Vec<ComponentRef>, radius: f32) -> Self {
        Self {
            targets,
            radius: radius.max(0.0),
            component: None,
        }
    }
}
impl Component for SpringColliderComponent {
    fn name(&self) -> &'static str {
        "spring_collider"
    }
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
    }
    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterSecondaryMotion {
                component_id: component,
            },
        );
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        if self.targets.len() == 1 {
            ce_call(
                "SpringCollider",
                "sphere",
                vec![ref_expr(&self.targets[0]), num(self.radius as f64)],
            )
        } else {
            ce_call(
                "SpringCollider",
                "spheres",
                vec![
                    array(self.targets.iter().map(ref_expr).collect()),
                    num(self.radius as f64),
                ],
            )
        }
    }
}

#[derive(Debug, Clone)]
pub struct SpringBoneComponent {
    pub stable_name: String,
    /// When set, the chain is discovered from this skin joint down to its leaf.
    /// Explicit `SpringJoint` children continue to take precedence when present.
    pub root: Option<ComponentRef>,
    pub center: Option<ComponentRef>,
    pub enabled: bool,
    /// Translate rigid joints with unconstrained springs instead of swinging fixed bones.
    pub allow_stretch: bool,
    pub virtual_end_length_ratio: Option<f32>,
    pub stiffness: f32,
    pub drag_force: f32,
    pub gravity_power: f32,
    pub gravity_dir: [f32; 3],
    /// Maximum angle in degrees each bone may swing away from its imported rest
    /// direction, measured in its parent's simulated frame. `None` (or 180)
    /// leaves the chain unlimited.
    pub max_swing: Option<f32>,
    pub colliders: Vec<ComponentRef>,
    pub hit_radius: f32,
    pub world_collision: bool,
    pub avatar_collision: bool,
    component: Option<ComponentId>,
}
impl SpringBoneComponent {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            stable_name: name.into(),
            root: None,
            center: None,
            enabled: true,
            allow_stretch: false,
            virtual_end_length_ratio: None,
            stiffness: 1.0,
            drag_force: 0.4,
            gravity_power: 0.0,
            gravity_dir: [0.0, -1.0, 0.0],
            max_swing: None,
            colliders: Vec::new(),
            hit_radius: 0.0,
            world_collision: true,
            avatar_collision: true,
            component: None,
        }
    }
    pub fn from_root(root: ComponentRef) -> Self {
        let stable_name = format!("auto:{}", ref_surface(&root));
        Self {
            root: Some(root),
            ..Self::new(stable_name)
        }
    }
    pub fn center(mut self, target: ComponentRef) -> Self {
        self.center = Some(target);
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    pub fn allow_stretch(mut self, enabled: bool) -> Self {
        self.allow_stretch = enabled;
        self
    }
    pub fn virtual_end_length_ratio(mut self, ratio: f32) -> Self {
        self.virtual_end_length_ratio = Some(ratio.max(0.0));
        self
    }
    pub fn stiffness(mut self, value: f32) -> Self {
        self.stiffness = value.max(0.0);
        self
    }
    pub fn drag_force(mut self, value: f32) -> Self {
        self.drag_force = value.clamp(0.0, 1.0);
        self
    }
    pub fn gravity(mut self, power: f32, direction: [f32; 3]) -> Self {
        self.gravity_power = power;
        self.gravity_dir = direction;
        self
    }
    pub fn max_swing(mut self, degrees: f32) -> Self {
        self.max_swing = Some(degrees.clamp(0.0, 180.0));
        self
    }
    pub fn colliders(mut self, colliders: Vec<ComponentRef>) -> Self {
        self.colliders = colliders;
        self
    }
    pub fn world_collision(mut self, enabled: bool) -> Self {
        self.world_collision = enabled;
        self
    }
    pub fn avatar_collision(mut self, enabled: bool) -> Self {
        self.avatar_collision = enabled;
        self
    }
    pub fn hit_radius(mut self, radius: f32) -> Self {
        self.hit_radius = radius.max(0.0);
        self
    }
}
impl Component for SpringBoneComponent {
    fn name(&self) -> &'static str {
        "spring_bone"
    }
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
    }
    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterSecondaryMotion {
                component_id: component,
            },
        );
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        let mut out = if let Some(root) = &self.root {
            ce_call("SpringBone", "from_root", vec![ref_expr(root)])
        } else {
            ce_call("SpringBone", meow_meow_script::POSITIONAL_COMPONENT_CONSTRUCTOR, vec![s(&self.stable_name)])
        };
        if let Some(target) = &self.center {
            out = out.with_call("center", vec![ref_expr(target)]);
        }
        if !self.enabled {
            out = out.with_call("enabled", vec![b(false)]);
        }
        if self.allow_stretch {
            out = out.with_call("allow_stretch", vec![b(true)]);
        }
        if let Some(r) = self.virtual_end_length_ratio {
            out = out.with_call("virtual_end_length_ratio", vec![num(r as f64)]);
        }
        if !self.colliders.is_empty() {
            out = out.with_call(
                "colliders",
                vec![array(self.colliders.iter().map(ref_expr).collect())],
            );
        }
        if !self.world_collision {
            out = out.with_call("world_collision", vec![b(false)]);
        }
        if !self.avatar_collision {
            out = out.with_call("avatar_collision", vec![b(false)]);
        }
        if self.hit_radius != 0.0 {
            out = out.with_call("hit_radius", vec![num(self.hit_radius as f64)]);
        }
        if self.root.is_some() {
            out = out
                .with_call("stiffness", vec![num(self.stiffness as f64)])
                .with_call("drag_force", vec![num(self.drag_force as f64)])
                .with_call(
                    "gravity",
                    vec![
                        num(self.gravity_power as f64),
                        num(self.gravity_dir[0] as f64),
                        num(self.gravity_dir[1] as f64),
                        num(self.gravity_dir[2] as f64),
                    ],
                );
            if let Some(degrees) = self.max_swing {
                out = out.with_call("max_swing", vec![num(degrees as f64)]);
            }
        }
        out
    }
}

#[derive(Debug, Clone)]
pub struct SpringJointComponent {
    pub node: ComponentRef,
    pub stiffness: f32,
    pub drag_force: f32,
    pub gravity_power: f32,
    pub gravity_dir: [f32; 3],
    /// Per-joint swing limit in degrees, as on `SpringBoneComponent`.
    pub max_swing: Option<f32>,
    component: Option<ComponentId>,
}
impl SpringJointComponent {
    pub fn new(node: ComponentRef) -> Self {
        Self {
            node,
            stiffness: 1.0,
            drag_force: 0.4,
            gravity_power: 0.0,
            gravity_dir: [0.0, -1.0, 0.0],
            max_swing: None,
            component: None,
        }
    }
    pub fn query(selector: impl Into<String>) -> Self {
        Self::new(ComponentRef::Query(selector.into()))
    }
    pub fn stiffness(mut self, value: f32) -> Self {
        self.stiffness = value.max(0.0);
        self
    }
    pub fn drag_force(mut self, value: f32) -> Self {
        self.drag_force = value.clamp(0.0, 1.0);
        self
    }
    pub fn gravity(mut self, power: f32, direction: [f32; 3]) -> Self {
        self.gravity_power = power;
        self.gravity_dir = direction;
        self
    }
    pub fn max_swing(mut self, degrees: f32) -> Self {
        self.max_swing = Some(degrees.clamp(0.0, 180.0));
        self
    }
}
impl Component for SpringJointComponent {
    fn name(&self) -> &'static str {
        "spring_joint"
    }
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
    }
    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterSecondaryMotion {
                component_id: component,
            },
        );
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        let out = ce_call("SpringJoint", meow_meow_script::POSITIONAL_COMPONENT_CONSTRUCTOR, vec![ref_expr(&self.node)])
            .with_call("stiffness", vec![num(self.stiffness as f64)])
            .with_call("drag_force", vec![num(self.drag_force as f64)])
            .with_call(
                "gravity",
                vec![
                    num(self.gravity_power as f64),
                    num(self.gravity_dir[0] as f64),
                    num(self.gravity_dir[1] as f64),
                    num(self.gravity_dir[2] as f64),
                ],
            );
        match self.max_swing {
            Some(degrees) => out.with_call("max_swing", vec![num(degrees as f64)]),
            None => out,
        }
    }
}

pub const GENERATED_SIDECAR_MARKER: &str = "// @generated by cat-engine secondary motion\n";

/// Export the authored metadata below one GLTF instance to `<asset>.mms`.
/// Existing hand-authored modules are deliberately never overwritten.
pub fn export_secondary_motion_sidecar(
    world: &crate::engine::ecs::World,
    gltf_id: ComponentId,
) -> Result<std::path::PathBuf, String> {
    let gltf = world
        .get_component_by_id_as::<super::GLTFComponent>(gltf_id)
        .ok_or("target is not a GLTF component")?;
    let metadata = world
        .children_of(gltf_id)
        .iter()
        .copied()
        .find(|id| {
            world
                .get_component_by_id_as::<SecondaryMotionComponent>(*id)
                .is_some()
        })
        .ok_or("GLTF has no SecondaryMotion child")?;
    let path = std::path::PathBuf::from(format!("{}.mms", gltf.uri));
    if let Ok(old) = std::fs::read_to_string(&path) {
        if !old.starts_with(GENERATED_SIDECAR_MARKER) {
            return Err(format!(
                "refusing to overwrite hand-authored module '{}'",
                path.display()
            ));
        }
    }
    fn q(value: &str) -> String {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }
    let mut text = String::from(GENERATED_SIDECAR_MARKER);
    text.push_str("export fn secondary_motion() -> any {\n    return SecondaryMotion {\n");
    for chain_id in world.children_of(metadata) {
        let Some(chain) = world.get_component_by_id_as::<SpringBoneComponent>(*chain_id) else {
            continue;
        };
        text.push_str(&format!(
            "        SpringBone({})",
            q(&chain.stable_name)
        ));
        if let Some(center) = &chain.center {
            text.push_str(&format!(".center({})", q(&ref_surface(center))));
        }
        if !chain.enabled {
            text.push_str(".enabled(false)");
        }
        if chain.allow_stretch {
            text.push_str(".allow_stretch(true)");
        }
        if let Some(r) = chain.virtual_end_length_ratio {
            text.push_str(&format!(".virtual_end_length_ratio({r})"));
        }
        text.push_str(" {\n");
        for joint_id in world.children_of(*chain_id) {
            let Some(j) = world.get_component_by_id_as::<SpringJointComponent>(*joint_id) else {
                continue;
            };
            text.push_str(&format!("            SpringJoint({}).stiffness({}).drag_force({}).gravity({}, [{}, {}, {}])\n",q(&ref_surface(&j.node)),j.stiffness,j.drag_force,j.gravity_power,j.gravity_dir[0],j.gravity_dir[1],j.gravity_dir[2]));
        }
        text.push_str("        }\n");
    }
    text.push_str("    }\n}\n");
    let parent = path.parent().unwrap_or(std::path::Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!(
        "{}tmp",
        path.extension().and_then(|s| s.to_str()).unwrap_or("mms.")
    ));
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}
