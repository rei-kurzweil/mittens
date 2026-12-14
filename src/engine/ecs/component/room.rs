use super::{Component, ComponentRef};

/// A room in a room graph: its subtree is its contents, drawn only while
/// the room is loaded. Its region zones decide when the viewer is in it.
/// A room with no region (e.g. "outside") is only made current by
/// `RoomGraph.set_current`. Rooms join a graph through its links; see
/// RoomGraphComponent and docs/task/room-system-distance-streaming.md.
#[derive(Debug, Clone, Default)]
pub struct RoomComponent {
    /// Zones whose volumes count as being in this room.
    pub regions: Vec<ComponentRef>,
    /// Rooms also loaded while this one is current (one way, not a link).
    pub with: Vec<ComponentRef>,
    /// Its name on maps.
    pub label: Option<String>,
    /// Whether its graph has it loaded; written by RoomSystem.
    pub(crate) loaded: bool,
}

impl RoomComponent {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn region(mut self, zone: ComponentRef) -> Self {
        self.regions.push(zone);
        self
    }

    pub fn with(mut self, room: ComponentRef) -> Self {
        self.with.push(room);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
}

pub(crate) fn reference_expression(value: &ComponentRef) -> crate::scripting::ast::Expression {
    use super::ce_helpers::s;
    match value {
        ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
        ComponentRef::Query(query) => s(query),
    }
}

impl Component for RoomComponent {
    fn name(&self) -> &'static str {
        "room"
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

        let mut expression = ce("Room");
        for zone in &self.regions {
            expression = expression.with_call("region", vec![reference_expression(zone)]);
        }
        for room in &self.with {
            expression = expression.with_call("with", vec![reference_expression(room)]);
        }
        if let Some(label) = &self.label {
            expression = expression.with_call("label", vec![s(label)]);
        }
        expression
    }
}
