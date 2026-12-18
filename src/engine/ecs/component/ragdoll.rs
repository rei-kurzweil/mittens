use super::{Component, ce_helpers::*};
use crate::engine::ecs::ComponentId;

/// A passive particle ragdoll for the humanoid avatar it is attached under
/// (docs/draft/particle-ragdolls.md). Attach it under a paused AvatarControl:
/// RagdollSystem seeds the body from the current pose, simulates it for at
/// most `max_seconds` and writes the skeleton. Frozen, the pose holds and
/// the avatar's root moves under the body. Removing the component puts the
/// bones it wrote back as they were; the head target and root are left to
/// the script.
#[derive(Debug, Clone)]
pub struct RagdollComponent {
    component: Option<ComponentId>,
    pub max_seconds: f32,
    /// World height of the floor plane. Without one, the lowest point of the
    /// body when it is bound.
    pub floor: Option<f32>,
    /// Fraction of a resting particle's sliding removed each step.
    pub friction: f32,
    /// Velocity lost per second.
    pub damping: f32,
    // Requests from scripts, taken by RagdollSystem on its next tick.
    pub(crate) pending_launch: Option<[f32; 3]>,
    pub(crate) pending_pushes: Vec<([f32; 3], [f32; 3])>,
    pub(crate) freeze_requested: bool,
    // Published by RagdollSystem.
    pub frozen: bool,
    /// The body's mean velocity in m/s, world space.
    pub velocity: [f32; 3],
    pub diagnostic: Option<String>,
}

impl Default for RagdollComponent {
    fn default() -> Self {
        Self {
            component: None,
            max_seconds: 8.0,
            floor: None,
            friction: 0.6,
            damping: 0.1,
            pending_launch: None,
            pending_pushes: Vec::new(),
            freeze_requested: false,
            frozen: false,
            velocity: [0.0; 3],
            diagnostic: None,
        }
    }
}

impl RagdollComponent {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every particle starts moving at `velocity` (m/s, world space).
    pub fn launch(&mut self, velocity: [f32; 3]) {
        self.pending_launch = Some(velocity);
    }

    /// Adds `delta_velocity` (m/s, world space) to the body around `point`,
    /// fading out over about a third of its height.
    pub fn push(&mut self, point: [f32; 3], delta_velocity: [f32; 3]) {
        self.pending_pushes.push((point, delta_velocity));
    }

    pub fn freeze(&mut self) {
        self.freeze_requested = true;
    }
}

impl Component for RagdollComponent {
    fn name(&self) -> &'static str {
        "ragdoll"
    }
    fn set_id(&mut self, id: ComponentId) {
        self.component = Some(id);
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
        let mut expression = ce("Ragdoll")
            .with_call("max_seconds", vec![num(self.max_seconds as f64)])
            .with_call("friction", vec![num(self.friction as f64)])
            .with_call("damping", vec![num(self.damping as f64)]);
        if let Some(floor) = self.floor {
            expression = expression.with_call("floor", vec![num(floor as f64)]);
        }
        expression
    }
}
