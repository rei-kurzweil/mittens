use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::{Component, ComponentRef, ControllerHand};

/// What drives an avatar hand target (docs/task/hand-pose-driver-simulation.md).
///
/// Placed under the Transform an AVC names as a hand target
/// (`AVC.left_hand_target(...)` / `.right_hand_target(...)`), it names that
/// hand's source, an `XRHand`, which supplies pose validity, the hand basis
/// correction, the laser and the grip attachment. AVC places the target on
/// the source's tracked transform when it binds the arm.
///
/// While the source is tracked the target stays there (pass-through: the
/// arm follows tracking). While it isn't (a desktop player, an NPC), the
/// `HandPoseDriverSimulationSystem` moves the target: at rest the arm keeps
/// its animated pose; while `pointer` (optional) holds something or points
/// at something nearby, the arm reaches toward it, easing in and out.
#[derive(Debug, Clone, PartialEq)]
pub struct HandProxyComponent {
    pub hand: ControllerHand,
    pub source: ComponentRef,
    /// The pointer whose aim and grabs drive the hand while it isn't tracked.
    pub pointer: Option<ComponentRef>,
    /// Runtime: set when AVC binds the arm; not serialized.
    pub(crate) arm: Option<ProxyArm>,
    /// Runtime: the arm IK's weight while simulating (0 at rest, 1 reaching).
    pub(crate) weight: f32,
    /// Runtime: the simulation owns the target (the source isn't tracked).
    pub(crate) simulating: bool,
    /// Runtime: tracked, but the solved hand is away from the source (out of
    /// reach); reported as `HandProxySeparated:<target name>` /
    /// `HandProxyJoined:<target name>` DataEvents.
    pub(crate) separated: bool,
    /// Runtime: the last point aimed at, kept while easing out.
    pub(crate) aim: Option<[f32; 3]>,
    /// Runtime: the resolved pointer and the query revision it was resolved at.
    pub(crate) resolved_pointer: Option<(u64, Option<ComponentId>)>,
    /// Runtime: while the pointer holds something, how far from the shoulder
    /// the hand holds it (eased toward `hold_target`, which the mouse wheel
    /// sets); 0 until the first hold.
    pub(crate) hold_distance: f32,
    pub(crate) hold_target: f32,
    /// Runtime: the held hand's turn off the pointer's ray (radians, yaw
    /// about world up, pitch about the ray's right), from mouse look while
    /// Ctrl gives it this hand; cleared when the hold ends.
    pub(crate) hold_turn: [f32; 2],
}

/// The arm a proxy drives, recorded by AVC when it binds the arm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ProxyArm {
    pub avatar: ComponentId,
    pub controller: ComponentId,
    pub upper_arm: ComponentId,
    pub hand: ComponentId,
    /// Upper plus lower arm length at bind time (world metres).
    pub reach: f32,
}

impl HandProxyComponent {
    pub fn new(hand: ControllerHand, source: ComponentRef) -> Self {
        Self {
            hand,
            source,
            pointer: None,
            arm: None,
            weight: 0.0,
            simulating: false,
            separated: false,
            aim: None,
            resolved_pointer: None,
            hold_distance: 0.0,
            hold_target: 0.0,
            hold_turn: [0.0; 2],
        }
    }

    pub fn with_pointer(mut self, pointer: ComponentRef) -> Self {
        self.pointer = Some(pointer);
        self.resolved_pointer = None;
        self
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
        let surface = |reference: &ComponentRef| match reference {
            ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
            ComponentRef::Query(query) => s(query),
        };
        let side = match self.hand {
            ControllerHand::Left => "left",
            ControllerHand::Right => "right",
        };
        let mut node = ce_call("HandProxy", side, vec![surface(&self.source)]);
        if let Some(pointer) = &self.pointer {
            node = node.with_call("pointer", vec![surface(pointer)]);
        }
        node
    }
}
