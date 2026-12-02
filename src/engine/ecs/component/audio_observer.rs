use super::Component;
use crate::engine::ecs::ComponentId;

/// The ears for spatial audio: placed on the local player's rig (usually the
/// head), it takes its position and facing from its nearest transform. While
/// one is enabled, `AudioOutput`s are heard from where they are relative to
/// it (docs/spec/spatial-audio.md); with none, everything plays flat.
///
/// It registers through `RegisterAudioOutput`, which the audio system routes
/// by component type.
#[derive(Debug, Clone, Copy)]
pub struct AudioObserverComponent {
    pub enabled: bool,
}

impl AudioObserverComponent {
    pub fn new() -> Self {
        Self { enabled: true }
    }

    pub fn off() -> Self {
        Self { enabled: false }
    }
}

impl Default for AudioObserverComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for AudioObserverComponent {
    fn name(&self) -> &'static str {
        "audio_observer"
    }

    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterAudioOutput {
                component_id: component,
            },
        );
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
        Ok(())
    }
}
