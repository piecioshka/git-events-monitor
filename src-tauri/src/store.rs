use crate::model::{PersistedState, Settings};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashSet;
use std::io;
use std::path::Path;

const SETTINGS_FILE: &str = "settings.json";
const STATE_FILE: &str = "state.json";

impl Settings {
    /// Clamps the interval to 1..=120 minutes and removes duplicate paths.
    pub fn sanitized(mut self) -> Self {
        self.interval_minutes = self.interval_minutes.clamp(1, 120);
        let mut seen = HashSet::new();
        self.workspaces.retain(|w| seen.insert(w.clone()));
        seen.clear();
        self.ignored_repos.retain(|r| seen.insert(r.clone()));
        self
    }
}

fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Atomic write: temp file in the same directory, then rename.
fn save<T: Serialize>(dir: &Path, file: &str, value: &T) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let json = serde_json::to_string_pretty(value).map_err(io::Error::other)?;
    let tmp = dir.join(format!("{file}.tmp"));
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, dir.join(file))
}

/// False on first run (no settings saved yet).
pub fn has_settings(dir: &Path) -> bool {
    dir.join(SETTINGS_FILE).exists()
}

pub fn load_settings(dir: &Path) -> Settings {
    load::<Settings>(&dir.join(SETTINGS_FILE)).sanitized()
}

pub fn save_settings(dir: &Path, settings: &Settings) -> io::Result<()> {
    keep_unreadable_copy(dir);
    save(dir, SETTINGS_FILE, settings)
}

/// An existing settings file that fails to parse is about to be overwritten:
/// keep a copy as `settings.json.bak` first.
fn keep_unreadable_copy(dir: &Path) {
    let path = dir.join(SETTINGS_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        if path.exists() {
            let _ = std::fs::copy(&path, dir.join(format!("{SETTINGS_FILE}.bak")));
        }
        return;
    };
    if serde_json::from_str::<Settings>(&text).is_err() {
        let _ = std::fs::write(dir.join(format!("{SETTINGS_FILE}.bak")), text);
    }
}

pub fn load_state(dir: &Path) -> PersistedState {
    load(&dir.join(STATE_FILE))
}

pub fn save_state(dir: &Path, state: &PersistedState) -> io::Result<()> {
    save(dir, STATE_FILE, state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn corrupt_settings_fall_back_to_default() {
        let dir = TempDir::new().unwrap();
        assert_eq!(load_settings(dir.path()), Settings::default());
        std::fs::write(dir.path().join("settings.json"), "{ not json").unwrap();
        assert_eq!(load_settings(dir.path()), Settings::default());
        std::fs::write(dir.path().join("state.json"), "garbage").unwrap();
        assert_eq!(load_state(dir.path()), PersistedState::default());
    }

    #[test]
    fn unreadable_settings_are_backed_up_before_overwrite() {
        let dir = TempDir::new().unwrap();
        let bak = dir.path().join("settings.json.bak");
        save_settings(dir.path(), &Settings::default()).unwrap();
        assert!(!bak.exists());
        std::fs::write(dir.path().join("settings.json"), "{ not json").unwrap();
        save_settings(dir.path(), &Settings::default()).unwrap();
        assert_eq!(std::fs::read_to_string(&bak).unwrap(), "{ not json");
        assert_eq!(load_settings(dir.path()), Settings::default());
    }

    #[test]
    fn interval_is_clamped() {
        let low = Settings {
            interval_minutes: 0,
            ..Settings::default()
        };
        assert_eq!(low.sanitized().interval_minutes, 1);
        let high = Settings {
            interval_minutes: 500,
            workspaces: vec!["/a".into(), "/a".into(), "/b".into()],
            ..Settings::default()
        };
        let s = high.sanitized();
        assert_eq!(s.interval_minutes, 120);
        assert_eq!(s.workspaces, vec!["/a".to_string(), "/b".to_string()]);
    }

    #[test]
    fn settings_round_trip() {
        let dir = TempDir::new().unwrap();
        let s = Settings {
            interval_minutes: 7,
            workspaces: vec!["/x".into()],
            ..Settings::default()
        };
        assert!(!has_settings(dir.path()));
        save_settings(dir.path(), &s).unwrap();
        assert!(has_settings(dir.path()));
        assert_eq!(load_settings(dir.path()), s);
        assert!(!dir.path().join("settings.json.tmp").exists());
    }
}
