use super::{Component, ce_helpers::*};
use crate::engine::ecs::ComponentId;

/// A passive particle ragdoll for the humanoid avatar it is attached under
/// (docs/draft/particle-ragdolls.md). Attach it under a paused AvatarControl:
/// RagdollSystem seeds the body from the current pose, simulates it until
/// it stops moving (at most `max_seconds`) and writes the skeleton. Frozen, the pose holds and
/// the avatar's root moves under the body. Removing the component puts the
/// bones it wrote back as they were; the head target and root are left to
/// the script.
/// Body points a hand can hold, by name, as RagdollSystem's particle
/// indices (a test there checks they match).
pub(crate) const RAGDOLL_PARTS: [(&str, usize); 15] = [
    ("hips", 0),
    ("chest", 1),
    ("head", 3),
    ("left_shoulder", 5),
    ("right_shoulder", 6),
    ("left_hip", 7),
    ("right_hip", 8),
    ("left_elbow", 9),
    ("left_hand", 10),
    ("right_elbow", 11),
    ("right_hand", 12),
    ("left_knee", 13),
    ("left_foot", 14),
    ("right_knee", 15),
    ("right_foot", 16),
];

/// A hand holding the body: `particle` is pulled toward `anchor`'s world
/// position (a transform the grab moves, usually under the hand's pointer).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct RagdollGrab {
    pub anchor: ComponentId,
    pub particle: usize,
}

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
    /// Hands holding it. While any do it keeps simulating (a frozen body
    /// wakes); `max_seconds` counts again from the last release. Grabs
    /// whose anchor is removed are dropped by RagdollSystem.
    pub(crate) grabs: Vec<RagdollGrab>,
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
            grabs: Vec::new(),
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
        // Left pending on a frozen body, it would undo the next wake.
        self.freeze_requested = !self.frozen;
    }

    /// Holds `part` (a RAGDOLL_PARTS name) at `anchor`'s world position
    /// until released. One anchor holds one part; grabbing again moves it.
    pub fn grab(&mut self, part: &str, anchor: ComponentId) -> Result<(), String> {
        let particle = RAGDOLL_PARTS
            .iter()
            .find(|(name, _)| *name == part)
            .map(|&(_, index)| index)
            .ok_or_else(|| format!("unknown ragdoll part '{part}'"))?;
        self.grabs.retain(|grab| grab.anchor != anchor);
        self.grabs.push(RagdollGrab { anchor, particle });
        Ok(())
    }

    /// Lets go of whatever `anchor` holds.
    pub fn release(&mut self, anchor: ComponentId) {
        self.grabs.retain(|grab| grab.anchor != anchor);
    }

    /// How many hands hold the body.
    pub fn grab_count(&self) -> usize {
        self.grabs.len()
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
