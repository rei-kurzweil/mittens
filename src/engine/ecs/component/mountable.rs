use super::{Component, ComponentRef};
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter};

/// The last fixed step of a mountable that carries someone (a carry deck, or
/// a seat with a rider): its frame's world matrix before and after. Runtime
/// only, kept by attachment_carry.rs and read by `carrier_of`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CarrierMotion {
    pub vehicle: ComponentId,
    pub frame: ComponentId,
    pub now: [[f32; 4]; 4],
    pub previous: [[f32; 4]; 4],
    pub step_sec: f32,
}

const DEFAULT_VERB: &str = "sit";

/// Declares a single-seat attachment destination for a Rider.
#[derive(Debug, Clone, PartialEq)]
pub struct MountableComponent {
    pub entry_zone: Option<ComponentRef>,
    pub mount_anchor: Option<ComponentRef>,
    pub dismount_anchor: Option<ComponentRef>,
    /// A free seat takes any registered Rider whose movement root enters this
    /// zone, without a grip (jumping into a truck bed).
    pub auto_mount_zone: Option<ComponentRef>,
    /// Players get in by themselves: a desktop grip on its owner, or the XR
    /// seat button (seat_button.rs).
    pub on_grip: bool,
    pub enabled: bool,
    /// A deck rather than a seat: riders whose movement root enters
    /// `auto_mount_zone` follow this mountable's frame (translation and yaw)
    /// while it stays inside `entry_zone`, keeping their own walking,
    /// velocity and offset. No occupant limit, no snapping, no grip.
    pub carry: bool,
    /// The CollisionContext carried riders collide with while aboard.
    pub context: Option<ComponentRef>,
    /// How much of the air a carry deck takes with it, 0 to 1: 0 an open
    /// deck (a truck bed: still air, so riders' hair streams in the wind),
    /// 1 an enclosed car (its air moves with it, so only riders' own motion
    /// moves their hair). Secondary motion follows the deck by this much.
    pub air: f32,
    /// The name every peer knows this mountable's vehicle by (the transform
    /// it sits on), so a rider's pose can be sent relative to the vehicle
    /// (`MotionProbe.space("carrier")`). Unique in the scene.
    pub shared_id: Option<String>,
    /// Where a rider's hips go: a transform midway between the hip joints,
    /// facing -Z. Riders sit there (`BodyMode::Seated`); without one they
    /// stay standing at the mount anchor (a turret).
    pub seat: Option<ComponentRef>,
    /// A box over the seat (`Zone.cube`), its floor on the cushion and as wide
    /// as a sitter. Riders sit on top of loose items in it, lifted at most the
    /// box's height (seat_stack.rs).
    pub cushion: Option<ComponentRef>,
    /// What getting in is called, after "press B to".
    pub verb: String,
    pub(crate) motion: Option<CarrierMotion>,
}

impl Default for MountableComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl MountableComponent {
    pub fn new() -> Self {
        Self {
            entry_zone: None,
            mount_anchor: None,
            dismount_anchor: None,
            auto_mount_zone: None,
            on_grip: true,
            enabled: true,
            carry: false,
            context: None,
            air: 0.0,
            shared_id: None,
            seat: None,
            cushion: None,
            verb: DEFAULT_VERB.into(),
            motion: None,
        }
    }

    pub fn carry(mut self) -> Self {
        self.carry = true;
        self.on_grip = false;
        self
    }

    pub fn context(mut self, value: ComponentRef) -> Self {
        self.context = Some(value);
        self
    }

    pub fn air(mut self, value: f32) -> Self {
        self.air = if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 };
        self
    }

    pub fn seat(mut self, value: ComponentRef) -> Self {
        self.seat = Some(value);
        self
    }

    pub fn cushion(mut self, value: ComponentRef) -> Self {
        self.cushion = Some(value);
        self
    }

    pub fn verb(mut self, verb: &str) -> Self {
        self.verb = verb.to_string();
        self
    }

    /// An empty id is none.
    pub fn shared(mut self, id: &str) -> Self {
        self.shared_id = (!id.is_empty()).then(|| id.to_string());
        self
    }

    pub fn entry_zone(mut self, value: ComponentRef) -> Self {
        self.entry_zone = Some(value);
        self
    }

    pub fn mount_anchor(mut self, value: ComponentRef) -> Self {
        self.mount_anchor = Some(value);
        self
    }

    pub fn dismount_anchor(mut self, value: ComponentRef) -> Self {
        self.dismount_anchor = Some(value);
        self
    }

    pub fn auto_mount_zone(mut self, value: ComponentRef) -> Self {
        self.auto_mount_zone = Some(value);
        self
    }

    pub fn on_grip(mut self) -> Self {
        self.on_grip = true;
        self
    }

    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = value;
        self
    }
}

impl Component for MountableComponent {
    fn name(&self) -> &'static str {
        "mountable"
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn init(&mut self, emit: &mut dyn SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            IntentValue::RegisterMountable {
                component_id: component,
            },
        );
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        use crate::scripting::ast::Expression;

        fn reference(value: &ComponentRef) -> Expression {
            match value {
                ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
                ComponentRef::Query(query) => s(query),
            }
        }

        let mut expression = ce("Mountable");
        if let Some(value) = &self.entry_zone {
            expression = expression.with_call("entry_zone", vec![reference(value)]);
        }
        if let Some(value) = &self.mount_anchor {
            expression = expression.with_call("mount_anchor", vec![reference(value)]);
        }
        if let Some(value) = &self.dismount_anchor {
            expression = expression.with_call("dismount_anchor", vec![reference(value)]);
        }
        if let Some(value) = &self.auto_mount_zone {
            expression = expression.with_call("auto_mount_zone", vec![reference(value)]);
        }
        if self.carry {
            expression = expression.with_call("carry", vec![]);
        }
        if let Some(value) = &self.context {
            expression = expression.with_call("context", vec![reference(value)]);
        }
        if self.air != 0.0 {
            expression = expression.with_call("air", vec![num(self.air as f64)]);
        }
        if let Some(value) = &self.seat {
            expression = expression.with_call("seat", vec![reference(value)]);
        }
        if let Some(value) = &self.cushion {
            expression = expression.with_call("cushion", vec![reference(value)]);
        }
        if let Some(id) = &self.shared_id {
            expression = expression.with_call("shared", vec![s(id)]);
        }
        if self.verb != DEFAULT_VERB {
            expression = expression.with_call("verb", vec![s(&self.verb)]);
        }
        if self.on_grip {
            expression = expression.with_call("on_grip", vec![]);
        }
        if !self.enabled {
            expression = expression.with_call("enabled", vec![b(false)]);
        }
        expression
    }
}
