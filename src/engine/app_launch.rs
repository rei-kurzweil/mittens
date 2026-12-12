//! Scene launch requests from MMS to an application that owns scene switching.
//!
//! The Android launcher calls `App.launch(path)`; the host takes the request at
//! a frame boundary and replaces the running scene. Hosts that never call
//! [`set_enabled`] (the desktop runtime) report the API as unavailable instead
//! of accepting requests nothing will act on.
use std::{
    path::{Component, Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchRequest {
    /// Load this MMS file, relative to the host's project root or absolute.
    Scene(String),
    /// Return to the host's launcher scene.
    Home,
}

struct State {
    enabled: bool,
    pending: Option<LaunchRequest>,
    last_error: String,
    pins_file: Option<PathBuf>,
    settings_file: Option<PathBuf>,
}

static STATE: Mutex<State> = Mutex::new(State {
    enabled: false,
    pending: None,
    last_error: String::new(),
    pins_file: None,
    settings_file: None,
});

/// Serializes tests that use the process-wide request slot.
#[cfg(test)]
pub(crate) static TEST_LOCK: Mutex<()> = Mutex::new(());

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Called by a host that will act on requests.
pub fn set_enabled(enabled: bool) {
    state().enabled = enabled;
}

/// Records a request; a later request in the same frame replaces it.
pub fn request(request: LaunchRequest) -> Result<(), String> {
    let mut state = state();
    if !state.enabled {
        return Err("this host does not support scene launching".into());
    }
    if let LaunchRequest::Scene(path) = &request {
        if !path.ends_with(".mms") {
            return Err(format!("'{path}' is not an MMS file"));
        }
    }
    state.pending = Some(request);
    Ok(())
}

pub fn take() -> Option<LaunchRequest> {
    state().pending.take()
}

/// Why the previous scene was left, for the launcher to display. Empty when
/// the last scene exited normally.
pub fn set_last_error(message: impl Into<String>) {
    state().last_error = message.into();
}

pub fn last_error() -> String {
    state().last_error.clone()
}

#[derive(serde::Deserialize, serde::Serialize)]
struct LauncherPin {
    path: String,
    name: String,
    x: f32,
    y: f32,
    strength: f32,
    /// A removed starter pin. Older files contain only visible pins.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    hidden: bool,
}

const MAX_PINS_BYTES: u64 = 32_768;

pub fn set_pins_file(path: PathBuf) {
    state().pins_file = Some(path);
}

#[cfg(test)]
pub(crate) fn clear_pins_file() {
    state().pins_file = None;
}

fn validated_pins(source: &str) -> Result<Vec<LauncherPin>, String> {
    if source.len() as u64 > MAX_PINS_BYTES {
        return Err("launcher pin file exceeds its size limit".into());
    }
    let pins: Vec<LauncherPin> = serde_json::from_str(source).map_err(|e| e.to_string())?;
    if pins.len() > 48
        || pins.iter().filter(|pin| !pin.hidden).count() > 24
        || pins.iter().any(|p| {
            p.path.len() > 512
                || p.name.len() > 255
                || !p.path.ends_with(".mms")
                || !Path::new(&p.path)
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
                || !(-2.0..=2.0).contains(&p.x)
                || !(-2.0..=2.0).contains(&p.y)
                || !(0.0..=1000.0).contains(&p.strength)
        })
    {
        return Err("invalid launcher pin record".into());
    }
    Ok(pins)
}

pub fn pins_json() -> String {
    let path = state().pins_file.clone();
    path.filter(|path| std::fs::metadata(path).is_ok_and(|m| m.len() <= MAX_PINS_BYTES))
        .and_then(|path| std::fs::read_to_string(path).ok())
        .filter(|source| validated_pins(source).is_ok())
        .unwrap_or_else(|| "[]".into())
}

pub fn save_pins_json(source: &str) -> Result<(), String> {
    let pins = validated_pins(source)?;
    let state = state();
    let Some(path) = &state.pins_file else {
        return Ok(());
    };
    let data = serde_json::to_vec(&pins).map_err(|e| e.to_string())?;
    write_config(path, &data)
}

#[derive(serde::Deserialize, serde::Serialize)]
struct LauncherSettings {
    theme: String,
}

pub fn set_settings_file(path: PathBuf) {
    state().settings_file = Some(path);
}

#[cfg(test)]
pub(crate) fn clear_settings_file() {
    state().settings_file = None;
}

pub fn launcher_theme() -> String {
    state()
        .settings_file
        .clone()
        .filter(|path| std::fs::metadata(path).is_ok_and(|metadata| metadata.len() <= 4096))
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|data| serde_json::from_slice::<LauncherSettings>(&data).ok())
        .map_or_else(|| "light".to_owned(), |settings| settings.theme)
}

pub fn save_launcher_theme(theme: &str) -> Result<(), String> {
    if theme.is_empty()
        || theme.len() > 32
        || !theme
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err("invalid launcher theme ID".into());
    }
    let state = state();
    let Some(path) = &state.settings_file else {
        return Ok(());
    };
    let settings = LauncherSettings {
        theme: theme.to_owned(),
    };
    let data = serde_json::to_vec(&settings).map_err(|error| error.to_string())?;
    write_config(path, &data)
}

fn write_config(path: &Path, data: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("missing launcher config directory")?;
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, data).map_err(|e| e.to_string())?;
    std::fs::rename(temporary, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_require_an_enabled_host_and_mms_paths() {
        let _lock = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        set_enabled(false);
        assert!(request(LaunchRequest::Home).is_err());
        set_enabled(true);
        assert!(request(LaunchRequest::Scene("examples/readme.md".into())).is_err());
        request(LaunchRequest::Scene("examples/a.mms".into())).unwrap();
        request(LaunchRequest::Scene("examples/b.mms".into())).unwrap();
        assert_eq!(take(), Some(LaunchRequest::Scene("examples/b.mms".into())));
        assert_eq!(take(), None);
        set_last_error("scene failed");
        assert_eq!(last_error(), "scene failed");
        set_last_error("");
        set_enabled(false);
    }
}
