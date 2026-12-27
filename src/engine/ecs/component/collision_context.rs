use super::{Component, ComponentRef};

/// A collision space for the zones beneath it, kept in the coordinates of its
/// nearest transform (usually a vehicle body). Its zones stay out of the world
/// broad phase: they are a separately built, local-space tree, so moving the
/// vehicle never refits them, and only movers whose outbound context is this
/// one collide with them. With `passthrough`, those movers also collide with
/// the world, except for zones under this context's frame (the vehicle's own
/// exterior), or under `exclude` when set: a context on a tilting chassis can
/// still exclude the whole vehicle root.
///
/// An `overlay` context is instead queried by every mover near its frame, in
/// addition to the mover's own space: a layer of extra colliders, such as an
/// avatar's limbs, that only matter up close. A mover never collides with
/// overlay zones under its own body.
///
/// With `step_barrier`, a vehicle moved by a physics step doesn't update the
/// world matrices of what's under its context until the frame's last step is
/// done: once a frame, not once a step (system/transform_deferral.rs). The
/// steps' contacts already use the context's own coordinates. Anything under
/// it that a step moves or needs in the world (a `Velocity`, `PathConstraint`,
/// `Mountable` or sliding collider) still updates every step. Set it where
/// the context is made; keep zones that are outside the context from taking
/// their frame (`Zone.at`) from inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollisionContextComponent {
    pub passthrough: bool,
    pub enabled: bool,
    pub exclude: Option<ComponentRef>,
    pub overlay: bool,
    pub step_barrier: bool,
}

impl Default for CollisionContextComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl CollisionContextComponent {
    pub fn new() -> Self {
        Self {
            passthrough: true,
            enabled: true,
            exclude: None,
            overlay: false,
            step_barrier: false,
        }
    }

    pub fn overlay(mut self, value: bool) -> Self {
        self.overlay = value;
        self
    }

    pub fn step_barrier(mut self, value: bool) -> Self {
        self.step_barrier = value;
        self
    }

    pub fn exclude(mut self, value: ComponentRef) -> Self {
        self.exclude = Some(value);
        self
    }

    pub fn passthrough(mut self, value: bool) -> Self {
        self.passthrough = value;
        self
    }

    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
}

impl Component for CollisionContextComponent {
    fn name(&self) -> &'static str {
        "collision_context"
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
        let mut expression = ce("CollisionContext");
        if !self.passthrough {
            expression = expression.with_call("passthrough", vec![b(false)]);
        }
        if !self.enabled {
            expression = expression.with_call("enabled", vec![b(false)]);
        }
        if self.overlay {
            expression = expression.with_call("overlay", vec![b(true)]);
        }
        if self.step_barrier {
            expression = expression.with_call("step_barrier", vec![b(true)]);
        }
        if let Some(value) = &self.exclude {
            let reference = match value {
                ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
                ComponentRef::Query(query) => s(query),
            };
            expression = expression.with_call("exclude", vec![reference]);
        }
        expression
    }
}
