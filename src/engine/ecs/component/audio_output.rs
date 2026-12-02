use super::Component;
use crate::engine::ecs::ComponentId;

/// Full volume within this many metres of the observer.
pub const DEFAULT_AUDIO_MIN_DISTANCE: f32 = 1.0;
/// Silent beyond this many metres.
pub const DEFAULT_AUDIO_MAX_DISTANCE: f32 = 40.0;

/// A group of audio sources mixed into the device output. With an
/// `AudioObserver` present the group is spatial by default: heard from its
/// nearest transform's position, with distance falloff between
/// `min_distance` and `max_distance` and left/right panning. `flat` opts
/// out (centred, full volume, as without an observer).
#[derive(Debug, Clone, Copy)]
pub struct AudioOutputComponent {
    /// Placeholder: when present, `AudioSystem` will try to start the default output stream.
    pub enabled: bool,
    pub spatial: bool,
    pub min_distance: f32,
    pub max_distance: f32,

    component: Option<ComponentId>,
}

impl AudioOutputComponent {
    pub fn new() -> Self {
        Self {
            enabled: true,
            spatial: true,
            min_distance: DEFAULT_AUDIO_MIN_DISTANCE,
            max_distance: DEFAULT_AUDIO_MAX_DISTANCE,
            component: None,
        }
    }

    pub fn off() -> Self {
        Self {
            enabled: false,
            ..Self::new()
        }
    }

    pub fn flat() -> Self {
        Self {
            spatial: false,
            ..Self::new()
        }
    }

    pub fn set_range(&mut self, min: f32, max: f32) -> Result<(), String> {
        if !min.is_finite() || !max.is_finite() || min <= 0.0 || max <= min {
            return Err("AudioOutput.range(min, max) requires 0 < min < max metres".into());
        }
        self.min_distance = min;
        self.max_distance = max;
        Ok(())
    }

    pub fn id(&self) -> Option<ComponentId> {
        self.component
    }
}

impl Default for AudioOutputComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for AudioOutputComponent {
    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
    }

    fn name(&self) -> &'static str {
        "audio_output"
    }

    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        if self.enabled {
            emit.push_intent_now(
                component,
                crate::engine::ecs::IntentValue::RegisterAudioOutput {
                    component_id: component,
                },
            );
            emit.push_intent_now(
                component,
                crate::engine::ecs::IntentValue::AudioGraphDirtyImmediate {
                    component_id: component,
                },
            );
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn encode(&self) -> std::collections::HashMap<String, serde_json::Value> {
        let mut map = std::collections::HashMap::new();
        map.insert("enabled".to_string(), serde_json::json!(self.enabled));
        map.insert("spatial".to_string(), serde_json::json!(self.spatial));
        map.insert("min_distance".to_string(), serde_json::json!(self.min_distance));
        map.insert("max_distance".to_string(), serde_json::json!(self.max_distance));
        map
    }

    fn decode(
        &mut self,
        data: &std::collections::HashMap<String, serde_json::Value>,
    ) -> Result<(), String> {
        if let Some(enabled) = data.get("enabled") {
            self.enabled = serde_json::from_value(enabled.clone())
                .map_err(|e| format!("Failed to decode enabled: {}", e))?;
        }
        if let Some(spatial) = data.get("spatial") {
            self.spatial = serde_json::from_value(spatial.clone())
                .map_err(|e| format!("Failed to decode spatial: {}", e))?;
        }
        let min = data.get("min_distance").and_then(|v| v.as_f64()).map(|v| v as f32);
        let max = data.get("max_distance").and_then(|v| v.as_f64()).map(|v| v as f32);
        if min.is_some() || max.is_some() {
            self.set_range(min.unwrap_or(self.min_distance), max.unwrap_or(self.max_distance))?;
        }
        Ok(())
    }
}
