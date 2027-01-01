//! Motion blending for replicated objects (docs/task/multiplayer-motion-blending.md).
//!
//! `MotionBlend` sits directly under the transform it drives, on the
//! receiving side: network corrections go to the blend, and
//! `MultiplayerBlendingSystem` moves the transform smoothly toward each one.
//! `MotionProbe` sits under a transform on the sending side and measures its
//! velocity, acceleration and spin, to send along with its pose.
use super::Component;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter};

/// The space a blend or probe works in: world, or local to the target's
/// parent (heads and hands under a root). A probe can also work relative to
/// the shared vehicle carrying its target, or the world while nothing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MotionSpace {
    #[default]
    World,
    Local,
    Carrier,
}

impl MotionSpace {
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "world" => Some(Self::World),
            "local" => Some(Self::Local),
            "carrier" => Some(Self::Carrier),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::World => "world",
            Self::Local => "local",
            Self::Carrier => "carrier",
        }
    }
}

/// One correction as the sender had it. Missing velocity, acceleration or
/// spin are estimated from the previous correction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionCorrection {
    pub translation: [f32; 3],
    pub rotation_quat_xyzw: [f32; 4],
    pub linear: Option<[f32; 3]>,
    pub acceleration: Option<[f32; 3]>,
    pub angular: Option<[f32; 3]>,
}

/// What a blend is doing between corrections; owned by the system's pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MotionBlendState {
    /// The vehicle the poses and motion below are relative to; world without
    /// one. `written` is always in the blend's own space.
    pub carrier: Option<ComponentId>,
    /// The pose the blend shows (and wrote last).
    pub shown_translation: [f32; 3],
    pub shown_rotation: [f32; 4],
    /// Steering toward the last correction's target, over `over` seconds.
    pub blend_linear: [f32; 3],
    pub blend_angular: [f32; 3],
    /// The last correction's own motion, followed once the steering ends.
    pub follow_linear: [f32; 3],
    pub follow_acceleration: [f32; 3],
    pub follow_angular: [f32; 3],
    /// Seconds since the last correction was applied.
    pub since: f32,
    /// The previous correction and when it was applied (system seconds), for
    /// estimating missing velocities.
    pub previous: Option<(MotionCorrection, f64)>,
    /// The pose written last, to notice another writer on the target.
    pub written: Option<([f32; 3], [f32; 4])>,
}

#[derive(Debug, Clone)]
pub struct MotionBlendComponent {
    /// Seconds to steer onto each correction's prediction (T).
    pub over: f32,
    /// Errors past this many metres snap instead of blending.
    pub snap: f32,
    /// Seconds without a correction before the blend eases to a stop.
    pub settle: f32,
    pub space: MotionSpace,
    pub enabled: bool,
    /// Stored by `correct()`; applied on the system's next pass.
    pub pending: Option<MotionCorrection>,
    /// Stored by `snap_to()`; applied before any pending correction.
    pub pending_snap: Option<([f32; 3], [f32; 4])>,
    /// The shared vehicle (`Mountable.shared`) the pending poses are relative
    /// to; world-space blends only.
    pub pending_carrier: Option<String>,
    /// Metres between the shown pose and the last correction when it arrived.
    pub error: f32,
    /// The transform this blend drives (its parent), cached at resolve.
    pub target: Option<ComponentId>,
    pub state: Option<MotionBlendState>,
    /// Another writer on the target has been reported.
    pub foreign_writer_reported: bool,
    component: Option<ComponentId>,
}

impl Default for MotionBlendComponent {
    fn default() -> Self {
        Self {
            over: 0.075,
            snap: 2.0,
            settle: 0.15,
            space: MotionSpace::World,
            enabled: true,
            pending: None,
            pending_snap: None,
            pending_carrier: None,
            error: 0.0,
            target: None,
            state: None,
            foreign_writer_reported: false,
            component: None,
        }
    }
}

impl MotionBlendComponent {
    /// Hand the transform back to local code, or take it again (starting
    /// from wherever the transform is).
    pub fn set_enabled(&mut self, enabled: bool) {
        if self.enabled != enabled {
            self.enabled = enabled;
            self.state = None;
        }
    }
}

impl Component for MotionBlendComponent {
    fn name(&self) -> &'static str {
        "motion_blend"
    }

    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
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
            IntentValue::RegisterMotionBlending {
                component_id: component,
            },
        );
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        let defaults = Self::default();
        let mut ce = ce_call("MotionBlend", "over", vec![num(self.over as f64)]);
        if self.snap != defaults.snap {
            ce = ce.with_call("snap", vec![num(self.snap as f64)]);
        }
        if self.settle != defaults.settle {
            ce = ce.with_call("settle", vec![num(self.settle as f64)]);
        }
        if self.space != defaults.space {
            ce = ce.with_call("space", vec![s(self.space.as_str())]);
        }
        ce
    }
}

/// Smoothed motion of the probed transform, refreshed each frame.
#[derive(Debug, Clone, Default)]
pub struct MotionProbeComponent {
    pub space: MotionSpace,
    pub linear: [f32; 3],
    pub acceleration: [f32; 3],
    pub angular: [f32; 3],
    /// The transform this probe measures (its parent), cached at resolve.
    pub target: Option<ComponentId>,
    /// The shared vehicle this frame's measurements are relative to
    /// (`MotionSpace::Carrier`), and its id.
    pub carrier: Option<(ComponentId, String)>,
    /// The name of the seat the target sits on aboard it, if any
    /// (`Mountable.seat`).
    pub seat: Option<String>,
    /// Metres above that seat, on something that was on it.
    pub seat_lift: f32,
    /// Metres ahead of that seat, in someone's lap.
    pub seat_forward: f32,
    /// Last frame's pose, to difference against, and to send.
    pub previous: Option<([f32; 3], [f32; 4])>,
    component: Option<ComponentId>,
}

impl Component for MotionProbeComponent {
    fn name(&self) -> &'static str {
        "motion_probe"
    }

    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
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
            IntentValue::RegisterMotionBlending {
                component_id: component,
            },
        );
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        ce_call("MotionProbe", "space", vec![s(self.space.as_str())])
    }
}
