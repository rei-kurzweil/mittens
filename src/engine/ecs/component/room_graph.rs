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
    /// Bounds on the load distance once the graphics setting's offset is
    /// added (GraphicsSettings.rooms): at least `min_load_distance` (default
    /// 1, or 0 when authored 0), at most `max_load_distance` (default none).
    pub min_load_distance: Option<u32>,
    pub max_load_distance: Option<u32>,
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

    pub fn min_load_distance(mut self, distance: u32) -> Self {
        self.min_load_distance = Some(distance);
        self
    }

    pub fn max_load_distance(mut self, distance: u32) -> Self {
        self.max_load_distance = Some(distance);
        self
    }

    /// The load distance with the graphics setting's `offset` applied,
    /// within this graph's bounds.
    pub fn effective_load_distance(&self, offset: i32) -> u32 {
        let low = self.min_load_distance.unwrap_or(self.load_distance.min(1));
        let high = self.max_load_distance.unwrap_or(u32::MAX).max(low);
        let shifted = (i64::from(self.load_distance) + i64::from(offset)).max(0);
        u32::try_from(shifted).unwrap_or(u32::MAX).clamp(low, high)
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
            min_load_distance: None,
            max_load_distance: None,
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
        if let Some(distance) = self.min_load_distance {
            expression = expression.with_call("min_load_distance", vec![num(distance as f64)]);
        }
        if let Some(distance) = self.max_load_distance {
            expression = expression.with_call("max_load_distance", vec![num(distance as f64)]);
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_offset_stays_within_the_graphs_bounds() {
        let graph = RoomGraphComponent::new().load_distance(1);
        assert_eq!(graph.effective_load_distance(0), 1);
        assert_eq!(graph.effective_load_distance(2), 3);
        // Never down to the current room alone by default.
        assert_eq!(graph.effective_load_distance(-2), 1);
        let bounded = RoomGraphComponent::new()
            .load_distance(2)
            .min_load_distance(2)
            .max_load_distance(3);
        assert_eq!(bounded.effective_load_distance(-2), 2);
        assert_eq!(bounded.effective_load_distance(3), 3);
        // An authored 0 (only the current room) stays allowed.
        assert_eq!(RoomGraphComponent::new().load_distance(0).effective_load_distance(-1), 0);
    }
}
