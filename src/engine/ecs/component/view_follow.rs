use super::Component;
use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::ComponentRef;

/// Places its transform where `source` is as seen from your eyes: in XR
/// third person, the view stands behind your avatar, so something you hold
/// (a controller) would show at the avatar, not where your hand is in front
/// of your eyes. `ViewFollow.source(ref)` on a transform puts it at the
/// source's world pose carried by the same offset as the view (first person
/// to third person), so a controller model under it shows your real hand
/// where it is relative to your head. Without a third-person view (first
/// person, desktop) it sits on the source.
///
/// `ViewFollowSystem` writes the owning transform every frame from the last
/// rendered frame's view offset.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewFollowComponent {
    pub source: ComponentRef,
    /// Runtime: the resolved source and the query revision it was resolved at.
    pub(crate) resolved: Option<(u64, Option<ComponentId>)>,
}

impl ViewFollowComponent {
    pub fn new(source: ComponentRef) -> Self {
        Self { source, resolved: None }
    }
}

impl Component for ViewFollowComponent {
    fn name(&self) -> &'static str {
        "view_follow"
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
        let surface = match &self.source {
            ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
            ComponentRef::Query(query) => s(query),
        };
        ce_call("ViewFollow", "source", vec![surface])
    }
}
