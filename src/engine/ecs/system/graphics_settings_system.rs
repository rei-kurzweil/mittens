use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter};
use crate::engine::graphics::VisualWorld;
use crate::engine::graphics::deformation::SkinningInfluences;
use crate::engine::graphics::xr_resolution::XrResolutionInfo;

/// Requested amount of fixed XR foveation. This does not imply backend support.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum XrFoveationQuality {
    #[default]
    Off,
    Low,
    Medium,
    High,
}

impl XrFoveationQuality {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" => Some(Self::Off),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Host feedback is separate from the user's requested quality.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum XrFoveationStatus {
    #[default]
    Unavailable,
    Pending,
    Accepted,
    Failed,
}

impl XrFoveationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Pending => "pending",
            Self::Accepted => "accepted",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct XrFoveationFeedback {
    pub status: XrFoveationStatus,
    /// Last configuration applied by the rendering backend; not a measured speedup.
    pub applied: Option<XrFoveationQuality>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct XrRefreshRateFeedback {
    pub supported_hz: Vec<f32>,
    pub requested_hz: Option<f32>,
    pub current_hz: Option<f32>,
    pub rejected: bool,
}

pub const MIN_LOD_DISTANCE_SCALE: f32 = 0.25;
pub const MAX_LOD_DISTANCE_SCALE: f32 = 4.0;
/// Links added to (or taken from) every room graph's load distance.
pub const MIN_ROOM_LOAD_OFFSET: i32 = -2;
pub const MAX_ROOM_LOAD_OFFSET: i32 = 3;
pub const MIN_GLOW_LAYER_SCALE: f32 = 0.2;
pub const MAX_GLOW_LAYER_SCALE: f32 = 2.0;

/// Authoritative runtime graphics settings, independent of scene UI.
#[derive(Debug, Clone)]
pub struct GraphicsSettingsSystem {
    mirrors_enabled: bool,
    /// Reflections (cube probes) on, or each reflective surface's
    /// view-independent stand-in (renderer flag, see VisualWorld).
    reflections_enabled: bool,
    bloom_enabled: bool,
    bloom_layers: u32,
    detailed_destruction: bool,
    /// Multiplies every LOD threshold: above 1 levels switch farther away
    /// (more detail), below 1 nearer (cheaper).
    lod_distance_scale: f32,
    /// Added to every RoomGraph's load distance (links from the viewer's
    /// room that stay loaded), within each graph's min and max.
    room_load_offset: i32,
    /// Multiplies the layer count of MMS glow stacks (glow_stack.mms):
    /// below 1 fewer, brighter layers (less fill), above 1 more, fainter ones.
    glow_layer_scale: f32,
    skinning_influences: SkinningInfluences,
    mirror_quality_override: Option<i32>,
    secondary_motion_enabled: bool,
    secondary_motion_paused: bool,
    foveation_quality: XrFoveationQuality,
    foveation_feedback: XrFoveationFeedback,
    xr_refresh_override_hz: Option<f32>,
    xr_refresh_feedback: XrRefreshRateFeedback,
    xr_resolution_info: Option<XrResolutionInfo>,
}

impl Default for GraphicsSettingsSystem {
    fn default() -> Self {
        Self {
            mirrors_enabled: true,
            reflections_enabled: true,
            bloom_enabled: true,
            bloom_layers: 1,
            detailed_destruction: false,
            lod_distance_scale: 1.0,
            room_load_offset: 0,
            glow_layer_scale: 1.0,
            skinning_influences: SkinningInfluences::default(),
            mirror_quality_override: None,
            secondary_motion_enabled: true,
            secondary_motion_paused: false,
            foveation_quality: XrFoveationQuality::Off,
            foveation_feedback: XrFoveationFeedback::default(),
            xr_refresh_override_hz: None,
            xr_refresh_feedback: XrRefreshRateFeedback::default(),
            xr_resolution_info: None,
        }
    }
}

impl GraphicsSettingsSystem {
    pub fn xr_resolution_info(&self) -> Option<XrResolutionInfo> {
        self.xr_resolution_info
    }

    pub fn set_xr_resolution_info(
        &mut self,
        info: Option<XrResolutionInfo>,
        emit: &mut dyn SignalEmitter,
    ) {
        if self.xr_resolution_info != info {
            self.xr_resolution_info = info;
            Self::notify_changed(emit);
        }
    }

    pub fn xr_refresh_override_hz(&self) -> Option<f32> {
        self.xr_refresh_override_hz
    }

    pub fn set_xr_refresh_override_hz(
        &mut self,
        hz: f32,
        emit: &mut dyn SignalEmitter,
    ) -> Result<(), &'static str> {
        if !hz.is_finite() || hz < 0.0 {
            return Err("refresh rate must be positive Hz or 0 for the scene default");
        }
        let requested = (hz > 0.0).then_some(hz);
        if self.xr_refresh_override_hz != requested {
            self.xr_refresh_override_hz = requested;
            Self::notify_changed(emit);
        }
        Ok(())
    }

    pub fn xr_refresh_feedback(&self) -> &XrRefreshRateFeedback {
        &self.xr_refresh_feedback
    }

    pub fn set_xr_refresh_feedback(
        &mut self,
        feedback: &XrRefreshRateFeedback,
        emit: &mut dyn SignalEmitter,
    ) {
        if &self.xr_refresh_feedback != feedback {
            self.xr_refresh_feedback = feedback.clone();
            Self::notify_changed(emit);
        }
    }

    pub fn skinning_influences(&self) -> SkinningInfluences {
        self.skinning_influences
    }

    pub fn set_skinning_influences(
        &mut self,
        value: SkinningInfluences,
        emit: &mut dyn SignalEmitter,
    ) {
        if self.skinning_influences != value {
            self.skinning_influences = value;
            Self::notify_changed(emit);
        }
    }

    pub fn detailed_destruction(&self) -> bool {
        self.detailed_destruction
    }

    pub fn set_detailed_destruction(&mut self, enabled: bool, emit: &mut dyn SignalEmitter) {
        if self.detailed_destruction != enabled {
            self.detailed_destruction = enabled;
            Self::notify_changed(emit);
        }
    }

    pub fn lod_distance_scale(&self) -> f32 {
        self.lod_distance_scale
    }

    /// Clamped to [MIN_LOD_DISTANCE_SCALE, MAX_LOD_DISTANCE_SCALE].
    pub fn set_lod_distance_scale(&mut self, scale: f32, emit: &mut dyn SignalEmitter) {
        let scale = scale.clamp(MIN_LOD_DISTANCE_SCALE, MAX_LOD_DISTANCE_SCALE);
        if self.lod_distance_scale != scale {
            self.lod_distance_scale = scale;
            Self::notify_changed(emit);
        }
    }

    pub fn room_load_offset(&self) -> i32 {
        self.room_load_offset
    }

    /// Clamped to [MIN_ROOM_LOAD_OFFSET, MAX_ROOM_LOAD_OFFSET].
    pub fn set_room_load_offset(&mut self, offset: i32, emit: &mut dyn SignalEmitter) {
        let offset = offset.clamp(MIN_ROOM_LOAD_OFFSET, MAX_ROOM_LOAD_OFFSET);
        if self.room_load_offset != offset {
            self.room_load_offset = offset;
            Self::notify_changed(emit);
        }
    }

    pub fn glow_layer_scale(&self) -> f32 {
        self.glow_layer_scale
    }

    /// Clamped to [MIN_GLOW_LAYER_SCALE, MAX_GLOW_LAYER_SCALE].
    pub fn set_glow_layer_scale(&mut self, scale: f32, emit: &mut dyn SignalEmitter) {
        let scale = scale.clamp(MIN_GLOW_LAYER_SCALE, MAX_GLOW_LAYER_SCALE);
        if self.glow_layer_scale != scale {
            self.glow_layer_scale = scale;
            Self::notify_changed(emit);
        }
    }

    pub fn foveation_quality(&self) -> XrFoveationQuality {
        self.foveation_quality
    }

    pub fn foveation_feedback(&self) -> XrFoveationFeedback {
        self.foveation_feedback
    }

    pub fn set_foveation_feedback(
        &mut self,
        feedback: XrFoveationFeedback,
        emit: &mut dyn SignalEmitter,
    ) {
        if self.foveation_feedback != feedback {
            self.foveation_feedback = feedback;
            Self::notify_changed(emit);
        }
    }

    pub fn set_foveation_quality(
        &mut self,
        value: XrFoveationQuality,
        emit: &mut dyn SignalEmitter,
    ) {
        if self.foveation_quality != value {
            self.foveation_quality = value;
            if self.foveation_feedback.status != XrFoveationStatus::Unavailable {
                self.foveation_feedback.status = XrFoveationStatus::Pending;
            }
            Self::notify_changed(emit);
        }
    }

    pub fn bloom_enabled(&self) -> bool {
        self.bloom_enabled
    }
    pub fn bloom_layers(&self) -> u32 {
        self.bloom_layers
    }
    pub fn set_bloom_enabled(&mut self, value: bool, emit: &mut dyn SignalEmitter) {
        if self.bloom_enabled != value {
            self.bloom_enabled = value;
            Self::notify_changed(emit);
        }
    }
    pub fn set_bloom_layers(
        &mut self,
        value: u32,
        emit: &mut dyn SignalEmitter,
    ) -> Result<(), &'static str> {
        if !(1..=6).contains(&value) {
            return Err("bloom layer count must be in [1,6]");
        }
        if self.bloom_layers != value {
            self.bloom_layers = value;
            Self::notify_changed(emit);
        }
        Ok(())
    }

    pub fn mirrors_enabled(&self) -> bool {
        self.mirrors_enabled
    }

    /// Host dispatch runs on the engine thread. Apply synchronously so a
    /// following MMS getter observes this value, then queue UI notification.
    pub fn set_mirrors_enabled(&mut self, enabled: bool, emit: &mut dyn SignalEmitter) {
        if self.mirrors_enabled == enabled {
            return;
        }
        self.mirrors_enabled = enabled;
        Self::notify_changed(emit);
    }

    pub fn reflections_enabled(&self) -> bool {
        self.reflections_enabled
    }

    pub fn set_reflections_enabled(&mut self, enabled: bool, emit: &mut dyn SignalEmitter) {
        if self.reflections_enabled == enabled {
            return;
        }
        self.reflections_enabled = enabled;
        Self::notify_changed(emit);
    }

    pub fn mirror_quality_override(&self) -> Option<i32> {
        self.mirror_quality_override
    }

    pub fn set_mirror_quality(&mut self, quality: i32, emit: &mut dyn SignalEmitter) {
        self.update_mirror_quality(Some(quality.clamp(64, 2048)), emit);
    }

    pub fn reset_mirror_quality(&mut self, emit: &mut dyn SignalEmitter) {
        self.update_mirror_quality(None, emit);
    }

    fn update_mirror_quality(&mut self, quality: Option<i32>, emit: &mut dyn SignalEmitter) {
        if self.mirror_quality_override == quality {
            return;
        }
        self.mirror_quality_override = quality;
        Self::notify_changed(emit);
    }

    pub fn secondary_motion_enabled(&self) -> bool {
        self.secondary_motion_enabled
    }

    pub fn set_secondary_motion_enabled(&mut self, enabled: bool, emit: &mut dyn SignalEmitter) {
        if self.secondary_motion_enabled == enabled {
            return;
        }
        self.secondary_motion_enabled = enabled;
        Self::notify_changed(emit);
    }

    pub fn secondary_motion_paused(&self) -> bool {
        self.secondary_motion_paused
    }

    /// Pause integration while retaining the current deformed pose.
    pub fn set_secondary_motion_paused(&mut self, paused: bool, emit: &mut dyn SignalEmitter) {
        if self.secondary_motion_paused == paused {
            return;
        }
        self.secondary_motion_paused = paused;
        Self::notify_changed(emit);
    }

    fn notify_changed(emit: &mut dyn SignalEmitter) {
        emit.push_event(
            ComponentId::default(),
            EventSignal::DataEvent {
                name: "GraphicsSettingsChanged".into(),
                payload: None,
            },
        );
    }

    pub fn publish(&self, visuals: &mut VisualWorld) {
        visuals.set_bloom_settings(self.bloom_enabled, self.bloom_layers);
        visuals.set_skinning_influences(self.skinning_influences);
        visuals.set_mirror_captures_enabled(self.mirrors_enabled);
        visuals.set_reflections_enabled(self.reflections_enabled);
        visuals.set_mirror_quality_override(self.mirror_quality_override);
    }

    /// Scene/session replacement enables captures/motion and clears quality override.
    pub fn reset(&mut self) {
        *self = Self {
            xr_resolution_info: self.xr_resolution_info,
            ..Self::default()
        };
    }
}
