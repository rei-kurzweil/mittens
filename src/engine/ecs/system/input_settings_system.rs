use crate::engine::ecs::component::XrStickMode;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter};
use crate::engine::user_input::HandModifier;
use crate::utils::user_config;
use std::{fs, io::ErrorKind, path::Path, path::PathBuf};

const FILENAME: &str = "input-settings.json";

/// Whether a grab lasts while the grip is held, or a press grabs and the
/// next press lets go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GrabMode {
    #[default]
    Hold,
    Toggle,
}

impl GrabMode {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "hold" => Some(Self::Hold),
            "toggle" => Some(Self::Toggle),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Toggle => "toggle",
        }
    }
}

/// When the right stick opens the expression wheel on an avatar that has
/// expressions (XrEmoteSystem). Otherwise the stick does its `XrStickMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExpressionStick {
    /// The stick always opens the wheel.
    #[default]
    Stick,
    /// Only while the right grip is held.
    Grip,
    /// Never.
    Off,
}

impl ExpressionStick {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "stick" => Some(Self::Stick),
            "grip" => Some(Self::Grip),
            "off" => Some(Self::Off),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stick => "stick",
            Self::Grip => "grip",
            Self::Off => "off",
        }
    }
}

/// What the voice chat button (left X in XR) does. Scenes read it and drive
/// their `VoiceChat`; the engine doesn't bind the button itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceButton {
    /// Voice activation; a press mutes or unmutes.
    #[default]
    Mute,
    /// Sends only while held.
    PushToTalk,
}

impl VoiceButton {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "mute" => Some(Self::Mute),
            "push_to_talk" => Some(Self::PushToTalk),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mute => "mute",
            Self::PushToTalk => "push_to_talk",
        }
    }
}

/// The right-hand XR button that gets in and out of seats (seat_button.rs).
/// It does its other jobs (B jumps) where there's no seat to take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SeatButton {
    A,
    #[default]
    B,
}

impl SeatButton {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "a" => Some(Self::A),
            "b" => Some(Self::B),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
        }
    }
}

/// Local input preferences for the current scene session. Components can
/// inherit these preferences. Changes notify scripts and settings panels.
/// From [`Self::from_user_config`] they are the user's, shared by every
/// scene on this machine, and changes are saved; the default is in memory.
#[derive(Debug, Clone, Default)]
pub struct InputSettingsSystem {
    xr_stick_mode: XrStickMode,
    hand_modifier: HandModifier,
    /// [other objects, tools]: how picking things up holds.
    grab_modes: [GrabMode; 2],
    expression_stick: ExpressionStick,
    voice_button: VoiceButton,
    seat_button: SeatButton,
    save_to: Option<PathBuf>,
}

#[derive(serde::Deserialize, serde::Serialize, Default)]
#[serde(default)]
struct SavedInputSettings {
    xr_stick_mode: Option<String>,
    hand_modifier: Option<String>,
    object_grab_mode: Option<String>,
    tool_grab_mode: Option<String>,
    expression_stick: Option<String>,
    voice_button: Option<String>,
    seat_button: Option<String>,
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

impl SavedInputSettings {
    fn load(path: &Path) -> Result<Self, String> {
        match fs::read(path) {
            Ok(data) => serde_json::from_slice(&data)
                .map_err(|error| format!("invalid input settings {}: {error}", path.display())),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(format!("cannot read {}: {error}", path.display())),
        }
    }
}

impl InputSettingsSystem {
    /// The user's saved preferences (the user config directory's
    /// input-settings.json; defaults when it's missing), saved again on change.
    pub fn from_user_config() -> Self {
        match user_config::directory() {
            Ok(directory) => Self::from_file(directory.join(FILENAME)),
            Err(error) => {
                eprintln!("[InputSettings] {error}");
                Self::default()
            }
        }
    }

    fn from_file(path: PathBuf) -> Self {
        let mut settings = Self::default();
        match SavedInputSettings::load(&path) {
            Ok(saved) => {
                if let Some(mode) = saved.xr_stick_mode.as_deref().and_then(XrStickMode::parse)
                    && mode != XrStickMode::Inherit
                {
                    settings.xr_stick_mode = mode;
                }
                if let Some(modifier) = saved.hand_modifier.as_deref().and_then(HandModifier::parse) {
                    settings.hand_modifier = modifier;
                }
                for (index, mode) in [&saved.object_grab_mode, &saved.tool_grab_mode].into_iter().enumerate() {
                    if let Some(mode) = mode.as_deref().and_then(GrabMode::parse) {
                        settings.grab_modes[index] = mode;
                    }
                }
                if let Some(stick) = saved.expression_stick.as_deref().and_then(ExpressionStick::parse) {
                    settings.expression_stick = stick;
                }
                if let Some(button) = saved.voice_button.as_deref().and_then(VoiceButton::parse) {
                    settings.voice_button = button;
                }
                if let Some(button) = saved.seat_button.as_deref().and_then(SeatButton::parse) {
                    settings.seat_button = button;
                }
            }
            Err(error) => eprintln!("[InputSettings] {error}"),
        }
        settings.save_to = Some(path);
        settings
    }

    fn save(&self) {
        let Some(path) = &self.save_to else {
            return;
        };
        // Keep fields this build doesn't know about.
        let mut saved = SavedInputSettings::load(path).unwrap_or_default();
        saved.xr_stick_mode = Some(self.xr_stick_mode.as_str().to_string());
        saved.hand_modifier = Some(self.hand_modifier.as_str().to_string());
        saved.object_grab_mode = Some(self.grab_modes[0].as_str().to_string());
        saved.tool_grab_mode = Some(self.grab_modes[1].as_str().to_string());
        saved.expression_stick = Some(self.expression_stick.as_str().to_string());
        saved.voice_button = Some(self.voice_button.as_str().to_string());
        saved.seat_button = Some(self.seat_button.as_str().to_string());
        let result = serde_json::to_vec_pretty(&saved)
            .map_err(|error| error.to_string())
            .and_then(|mut data| {
                data.push(b'\n');
                user_config::write_atomic(path, &data)
            });
        if let Err(error) = result {
            eprintln!("[InputSettings] {error}");
        }
    }

    pub fn xr_stick_mode(&self) -> XrStickMode {
        self.xr_stick_mode
    }

    pub fn set_xr_stick_mode(&mut self, mode: XrStickMode, emit: &mut dyn SignalEmitter) {
        let mode = if mode == XrStickMode::Inherit {
            XrStickMode::default()
        } else {
            mode
        };
        if self.xr_stick_mode != mode {
            self.xr_stick_mode = mode;
            self.changed(emit);
        }
    }

    /// The modifier that gives mouse look to a hand (desktop keyboard and mouse).
    pub fn hand_modifier(&self) -> HandModifier {
        self.hand_modifier
    }

    pub fn set_hand_modifier(&mut self, modifier: HandModifier, emit: &mut dyn SignalEmitter) {
        if self.hand_modifier != modifier {
            self.hand_modifier = modifier;
            self.changed(emit);
        }
    }

    /// Hold or toggle picking up: tools (`Grabbable.tool`: guns, the gohei)
    /// or other objects. XR and mouse alike.
    pub fn grab_mode(&self, tool: bool) -> GrabMode {
        self.grab_modes[usize::from(tool)]
    }

    pub fn set_grab_mode(&mut self, tool: bool, mode: GrabMode, emit: &mut dyn SignalEmitter) {
        let slot = &mut self.grab_modes[usize::from(tool)];
        if *slot != mode {
            *slot = mode;
            self.changed(emit);
        }
    }

    /// When the right stick opens the expression wheel (XR).
    pub fn expression_stick(&self) -> ExpressionStick {
        self.expression_stick
    }

    pub fn set_expression_stick(&mut self, stick: ExpressionStick, emit: &mut dyn SignalEmitter) {
        if self.expression_stick != stick {
            self.expression_stick = stick;
            self.changed(emit);
        }
    }

    /// What the voice chat button does.
    pub fn voice_button(&self) -> VoiceButton {
        self.voice_button
    }

    pub fn set_voice_button(&mut self, button: VoiceButton, emit: &mut dyn SignalEmitter) {
        if self.voice_button != button {
            self.voice_button = button;
            self.changed(emit);
        }
    }

    /// What gets in and out of seats (XR).
    pub fn seat_button(&self) -> SeatButton {
        self.seat_button
    }

    pub fn set_seat_button(&mut self, button: SeatButton, emit: &mut dyn SignalEmitter) {
        if self.seat_button != button {
            self.seat_button = button;
            self.changed(emit);
        }
    }

    fn changed(&self, emit: &mut dyn SignalEmitter) {
        self.save();
        emit.push_event(
            ComponentId::default(),
            EventSignal::DataEvent {
                name: "InputSettingsChanged".into(),
                payload: None,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::CommandQueue;

    #[test]
    fn a_saved_stick_mode_comes_back_and_unknown_fields_survive() {
        let directory = std::env::temp_dir().join(format!("mittens-input-{}", uuid::Uuid::new_v4()));
        let path = directory.join(FILENAME);
        fs::create_dir_all(&directory).unwrap();
        fs::write(&path, br#"{ "future_setting": 3 }"#).unwrap();

        let mut settings = InputSettingsSystem::from_file(path.clone());
        assert_eq!(settings.xr_stick_mode(), XrStickMode::default());
        settings.set_xr_stick_mode(XrStickMode::Turn, &mut CommandQueue::new());
        settings.set_hand_modifier(HandModifier::Alt, &mut CommandQueue::new());
        settings.set_grab_mode(true, GrabMode::Toggle, &mut CommandQueue::new());
        settings.set_expression_stick(ExpressionStick::Grip, &mut CommandQueue::new());
        settings.set_voice_button(VoiceButton::PushToTalk, &mut CommandQueue::new());
        assert_eq!(settings.seat_button(), SeatButton::B);
        settings.set_seat_button(SeatButton::A, &mut CommandQueue::new());

        let again = InputSettingsSystem::from_file(path.clone());
        assert_eq!(again.xr_stick_mode(), XrStickMode::Turn);
        assert_eq!(again.hand_modifier(), HandModifier::Alt);
        assert_eq!(again.grab_mode(true), GrabMode::Toggle);
        assert_eq!(again.grab_mode(false), GrabMode::Hold);
        assert_eq!(again.expression_stick(), ExpressionStick::Grip);
        assert_eq!(again.voice_button(), VoiceButton::PushToTalk);
        assert_eq!(again.seat_button(), SeatButton::A);
        let saved: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["future_setting"], 3);
        fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn in_memory_settings_never_touch_the_disk() {
        let mut settings = InputSettingsSystem::default();
        settings.set_xr_stick_mode(XrStickMode::Strafe, &mut CommandQueue::new());
        assert!(settings.save_to.is_none());
    }
}
