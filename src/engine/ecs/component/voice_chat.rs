use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use super::{Component, ComponentRef};
use crate::engine::ecs::ComponentId;

/// When the microphone is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceMode {
    /// Always, unless muted.
    Open,
    /// While `set_talking(true)` (a held key or button), plus the release.
    PushToTalk,
    /// While the level is over `threshold` (closing below a lower level),
    /// plus the release.
    VoiceActivation,
}

impl VoiceMode {
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "open" => Ok(Self::Open),
            "push_to_talk" => Ok(Self::PushToTalk),
            "voice_activation" => Ok(Self::VoiceActivation),
            other => Err(format!(
                "unknown voice mode '{other}' (open, push_to_talk or voice_activation)"
            )),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::PushToTalk => "push_to_talk",
            Self::VoiceActivation => "voice_activation",
        }
    }
}

/// Transmit controls shared between the component (main thread) and the
/// voice send worker, which also reports the level and whether it is
/// sending. Plain atomics: the worker reads them once per 20 ms frame.
#[derive(Debug)]
pub struct VoiceGate {
    muted: AtomicBool,
    mode: AtomicU8,
    talking: AtomicBool,
    threshold: AtomicU32,
    release_ms: AtomicU32,
    level: AtomicU32,
    transmitting: AtomicBool,
}

impl VoiceGate {
    pub fn new(mode: VoiceMode) -> Self {
        Self {
            muted: AtomicBool::new(false),
            mode: AtomicU8::new(mode as u8),
            talking: AtomicBool::new(false),
            threshold: AtomicU32::new(DEFAULT_THRESHOLD.to_bits()),
            release_ms: AtomicU32::new(DEFAULT_RELEASE_MS.to_bits()),
            level: AtomicU32::new(0),
            transmitting: AtomicBool::new(false),
        }
    }

    pub fn muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }
    pub fn mode(&self) -> VoiceMode {
        match self.mode.load(Ordering::Relaxed) {
            0 => VoiceMode::Open,
            1 => VoiceMode::PushToTalk,
            _ => VoiceMode::VoiceActivation,
        }
    }
    pub fn talking(&self) -> bool {
        self.talking.load(Ordering::Relaxed)
    }
    pub fn threshold(&self) -> f32 {
        f32::from_bits(self.threshold.load(Ordering::Relaxed))
    }
    pub fn release_ms(&self) -> f32 {
        f32::from_bits(self.release_ms.load(Ordering::Relaxed))
    }
    /// RMS of the latest 20 ms microphone frame.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }
    /// Whether the latest frame was sent.
    pub fn transmitting(&self) -> bool {
        self.transmitting.load(Ordering::Relaxed)
    }

    pub fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }
    pub fn set_mode(&self, mode: VoiceMode) {
        self.mode.store(mode as u8, Ordering::Relaxed);
    }
    pub fn set_talking(&self, talking: bool) {
        self.talking.store(talking, Ordering::Relaxed);
    }
    pub fn set_threshold(&self, threshold: f32) {
        self.threshold.store(threshold.to_bits(), Ordering::Relaxed);
    }
    pub fn set_release_ms(&self, release_ms: f32) {
        self.release_ms.store(release_ms.to_bits(), Ordering::Relaxed);
    }
    pub fn report(&self, level: f32, transmitting: bool) {
        self.level.store(level.to_bits(), Ordering::Relaxed);
        self.transmitting.store(transmitting, Ordering::Relaxed);
    }
}

/// Opening level for voice activation (RMS of a 20 ms frame, full scale 1).
pub const DEFAULT_THRESHOLD: f32 = 0.02;
/// How long sending continues after the voice drops or the key is let go,
/// so word endings aren't clipped.
pub const DEFAULT_RELEASE_MS: f32 = 300.0;
/// UDP ports for voice: the host binds the first, clients the second.
pub const DEFAULT_VOICE_PORTS: (u16, u16) = (7015, 7016);

/// Voice chat over the scene's `MultiplayerSession`: sends `input` (an
/// `AudioInput`) to the session's peers and plays theirs through
/// `AudioStream.voice(peer_id)` sources (docs/task/voice-chat-system.md).
#[derive(Debug, Clone)]
pub struct VoiceChatComponent {
    pub input: Option<ComponentRef>,
    pub enabled: bool,
    pub ports: (u16, u16),
    /// Shared with the send worker; clones share it.
    pub gate: Arc<VoiceGate>,
    component: Option<ComponentId>,
}

impl Default for VoiceChatComponent {
    fn default() -> Self {
        Self {
            input: None,
            enabled: true,
            ports: DEFAULT_VOICE_PORTS,
            gate: Arc::new(VoiceGate::new(VoiceMode::VoiceActivation)),
            component: None,
        }
    }
}

impl VoiceChatComponent {
    pub fn from(input: ComponentRef) -> Self {
        Self {
            input: Some(input),
            ..Self::default()
        }
    }

    pub fn set_threshold(&self, threshold: f32) -> Result<(), String> {
        if !threshold.is_finite() || !(0.0..=1.0).contains(&threshold) {
            return Err("VoiceChat threshold must be between 0 and 1".into());
        }
        self.gate.set_threshold(threshold);
        Ok(())
    }

    pub fn set_release_ms(&self, release_ms: f32) -> Result<(), String> {
        if !release_ms.is_finite() || !(0.0..=5_000.0).contains(&release_ms) {
            return Err("VoiceChat release_ms must be between 0 and 5000".into());
        }
        self.gate.set_release_ms(release_ms);
        Ok(())
    }

    pub fn id(&self) -> Option<ComponentId> {
        self.component
    }
}

impl Component for VoiceChatComponent {
    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
    }
    fn name(&self) -> &'static str {
        "voice_chat"
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
    fn to_mms_ast(
        &self,
        _: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use crate::engine::ecs::component::ce_helpers::*;
        let input = match &self.input {
            Some(ComponentRef::Guid(guid)) => s(&format!("@uuid:{guid}")),
            Some(ComponentRef::Query(query)) => s(query),
            None => s(""),
        };
        let mut out = ce_call("VoiceChat", "from", vec![input]);
        let gate = &self.gate;
        if gate.mode() != VoiceMode::VoiceActivation {
            out = out.with_call("mode", vec![s(gate.mode().name())]);
        }
        if gate.threshold() != DEFAULT_THRESHOLD {
            out = out.with_call("threshold", vec![num(gate.threshold() as f64)]);
        }
        if gate.release_ms() != DEFAULT_RELEASE_MS {
            out = out.with_call("release_ms", vec![num(gate.release_ms() as f64)]);
        }
        if gate.muted() {
            out = out.with_call("muted", vec![b(true)]);
        }
        if self.ports != DEFAULT_VOICE_PORTS {
            out = out.with_call(
                "ports",
                vec![num(self.ports.0 as f64), num(self.ports.1 as f64)],
            );
        }
        if !self.enabled {
            out = out.with_call("enabled", vec![b(false)]);
        }
        out
    }
}
