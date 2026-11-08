use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Full refname -> sha.
pub type RefMap = BTreeMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    En,
    Pl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub workspaces: Vec<String>,
    pub interval_minutes: u32,
    pub background_enabled: bool,
    pub notifications_enabled: bool,
    pub tray_visible: bool,
    pub launch_at_login: bool,
    pub language: Language,
    pub theme: Option<Theme>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            workspaces: Vec::new(),
            interval_minutes: 5,
            background_enabled: true,
            notifications_enabled: true,
            tray_visible: true,
            launch_at_login: true,
            language: Language::En,
            theme: None,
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
    // From the GitHub Events API, shown only in the Events view.
    PullRequest,
    PullRequestReview,
    PullRequestReviewComment,
    Issue,
    IssueComment,
    CommitComment,
    Release,
    Discussion,
    DiscussionComment,
    Fork,
    Star,
    Member,
    Public,
    Wiki,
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
    /// GitHub login; only events from the GitHub API have one.
    #[serde(default)]
    pub actor: Option<String>,
    /// GitHub action, e.g. "opened", "merged" or "approved".
    #[serde(default)]
    pub action: Option<String>,
}

/// A GitHub API problem that affects every repository, not just one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GithubIssue {
    InvalidToken,
    RateLimited,
    Unreachable,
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
    /// Newest first, max 100.
    pub events: Vec<RepoEvent>,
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
    #[serde(default)]
    pub github_issue: Option<GithubIssue>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedRepo {
    pub refs: RefMap,
    pub events: Vec<RepoEvent>,
    pub last_fetch_at: Option<i64>,
    /// Newest GitHub event already seen; `None` until the first answer.
    pub github_last_event_id: Option<u64>,
    /// Lets an unchanged repo answer 304, which does not use up the rate limit.
    pub github_etag: Option<String>,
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
    fn settings_default_matches_spec() {
        let s = Settings::default();
        assert_eq!(s.interval_minutes, 5);
        assert!(s.background_enabled);
        assert!(s.notifications_enabled);
        assert!(s.tray_visible);
        assert!(s.launch_at_login);
        assert_eq!(s.language, Language::En);
        assert_eq!(s.theme, None);
        assert!(s.workspaces.is_empty());
        assert_eq!(
            serde_json::to_value(Settings::default()).unwrap()["intervalMinutes"],
            5
        );
    }
}
