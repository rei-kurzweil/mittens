//! Webcam body tracking from the MediaPipe sidecar (tools/mediapipe).
//!
//! Configuration and status only; `MediaPipeTrackingSystem` owns the socket,
//! filtering, calibration and the tracked pose. The tracked pose is expressed
//! in the space of the nearest Transform at or above this component, with the
//! floor at y = 0 below the hips.
use super::Component;
use crate::engine::ecs::{ComponentId, IntentValue, SignalEmitter};

pub const DEFAULT_LISTEN: &str = "127.0.0.1:7300";
pub const DEFAULT_SIDECAR: &str = "127.0.0.1:7301";

#[derive(Debug, Clone)]
pub struct MediaPipeTrackingComponent {
    /// Local address the engine binds.
    pub listen: String,
    /// The sidecar's bound address; only its declarations are accepted.
    pub sidecar: String,
    /// Mirror-image mapping: your right side drives the avatar's left.
    pub mirror: bool,
    pub scale: f32,
    /// One Euro filter: minimum cutoff (Hz) and speed coefficient.
    pub min_cutoff: f32,
    pub beta: f32,
    /// Extra extrapolation beyond the current frame, in milliseconds.
    pub prediction_ms: f32,
    pub debug: bool,
    /// As a child of AVC: drive the avatar's legs (hips down) from the
    /// webcam, placed under its XR-driven pelvis.
    pub legs: bool,
    pub(crate) calibrate_requested: bool,
    /// Written by the system each frame.
    pub(crate) tracking: bool,
    pub(crate) calibrated: bool,
    /// Capture-to-receipt time of the latest sample.
    pub(crate) latency_ms: f32,
}

impl MediaPipeTrackingComponent {
    pub fn on() -> Self {
        Self {
            listen: DEFAULT_LISTEN.into(),
            sidecar: DEFAULT_SIDECAR.into(),
            mirror: false,
            scale: 1.0,
            min_cutoff: 1.5,
            beta: 0.5,
            prediction_ms: 0.0,
            debug: false,
            legs: false,
            calibrate_requested: false,
            tracking: false,
            calibrated: false,
            latency_ms: 0.0,
        }
    }
    pub fn listen(address: impl Into<String>) -> Self {
        Self {
            listen: address.into(),
            ..Self::on()
        }
    }
    pub fn tracking(&self) -> bool {
        self.tracking
    }
    pub fn calibrated(&self) -> bool {
        self.calibrated
    }
    pub fn latency_ms(&self) -> f32 {
        self.latency_ms
    }
    /// Take the current pose as standing: facing direction and floor height.
    pub fn request_calibration(&mut self) {
        self.calibrate_requested = true;
    }
}

impl Default for MediaPipeTrackingComponent {
    fn default() -> Self {
        Self::on()
    }
}

impl Component for MediaPipeTrackingComponent {
    fn name(&self) -> &'static str {
        "mediapipe_tracking"
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn init(&mut self, emit: &mut dyn SignalEmitter, component_id: ComponentId) {
        emit.push_intent_now(
            component_id,
            IntentValue::RegisterMediaPipeTracking { component_id },
        );
    }
    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        let mut ce = if self.listen == DEFAULT_LISTEN {
            ce_call("MediaPipeTracking", "on", vec![])
        } else {
            ce_call("MediaPipeTracking", "listen", vec![s(&self.listen)])
        };
        if self.sidecar != DEFAULT_SIDECAR {
            ce = ce.with_call("from", vec![s(&self.sidecar)]);
        }
        if self.mirror {
            ce = ce.with_call("mirror", vec![b(true)]);
        }
        if self.scale != 1.0 {
            ce = ce.with_call("scale", vec![num(self.scale as f64)]);
        }
        if (self.min_cutoff, self.beta) != (1.5, 0.5) {
            ce = ce.with_call(
                "smoothing",
                vec![num(self.min_cutoff as f64), num(self.beta as f64)],
            );
        }
        if self.prediction_ms != 0.0 {
            ce = ce.with_call("prediction_ms", vec![num(self.prediction_ms as f64)]);
        }
        if self.debug {
            ce = ce.with_call("debug", vec![b(true)]);
        }
        if self.legs {
            ce = ce.with_call("legs", vec![b(true)]);
        }
        ce
    }
}
