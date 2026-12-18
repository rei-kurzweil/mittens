use super::{Component, ComponentRef};
use crate::engine::ecs::ComponentId;

/// Where a stream's PCM comes from. The producer itself (a voice worker)
/// belongs to the runtime, never to this component.
#[derive(Debug, Clone, PartialEq)]
pub enum AudioStreamFeed {
    /// Nothing feeds the stream yet; it plays silence.
    None,
    /// The local microphone after an Opus encode and decode, for a headphone
    /// test of the voice path (docs/task/voice-chat-system.md, slice 1).
    VoiceLoopback(ComponentRef),
    /// A session peer's voice (`VoiceChat`), by the peer id the
    /// `MultiplayerPeerJoined` event carries.
    VoicePeer(u32),
}

/// A continuous PCM source under an `AudioOutput`, peer of `AudioClip` and
/// `AudioOscillator` (docs/spec/audio-sources.md §5.1). A producer pushes
/// mono PCM at the playback rate through a bounded queue; the audio callback
/// pulls it and plays silence while the queue is empty.
#[derive(Debug, Clone)]
pub struct AudioStreamComponent {
    pub feed: AudioStreamFeed,
    component: Option<ComponentId>,
}

impl Default for AudioStreamComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioStreamComponent {
    pub fn new() -> Self {
        Self {
            feed: AudioStreamFeed::None,
            component: None,
        }
    }

    pub fn voice_loopback(input: ComponentRef) -> Self {
        Self {
            feed: AudioStreamFeed::VoiceLoopback(input),
            component: None,
        }
    }

    pub fn voice(peer_id: u32) -> Self {
        Self {
            feed: AudioStreamFeed::VoicePeer(peer_id),
            component: None,
        }
    }

    pub fn id(&self) -> Option<ComponentId> {
        self.component
    }
}

impl Component for AudioStreamComponent {
    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
    }
    fn name(&self) -> &'static str {
        "audio_stream"
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        // A graph source: the rebuild opens its queue on the audio thread.
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::AudioGraphDirtyImmediate {
                component_id: component,
            },
        );
    }
    fn to_mms_ast(
        &self,
        _: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use crate::engine::ecs::component::ce_helpers::*;
        match &self.feed {
            AudioStreamFeed::None => ce("AudioStream"),
            AudioStreamFeed::VoiceLoopback(input) => {
                let input = match input {
                    ComponentRef::Guid(guid) => s(&format!("@uuid:{guid}")),
                    ComponentRef::Query(query) => s(query),
                };
                ce_call("AudioStream", "voice_loopback", vec![input])
            }
            AudioStreamFeed::VoicePeer(peer_id) => {
                ce_call("AudioStream", "voice", vec![num(*peer_id as f64)])
            }
        }
    }
}
