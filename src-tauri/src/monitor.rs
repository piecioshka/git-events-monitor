use crate::diff::{diff_refs, summarize, to_events};
use crate::discovery::{discover, FoundRepo};
use crate::git;
use crate::model::{
    AccessError, AccessErrorKind, PersistedRepo, PersistedState, RefMap, RepoEvent, RepoStatus,
    Settings, Snapshot,
};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;
use tokio::task::JoinError;

const MAX_CONCURRENT: usize = 4;
const MAX_EVENTS: usize = 50;

pub trait Notifier: Send + Sync {
    fn notify(&self, title: &str, body: &str);
}

#[derive(Debug, Default, Clone)]
pub struct Monitor;

/// Result of checking one repo.
struct RepoOutcome {
    found: FoundRepo,
    remote_url: Option<String>,
    has_remote: bool,
    /// `Ok(None)` when there is no remote (nothing fetched).
    refs: Result<Option<RefMap>, AccessError>,
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

async fn check_repo(found: FoundRepo, timeout: Duration) -> RepoOutcome {
    let remote_url = git::remote_url(&found.path).await;
    let has_remote = remote_url.is_some();
    let refs = if has_remote {
        match git::fetch(&found.path, timeout).await {
            Ok(()) => git::current_refs(&found.path, timeout).await.map(Some),
            Err(e) => Err(e),
        }
    } else {
        Ok(None)
    };
    RepoOutcome {
        found,
        remote_url,
        has_remote,
        refs,
    }
}

/// A repo task that panicked or was cancelled is reported as an internal error,
/// so it does not look like a repo without a remote.
fn outcome_from_join(joined: Result<RepoOutcome, JoinError>, found: &FoundRepo) -> RepoOutcome {
    joined.unwrap_or_else(|_| RepoOutcome {
        found: found.clone(),
        remote_url: None,
        has_remote: false,
        refs: Err(AccessError {
            kind: AccessErrorKind::Other,
            message: "internal error".into(),
        }),
    })
}

impl Monitor {
    pub fn new() -> Self {
        Monitor
    }

    pub async fn run_cycle(
        &self,
        settings: &Settings,
        state: &mut PersistedState,
        notifier: &dyn Notifier,
        fetch_timeout: Duration,
    ) -> Snapshot {
        let now = now_secs();
        let found = discover(&settings.workspaces);
        let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT));
        let mut handles = Vec::new();
        for repo in found.iter().cloned() {
            let sem = semaphore.clone();
            handles.push(tokio::spawn(async move {
                let _permit = sem.acquire_owned().await.ok();
                check_repo(repo, fetch_timeout).await
            }));
        }
        let mut outcomes = Vec::new();
        for (handle, repo) in handles.into_iter().zip(found.iter()) {
            outcomes.push(outcome_from_join(handle.await, repo));
        }

        // Drop state for repos that are no longer discovered.
        let keys: Vec<String> = found.iter().map(path_key).collect();
        state.repos.retain(|k, _| keys.contains(k));

        let mut repos = Vec::new();
        for outcome in outcomes {
            repos.push(self.apply(outcome, settings, state, notifier, now).await);
        }
        state.last_check_at = Some(now);
        Snapshot {
            repos,
            last_check_at: Some(now),
            checking: false,
        }
    }

    async fn apply(
        &self,
        outcome: RepoOutcome,
        settings: &Settings,
        state: &mut PersistedState,
        notifier: &dyn Notifier,
        now: i64,
    ) -> RepoStatus {
        let RepoOutcome {
            found,
            remote_url,
            has_remote,
            refs,
        } = outcome;
        let key = path_key(&found);
        let mut error = None;
        match refs {
            Ok(Some(current)) => {
                let existing = state.repos.get(&key).cloned();
                let mut entry = existing.clone().unwrap_or_default();
                if let Some(prev) = &existing {
                    let changes = diff_refs(&prev.refs, &current);
                    let new_events = to_events(&found.path, &changes, now).await;
                    if !new_events.is_empty() {
                        if settings.notifications_enabled {
                            let (title, body) =
                                summarize(&found.name, &new_events, settings.language);
                            notifier.notify(&title, &body);
                        }
                        let mut merged: Vec<RepoEvent> = new_events;
                        merged.extend(entry.events.iter().cloned());
                        merged.truncate(MAX_EVENTS);
                        entry.events = merged;
                    }
                }
                entry.refs = current;
                entry.last_fetch_at = Some(now);
                state.repos.insert(key.clone(), entry);
            }
            Ok(None) => {}
            Err(e) => error = Some(e),
        }

        let persisted: PersistedRepo = state.repos.get(&key).cloned().unwrap_or_default();
        let latest_remote = if has_remote {
            git::latest_remote_commit(&found.path).await
        } else {
            None
        };
        let local_head = git::local_head(&found.path).await;
        RepoStatus {
            path: key,
            name: found.name.clone(),
            workspace: found.workspace.to_string_lossy().into_owned(),
            relative_path: found.relative_path.clone(),
            remote_url,
            has_remote,
            latest_remote,
            local_head,
            last_fetch_at: persisted.last_fetch_at,
            error,
            events: persisted.events,
        }
    }
}

fn path_key(found: &FoundRepo) -> String {
    found.path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_support::*;
    use crate::model::Language;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<(String, String)>>);

    impl Notifier for Recorder {
        fn notify(&self, title: &str, body: &str) {
            self.0.lock().unwrap().push((title.into(), body.into()));
        }
    }

    const T: Duration = Duration::from_secs(20);

    fn settings_for(ws: &std::path::Path) -> Settings {
        Settings {
            workspaces: vec![ws.to_string_lossy().into_owned()],
            language: Language::En,
            ..Settings::default()
        }
    }

    /// Workspace dir containing a clone of the fixture remote.
    fn workspace_with(f: &Fixture) -> tempfile::TempDir {
        let ws = tempfile::TempDir::new().unwrap();
        git(
            ws.path(),
            &["clone", "-q", f.bare.to_str().unwrap(), "repo"],
        );
        ws
    }

    fn push_changes(f: &Fixture) {
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "2", "second");
        commit_file(&other, "c.txt", "3", "third");
        git(&other, &["tag", "v1"]);
        git(&other, &["push", "-q", "origin", "main", "v1"]);
    }

    #[tokio::test]
    async fn first_cycle_is_baseline_without_notifications() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let snap = Monitor::new()
            .run_cycle(&settings_for(ws.path()), &mut state, &rec, T)
            .await;
        assert_eq!(snap.repos.len(), 1);
        assert!(snap.repos[0].events.is_empty());
        assert!(snap.repos[0].error.is_none());
        assert!(snap.repos[0].has_remote);
        assert!(snap.last_check_at.is_some());
        assert!(rec.0.lock().unwrap().is_empty());
        assert_eq!(state.repos.len(), 1);
    }

    #[tokio::test]
    async fn second_cycle_notifies_once_per_repo_with_summary() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let s = settings_for(ws.path());
        let m = Monitor::new();
        m.run_cycle(&s, &mut state, &rec, T).await;
        push_changes(&f);
        let snap = m.run_cycle(&s, &mut state, &rec, T).await;
        let calls = rec.0.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "repo");
        assert!(calls[0].1.contains("2 new commits"), "{}", calls[0].1);
        assert!(calls[0].1.contains("new tag"), "{}", calls[0].1);
        assert_eq!(snap.repos[0].events.len(), 2);
        assert!(snap.repos[0].latest_remote.is_some());
    }

    #[tokio::test]
    async fn notifications_disabled_still_records_events() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let s = Settings {
            notifications_enabled: false,
            ..settings_for(ws.path())
        };
        let m = Monitor::new();
        m.run_cycle(&s, &mut state, &rec, T).await;
        push_changes(&f);
        let snap = m.run_cycle(&s, &mut state, &rec, T).await;
        assert!(rec.0.lock().unwrap().is_empty());
        assert!(!snap.repos[0].events.is_empty());
    }

    #[tokio::test]
    async fn unreachable_remote_marks_error_and_others_continue() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let bad = ws.path().join("bad");
        std::fs::create_dir(&bad).unwrap();
        git(&bad, &["init", "-q"]);
        git(
            &bad,
            &["remote", "add", "origin", "ssh://git@10.255.255.1/x.git"],
        );
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let snap = Monitor::new()
            .run_cycle(
                &settings_for(ws.path()),
                &mut state,
                &rec,
                Duration::from_secs(1),
            )
            .await;
        assert_eq!(snap.repos.len(), 2);
        let bad_status = snap.repos.iter().find(|r| r.name == "bad").unwrap();
        let good = snap.repos.iter().find(|r| r.name == "repo").unwrap();
        assert_eq!(
            bad_status.error.as_ref().unwrap().kind,
            AccessErrorKind::Vpn
        );
        assert!(good.error.is_none());
        assert!(!state.repos.contains_key(&bad_status.path));
    }

    #[tokio::test]
    async fn failing_ref_read_keeps_persisted_state_and_stays_silent() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let s = settings_for(ws.path());
        let m = Monitor::new();
        m.run_cycle(&s, &mut state, &rec, T).await;
        let before = state.clone();
        git(
            &ws.path().join("repo"),
            &["remote", "set-url", "origin", "/nonexistent/repo.git"],
        );
        let snap = m.run_cycle(&s, &mut state, &rec, T).await;
        assert!(snap.repos[0].error.is_some());
        assert!(rec.0.lock().unwrap().is_empty());
        let key = &snap.repos[0].path;
        assert_eq!(state.repos[key].refs, before.repos[key].refs);
        assert_eq!(state.repos[key].events, before.repos[key].events);
    }

    #[tokio::test]
    async fn removed_repo_is_dropped_from_state() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let s = settings_for(ws.path());
        let m = Monitor::new();
        m.run_cycle(&s, &mut state, &rec, T).await;
        assert_eq!(state.repos.len(), 1);
        std::fs::remove_dir_all(ws.path().join("repo")).unwrap();
        let snap = m.run_cycle(&s, &mut state, &rec, T).await;
        assert!(snap.repos.is_empty());
        assert!(state.repos.is_empty());
    }

    #[tokio::test]
    async fn panicked_repo_task_surfaces_internal_error() {
        let found = FoundRepo {
            path: "/nowhere/x".into(),
            workspace: "/nowhere".into(),
            relative_path: "x".into(),
            name: "x".into(),
        };
        let joined = tokio::spawn(async { panic!("boom") }).await;
        let outcome = outcome_from_join(joined, &found);
        let err = outcome.refs.unwrap_err();
        assert_eq!(err.kind, AccessErrorKind::Other);
        assert_eq!(err.message, "internal error");
    }

    #[tokio::test]
    async fn repo_without_remote_is_listed_without_error() {
        let ws = tempfile::TempDir::new().unwrap();
        let dir = ws.path().join("solo");
        std::fs::create_dir(&dir).unwrap();
        git(&dir, &["init", "-q"]);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let snap = Monitor::new()
            .run_cycle(&settings_for(ws.path()), &mut state, &rec, T)
            .await;
        assert_eq!(snap.repos.len(), 1);
        assert!(!snap.repos[0].has_remote);
        assert!(snap.repos[0].error.is_none());
        assert!(snap.repos[0].last_fetch_at.is_none());
    }
}
