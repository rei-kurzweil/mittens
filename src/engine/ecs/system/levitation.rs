//! The mouse wheel's say over how far a desktop pointer levitates what it
//! holds. Items that go into a hand follow the avatar's arm instead, whose
//! reach the wheel changes in `HandPoseDriverSimulationSystem`.
use crate::utils::math::{vec3_add, vec3_scale};

/// Metres per wheel line. The held object eases toward its new place.
const WHEEL_STEP: f32 = 0.05;
/// The wheel takes things no farther than this, unless they began farther.
const FAR: f32 = 3.0;

#[derive(Debug, Clone, Copy)]
pub(super) struct Levitation {
    /// One world metre along the grabbing ray, in the pointer parent's space.
    step_local: [f32; 3],
    /// From the ray's origin to the held object's near side, in world metres.
    clearance: f32,
    far: f32,
}

impl Levitation {
    pub(super) fn new(step_local: [f32; 3], clearance: f32) -> Self {
        Self {
            step_local,
            clearance,
            far: clearance.max(FAR),
        }
    }

    /// `destination` after turning the wheel by `lines` (up moves it away).
    pub(super) fn scrolled(&mut self, destination: [f32; 3], lines: f32) -> [f32; 3] {
        let clearance = (self.clearance + lines * WHEEL_STEP).clamp(0.0, self.far);
        let moved = clearance - self.clearance;
        self.clearance = clearance;
        vec3_add(destination, vec3_scale(self.step_local, moved))
    }
}
