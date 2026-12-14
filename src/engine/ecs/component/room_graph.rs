use super::room::reference_expression;
use super::{Component, ComponentRef};
use crate::engine::ecs::ComponentId;
use crate::engine::ecs::system::room_graph_core::RoomGraphCore;

/// One link of a room graph: two rooms, and optionally a part standing
/// between them (a door, a grate) drawn while either room is loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomLinkSpec {
    pub a: ComponentRef,
    pub b: ComponentRef,
    pub part: Option<ComponentRef>,
}

/// A graph of rooms joined by links. The rooms within `load_distance`
/// links of the viewer's room are loaded (drawn); the rest are hidden but
/// keep their state and collision. The viewer is the active camera (the
/// XR head in VR). See docs/task/room-system-distance-streaming.md.
#[derive(Debug, Clone)]
pub struct RoomGraphComponent {
    pub load_distance: u32,
    pub links: Vec<RoomLinkSpec>,
    pub(crate) runtime: RoomGraphRuntime,
}

/// RoomSystem's state for a graph, kept on the component so script methods
/// (current, loaded, set_current, hold, view_from) reach it directly.
#[derive(Debug, Clone)]
pub(crate) struct RoomGraphRuntime {
    pub core: RoomGraphCore<ComponentId>,
    /// Resolved link parts: (room, room, part).
    pub parts: Vec<(ComponentId, ComponentId, ComponentId)>,
    /// A second viewpoint's room (looking through a camera elsewhere).
    pub view_from: Option<ComponentId>,
    /// Current-room changes made by scripts, for RoomSystem to signal.
    pub pending_changes: Vec<(Option<ComponentId>, ComponentId)>,
    /// `World::query_revision` the links were resolved at.
    pub resolved_at: Option<u64>,
}

impl RoomGraphComponent {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_distance(mut self, load_distance: u32) -> Self {
        self.load_distance = load_distance;
        self.runtime.core.set_load_distance(load_distance);
        self
    }

    pub fn link(mut self, a: ComponentRef, b: ComponentRef, part: Option<ComponentRef>) -> Self {
        self.links.push(RoomLinkSpec { a, b, part });
        self.runtime.resolved_at = None;
        self
    }
}

impl Default for RoomGraphComponent {
    fn default() -> Self {
        Self {
            load_distance: 1,
            links: Vec::new(),
            runtime: RoomGraphRuntime {
                core: RoomGraphCore::new(1),
                parts: Vec::new(),
                view_from: None,
                pending_changes: Vec::new(),
                resolved_at: None,
            },
        }
    }
}

impl Component for RoomGraphComponent {
    fn name(&self) -> &'static str {
        "room_graph"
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

        let mut expression = ce_call("RoomGraph", "load_distance", vec![num(self.load_distance as f64)]);
        for link in &self.links {
            let mut args = vec![reference_expression(&link.a), reference_expression(&link.b)];
            if let Some(part) = &link.part {
                args.push(reference_expression(part));
            }
            expression = expression.with_call("link", args);
        }
        expression
    }
}
