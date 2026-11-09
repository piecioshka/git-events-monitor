use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Full refname -> sha.
pub type RefMap = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowWidth {
    Narrow,
    #[default]
    Medium,
    Wide,
}

impl WindowWidth {
    /// Logical pixels.
    pub fn pixels(self) -> f64 {
        match self {
            WindowWidth::Narrow => 440.0,
            WindowWidth::Medium => 540.0,
            WindowWidth::Wide => 720.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowHeight {
    Short,
    #[default]
    Medium,
    Tall,
}

impl WindowHeight {
    /// Logical pixels.
    pub fn pixels(self) -> f64 {
        match self {
            WindowHeight::Short => 620.0,
            WindowHeight::Medium => 760.0,
            WindowHeight::Tall => 900.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorTheme {
    CatppuccinMocha,
    Darcula,
    Dracula,
    Ember,
    Forest,
    #[default]
    Graphite,
    GruvboxDark,
    Midnight,
    MonokaiPro,
    MonokaiProOctagon,
    MonokaiProRistretto,
    MonokaiProSpectrum,
    MonokaiProMachine,
    MonokaiProLight,
    MonokaiProLightSun,
    MonokaiClassic,
    Nord,
    OneDark,
    Plum,
    SolarizedDark,
    TokyoNight,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NotificationSound {
    Basso,
    Blow,
    Bottle,
    Frog,
    Funk,
    #[default]
    Glass,
    Hero,
    Morse,
    Ping,
    Pop,
    Purr,
    Sosumi,
    Submarine,
    Tink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub workspaces: Vec<String>,
    /// Full paths of repositories that are never checked or listed.
    pub ignored_repos: Vec<String>,
    pub interval_minutes: u32,
    pub background_enabled: bool,
    pub notifications_enabled: bool,
    pub tray_visible: bool,
    pub launch_at_login: bool,
    pub window_width: WindowWidth,
    pub window_height: WindowHeight,
    pub color_theme: ColorTheme,
    pub sounds_enabled: bool,
    pub notification_sound: NotificationSound,
    /// Percent of the sound's full volume, 0-100.
    pub sound_volume: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            workspaces: Vec::new(),
            ignored_repos: Vec::new(),
            interval_minutes: 5,
            background_enabled: true,
            notifications_enabled: true,
            tray_visible: true,
            launch_at_login: true,
            window_width: WindowWidth::default(),
            window_height: WindowHeight::default(),
            color_theme: ColorTheme::default(),
            sounds_enabled: true,
            notification_sound: NotificationSound::default(),
            sound_volume: 100,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EventKind {
    NewCommits,
    ForcePush,
    NewBranch,
    DeletedBranch,
    NewTag,
    DeletedTag,
    MovedTag,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoEvent {
    pub kind: EventKind,
    /// Short name, e.g. "origin/main" or "v1.2".
    pub ref_name: String,
    pub count: Option<u32>,
    /// Unix seconds.
    pub at: i64,
    /// Commit the ref moved to; only needed to build `url`.
    #[serde(skip)]
    pub sha: Option<String>,
    /// Commit the ref moved from; only needed to build `url`.
    #[serde(skip)]
    pub base_sha: Option<String>,
    /// Page of this event; only on GitHub, and not for deleted refs.
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccessErrorKind {
    Vpn,
    SshKey,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessError {
    pub kind: AccessErrorKind,
    pub message: String,
    /// Host of the remote that failed (SSH host or alias, or the URL host).
    #[serde(default)]
    pub host: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitInfo {
    /// Short sha.
    pub sha: String,
    pub branch: String,
    pub author: String,
    pub subject: String,
    pub timestamp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalHead {
    pub branch: Option<String>,
    pub detached: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoStatus {
    pub path: String,
    pub name: String,
    pub workspace: String,
    pub relative_path: String,
    pub remote_url: Option<String>,
    pub has_remote: bool,
    pub latest_remote: Option<CommitInfo>,
    pub local_head: Option<LocalHead>,
    /// Untracked files that are not ignored.
    pub untracked_files: u32,
    /// Commits on local branches missing from every remote-tracking branch.
    pub unpushed_commits: u32,
    pub last_fetch_at: Option<i64>,
    pub error: Option<AccessError>,
    /// Newest first, max 50.
    pub events: Vec<RepoEvent>,
    /// Known only for GitHub; false when unknown.
    pub is_private: bool,
    /// Web page of the repository, known only for GitHub.
    pub web_url: Option<String>,
    /// The key ssh offers first for this remote; `None` when it does not use SSH.
    pub ssh_key: Option<String>,
}

/// What the Settings view shows about the running build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub commit: String,
    pub commit_timestamp: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub repos: Vec<RepoStatus>,
    pub last_check_at: Option<i64>,
    pub checking: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedRepo {
    pub refs: RefMap,
    pub events: Vec<RepoEvent>,
    pub last_fetch_at: Option<i64>,
    pub is_private: Option<bool>,
    pub visibility_checked_at: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedState {
    pub repos: BTreeMap<String, PersistedRepo>,
    pub last_check_at: Option<i64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn access_error_serializes_host() {
        let e = AccessError {
            kind: AccessErrorKind::Vpn,
            message: "m".into(),
            host: Some("git.example.com".into()),
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["host"], "git.example.com");
        assert_eq!(v["kind"], "vpn");
    }

    #[test]
    fn settings_saved_before_window_width_use_the_default() {
        let s: Settings = serde_json::from_str(r#"{"intervalMinutes": 7}"#).unwrap();
        assert_eq!(s.interval_minutes, 7);
        assert_eq!(s.window_width, WindowWidth::Medium);
    }

    #[test]
    fn window_heights_grow() {
        assert!(WindowHeight::Short.pixels() < WindowHeight::Medium.pixels());
        assert!(WindowHeight::Medium.pixels() < WindowHeight::Tall.pixels());
    }

    #[test]
    fn window_widths_grow() {
        assert!(WindowWidth::Narrow.pixels() < WindowWidth::Medium.pixels());
        assert!(WindowWidth::Medium.pixels() < WindowWidth::Wide.pixels());
    }

    #[test]
    fn settings_default_matches_spec() {
        let s = Settings::default();
        assert_eq!(s.interval_minutes, 5);
        assert!(s.background_enabled);
        assert!(s.notifications_enabled);
        assert!(s.tray_visible);
        assert!(s.launch_at_login);
        assert!(s.workspaces.is_empty());
        assert_eq!(
            serde_json::to_value(Settings::default()).unwrap()["intervalMinutes"],
            5
        );
    }
}
