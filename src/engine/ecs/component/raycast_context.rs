use super::{Component, ComponentRef};

/// A raycast space for the raycastable renderables and zones beneath it,
/// kept in the coordinates of its nearest transform (usually a vehicle body).
/// Its targets stay out of the world raycast index: they are a separately
/// built, local-space tree, so moving the vehicle never refits them.
///
/// A ray searches the context only when it starts inside `reach_zone` (the
/// vehicle plus an arm's length, say), tested in the vehicle's frame; without
/// one, every ray searches it. Long rays from farther away don't see its
/// targets, so keep what must be hit from anywhere (a vehicle's shootable
/// exterior) outside the context. See docs/task/raycast-contexts.md.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaycastContextComponent {
    pub enabled: bool,
    pub reach_zone: Option<ComponentRef>,
}

impl Default for RaycastContextComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl RaycastContextComponent {
    pub fn new() -> Self {
        Self {
            enabled: true,
            reach_zone: None,
        }
    }

    pub fn reach_zone(mut self, value: ComponentRef) -> Self {
        self.reach_zone = Some(value);
        self
    }

    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
}

impl Component for RaycastContextComponent {
    fn name(&self) -> &'static str {
        "raycast_context"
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
        use super::ce_helpers::*;
        let mut expression = ce("RaycastContext");
        if let Some(value) = &self.reach_zone {
            let reference = match value {
                ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
                ComponentRef::Query(query) => s(query),
            };
            expression = expression.with_call("reach_zone", vec![reference]);
        }
        if !self.enabled {
            expression = expression.with_call("enabled", vec![b(false)]);
        }
        expression
    }
}
