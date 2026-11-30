//! Remembered actor avatars (`Actor.remember(key)`), shared by graphical and
//! headless sessions. One JSON object of key → avatar id in the user config
//! directory.
use crate::utils::user_config;
use std::{collections::BTreeMap, fs, io::ErrorKind, path::Path};

const FILENAME: &str = "actor-avatars.json";

fn load(path: &Path) -> Result<BTreeMap<String, String>, String> {
    match fs::read(path) {
        Ok(data) => serde_json::from_slice(&data)
            .map_err(|error| format!("invalid actor avatars {}: {error}", path.display())),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn store(path: &Path, key: &str, avatar: &str) -> Result<(), String> {
    let mut avatars = load(path)?;
    if avatars.get(key).map(String::as_str) == Some(avatar) {
        return Ok(());
    }
    avatars.insert(key.to_string(), avatar.to_string());
    let mut data = serde_json::to_vec_pretty(&avatars).map_err(|error| error.to_string())?;
    data.push(b'\n');
    user_config::write_atomic(path, &data)
}

/// The avatar last chosen for `key`, if any. Tests never read or write the
/// user's file.
pub(crate) fn remembered(key: &str) -> Option<String> {
    if cfg!(test) {
        return None;
    }
    match user_config::directory().and_then(|dir| load(&dir.join(FILENAME))) {
        Ok(mut avatars) => avatars.remove(key),
        Err(error) => {
            eprintln!("[ActorAvatars] {error}");
            None
        }
    }
}

pub(crate) fn remember(key: &str, avatar: &str) {
    if cfg!(test) {
        return;
    }
    if let Err(error) = user_config::directory().and_then(|dir| store(&dir.join(FILENAME), key, avatar)) {
        eprintln!("[ActorAvatars] {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatars_are_stored_per_key_and_missing_files_read_empty() {
        let directory = std::env::temp_dir().join(format!("mittens-actors-{}", uuid::Uuid::new_v4()));
        let path = directory.join(FILENAME);
        assert!(load(&path).unwrap().is_empty());
        store(&path, "interceptor.cpu1", "miku").unwrap();
        store(&path, "interceptor.player", "lumae").unwrap();
        store(&path, "interceptor.cpu1", "mitten").unwrap();
        let saved = load(&path).unwrap();
        assert_eq!(saved["interceptor.cpu1"], "mitten");
        assert_eq!(saved["interceptor.player"], "lumae");
        fs::remove_dir_all(directory).unwrap();
    }
}
