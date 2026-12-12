use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::Component;

/// Marks its parent transform as one clickable unit for the editor.
///
/// A click on any renderable under a transform with a `Group {}` child
/// selects that transform (the nearest such ancestor), not the clicked part's
/// own transform, so a platform's meshes, far box and collider move together.
/// It does no transforming itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct GroupComponent {
    component: Option<ComponentId>,
}

impl GroupComponent {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Component for GroupComponent {
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
    }

    fn name(&self) -> &'static str {
        "group"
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
        use crate::engine::ecs::component::ce_helpers::*;
        ce("Group")
    }
}
