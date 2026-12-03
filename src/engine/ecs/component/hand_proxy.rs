use crate::engine::ecs::component::{Component, ComponentRef, ControllerHand};

/// What drives an avatar hand target (docs/task/hand-pose-driver-simulation.md).
///
/// Placed under the Transform an AVC names as a hand target
/// (`AVC.left_hand_target(...)` / `.right_hand_target(...)`), it names that
/// hand's tracked source, an `XRHand`. The arm chases the target; the
/// source supplies pose validity, the hand basis correction, the laser and
/// grip attachment, as a directly discovered `XRHand` does.
///
/// Mode: pass-through. AVC places the target on the source's tracked
/// transform when it binds the arm, so the arm follows tracking exactly as
/// before. Reach, point and hold modes, which move the target themselves,
/// come later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandProxyComponent {
    pub hand: ControllerHand,
    pub source: ComponentRef,
}

impl HandProxyComponent {
    pub fn new(hand: ControllerHand, source: ComponentRef) -> Self {
        Self { hand, source }
    }
}

impl Component for HandProxyComponent {
    fn name(&self) -> &'static str {
        "hand_proxy"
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
        let source = match &self.source {
            ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
            ComponentRef::Query(query) => s(query),
        };
        let side = match self.hand {
            ControllerHand::Left => "left",
            ControllerHand::Right => "right",
        };
        ce_call("HandProxy", side, vec![source])
    }
}
