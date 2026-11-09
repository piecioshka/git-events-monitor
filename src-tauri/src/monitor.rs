use crate::diff::{diff_refs, summarize, to_events};
use crate::discovery::{discover, FoundRepo};
use crate::git;
use crate::links::{event_url, notification_url};
use crate::model::{
    AccessError, AccessErrorKind, CommitInfo, LocalHead, NotificationSound, PersistedState, RefMap,
    RepoStatus, Settings, Snapshot,
};
use crate::sounds;
use crate::ssh::{first_keys, remote_host, ssh_host_of};
use crate::visibility;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Semaphore;

const MAX_CONCURRENT: usize = 4;
const MAX_EVENTS: usize = 50;

pub trait Notifier: Send + Sync {
    /// `url` is the page a click on the notification opens.
    fn notify(&self, title: &str, body: &str, url: Option<&str>);
    /// Called at most once per check, when that check should make a sound.
    fn play_sound(&self, _sound: NotificationSound, _volume: u8) {}
}

#[derive(Debug, Default, Clone)]
pub struct Monitor;

/// What the repo looks like after its fetch. Local reads only, no SSH.
#[derive(Default)]
struct LocalInfo {
    latest_remote: Option<CommitInfo>,
    local_head: Option<LocalHead>,
    untracked_files: u32,
    unpushed_commits: u32,
}

async fn read_local(path: &Path, has_remote: bool) -> LocalInfo {
    LocalInfo {
        latest_remote: if has_remote {
            git::latest_remote_commit(path).await
        } else {
            None
        },
        local_head: git::local_head(path).await,
        untracked_files: git::untracked_files(path).await,
        unpushed_commits: if has_remote {
            git::unpushed_commits(path).await
        } else {
            0
        },
    }
}

/// Re-reads the local part of a status, e.g. after a pull.
pub async fn refresh_local(repo: &mut RepoStatus) {
    let local = read_local(Path::new(&repo.path), repo.has_remote).await;
    repo.latest_remote = local.latest_remote;
    repo.local_head = local.local_head;
    repo.untracked_files = local.untracked_files;
    repo.unpushed_commits = local.unpushed_commits;
}

/// Result of checking one repo.
struct RepoOutcome {
    found: FoundRepo,
    remote_url: Option<String>,
    has_remote: bool,
    /// `Ok(None)` when there is no remote (nothing fetched).
    refs: Result<Option<RefMap>, AccessError>,
    local: LocalInfo,
}

/// Pause before the single retry of a fetch that looked like a VPN problem.
const RETRY_DELAY: Duration = Duration::from_secs(2);

/// Splits repo indexes into fetch groups: repos whose remotes share an SSH
/// host form one group (they run one after another over one connection),
/// every other repo is a group of its own. Groups and their members keep
/// discovery order.
pub fn fetch_groups(urls: &[Option<String>]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut by_host: HashMap<String, usize> = HashMap::new();
    for (index, url) in urls.iter().enumerate() {
        match url.as_deref().and_then(ssh_host_of) {
            Some(host) => match by_host.get(&host) {
                Some(&group) => groups[group].push(index),
                None => {
                    by_host.insert(host, groups.len());
                    groups.push(vec![index]);
                }
            },
            None => groups.push(vec![index]),
        }
    }
    groups
}

/// Only the first failure, and only of the VPN kind, is retried: a busy host
/// sometimes drops a connect that works a moment later.
pub fn should_retry(error: &AccessError, attempt: u32) -> bool {
    attempt == 0 && error.kind == AccessErrorKind::Vpn
}

pub(crate) fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Fetch, then read the refs; one retry after `RETRY_DELAY` (see `should_retry`).
async fn fetch_refs(path: &Path, timeout: Duration) -> Result<RefMap, AccessError> {
    let mut attempt = 0;
    loop {
        let result = match git::fetch(path, timeout).await {
            Ok(()) => git::current_refs(path, timeout).await,
            Err(e) => Err(e),
        };
        match result {
            Err(e) if should_retry(&e, attempt) => {
                attempt += 1;
                tokio::time::sleep(RETRY_DELAY).await;
            }
            other => return other,
        }
    }
}

async fn check_repo(
    found: FoundRepo,
    remote_url: Option<String>,
    timeout: Duration,
) -> RepoOutcome {
    let has_remote = remote_url.is_some();
    let refs = if let Some(url) = remote_url.as_deref() {
        fetch_refs(&found.path, timeout)
            .await
            .map(Some)
            .map_err(|e| AccessError {
                host: remote_host(url),
                ..e
            })
    } else {
        Ok(None)
    };
    let local = read_local(&found.path, has_remote).await;
    RepoOutcome {
        found,
        remote_url,
        has_remote,
        refs,
        local,
    }
}

/// Outcome of a repo whose task panicked or was cancelled: an internal error,
/// so it does not look like a repo without a remote.
fn internal_error_outcome(found: &FoundRepo, remote_url: Option<String>) -> RepoOutcome {
    let host = remote_url.as_deref().and_then(remote_host);
    RepoOutcome {
        found: found.clone(),
        has_remote: remote_url.is_some(),
        remote_url,
        refs: Err(AccessError {
            kind: AccessErrorKind::Other,
            message: "internal error".into(),
            host,
        }),
        local: LocalInfo::default(),
    }
}

/// First remote URL of every repo, at most `MAX_CONCURRENT` reads at a time.
async fn remote_urls(found: &[FoundRepo], semaphore: &Arc<Semaphore>) -> Vec<Option<String>> {
    let mut handles = Vec::new();
    for repo in found.iter().cloned() {
        let sem = semaphore.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            git::remote_url(&repo.path).await
        }));
    }
    let mut urls = Vec::new();
    for handle in handles {
        urls.push(handle.await.ok().flatten());
    }
    urls
}

/// Checks all repos: groups in parallel (bounded), repos of a group in turn.
/// Returns outcomes in discovery order.
async fn check_all(found: &[FoundRepo], timeout: Duration) -> Vec<RepoOutcome> {
    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT));
    let urls = remote_urls(found, &semaphore).await;
    let mut handles = Vec::new();
    for group in fetch_groups(&urls) {
        let members: Vec<(usize, FoundRepo, Option<String>)> = group
            .iter()
            .map(|&i| (i, found[i].clone(), urls[i].clone()))
            .collect();
        let sem = semaphore.clone();
        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok();
            let mut outcomes = Vec::new();
            for (index, repo, url) in members {
                outcomes.push((index, check_repo(repo, url, timeout).await));
            }
            outcomes
        });
        handles.push((group, handle));
    }
    let mut slots: Vec<Option<RepoOutcome>> = found.iter().map(|_| None).collect();
    for (group, handle) in handles {
        match handle.await {
            Ok(outcomes) => {
                for (index, outcome) in outcomes {
                    slots[index] = Some(outcome);
                }
            }
            Err(_) => {
                for index in group {
                    slots[index] = Some(internal_error_outcome(&found[index], urls[index].clone()));
                }
            }
        }
    }
    slots
        .into_iter()
        .zip(found.iter().zip(urls))
        .map(|(slot, (repo, url))| slot.unwrap_or_else(|| internal_error_outcome(repo, url)))
        .collect()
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
        let mut found = discover(&settings.workspaces);
        found.retain(|repo| !settings.ignored_repos.contains(&path_key(repo)));
        let outcomes = check_all(&found, fetch_timeout).await;

        // Drop state for repos that are no longer discovered.
        let keys: HashSet<String> = found.iter().map(path_key).collect();
        state.repos.retain(|k, _| keys.contains(k));

        let mut repos = Vec::new();
        let mut any_event = false;
        for outcome in outcomes {
            let status = self
                .apply(outcome, settings, state, notifier, now, &mut any_event)
                .await;
            repos.push(status);
        }
        if let Some(sound) = sounds::selected(settings, any_event) {
            notifier.play_sound(sound, settings.sound_volume);
        }
        visibility::refresh(&mut repos, state, now).await;
        attach_ssh_keys(&mut repos).await;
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
        any_event: &mut bool,
    ) -> RepoStatus {
        let RepoOutcome {
            found,
            remote_url,
            has_remote,
            refs,
            local,
        } = outcome;
        let key = path_key(&found);
        let web_url = remote_url.as_deref().and_then(visibility::github_web_url);
        let mut error = None;
        match refs {
            Ok(Some(current)) => {
                let seen_before = state.repos.contains_key(&key);
                let entry = state.repos.entry(key.clone()).or_default();
                if seen_before {
                    let changes = diff_refs(&entry.refs, &current);
                    let mut new_events = to_events(&found.path, &changes, now).await;
                    if let Some(web_url) = &web_url {
                        for event in &mut new_events {
                            event.url = event_url(web_url, event);
                        }
                    }
                    if !new_events.is_empty() {
                        *any_event |= !new_events.is_empty();
                        if settings.notifications_enabled {
                            let (title, body) = summarize(&found.name, &new_events);
                            let url = web_url
                                .as_deref()
                                .map(|web_url| notification_url(web_url, &new_events));
                            notifier.notify(&title, &body, url.as_deref());
                        }
                        entry.events.splice(0..0, new_events);
                        entry.events.truncate(MAX_EVENTS);
                    }
                }
                entry.refs = current;
                entry.last_fetch_at = Some(now);
            }
            Ok(None) => {}
            Err(e) => error = Some(e),
        }

        let (last_fetch_at, events) = state
            .repos
            .get(&key)
            .map_or((None, Vec::new()), |r| (r.last_fetch_at, r.events.clone()));
        RepoStatus {
            path: key,
            name: found.name.clone(),
            workspace: found.workspace.to_string_lossy().into_owned(),
            relative_path: found.relative_path.clone(),
            remote_url,
            has_remote,
            latest_remote: local.latest_remote,
            local_head: local.local_head,
            untracked_files: local.untracked_files,
            unpushed_commits: local.unpushed_commits,
            last_fetch_at,
            error,
            events,
            is_private: false,
            web_url,
            ssh_key: None,
        }
    }
}

async fn attach_ssh_keys(repos: &mut [RepoStatus]) {
    let remotes: Vec<(String, Option<String>)> = repos
        .iter()
        .map(|repo| (repo.name.clone(), repo.remote_url.clone()))
        .collect();
    let keys = first_keys(&remotes).await;
    for repo in repos {
        let host = repo.remote_url.as_deref().and_then(ssh_host_of);
        repo.ssh_key = host.and_then(|host| keys.get(&host).cloned());
    }
}

fn path_key(found: &FoundRepo) -> String {
    found.path.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_support::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorder(Mutex<Vec<(String, String)>>);

    impl Notifier for Recorder {
        fn notify(&self, title: &str, body: &str, _url: Option<&str>) {
            self.0.lock().unwrap().push((title.into(), body.into()));
        }
    }

    const T: Duration = Duration::from_secs(20);

    fn settings_for(ws: &std::path::Path) -> Settings {
        Settings {
            workspaces: vec![ws.to_string_lossy().into_owned()],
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

    #[test]
    fn fetch_groups_share_ssh_hosts_only() {
        let urls: Vec<Option<String>> = vec![
            Some("git@git.example.com:a/one.git".into()),
            Some("https://github.com/acme/two.git".into()),
            None,
            Some("ssh://git@git.example.com:7999/b/three.git".into()),
            Some("git@github.com:acme/four.git".into()),
            Some("https://github.com/acme/five.git".into()),
            Some("/Users/dev/local.git".into()),
            Some("git@github.com:acme/six.git".into()),
            None,
        ];
        assert_eq!(
            fetch_groups(&urls),
            vec![
                vec![0, 3],
                vec![1],
                vec![2],
                vec![4, 7],
                vec![5],
                vec![6],
                vec![8],
            ]
        );
        assert!(fetch_groups(&[]).is_empty());
    }

    #[test]
    fn only_first_vpn_failure_is_retried() {
        let error = |kind| AccessError {
            kind,
            message: String::new(),
            host: None,
        };
        assert!(should_retry(&error(AccessErrorKind::Vpn), 0));
        assert!(!should_retry(&error(AccessErrorKind::Vpn), 1));
        assert!(!should_retry(&error(AccessErrorKind::SshKey), 0));
        assert!(!should_retry(&error(AccessErrorKind::Other), 0));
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

    #[derive(Default)]
    struct SoundRecorder(Mutex<Vec<(NotificationSound, u8)>>);

    impl Notifier for SoundRecorder {
        fn notify(&self, _title: &str, _body: &str, _url: Option<&str>) {}

        fn play_sound(&self, sound: NotificationSound, volume: u8) {
            self.0.lock().unwrap().push((sound, volume));
        }
    }

    #[tokio::test]
    async fn a_check_with_several_events_plays_the_chosen_sound_once() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = SoundRecorder::default();
        let mut state = PersistedState::default();
        let s = settings_for(ws.path());
        let m = Monitor::new();
        m.run_cycle(&s, &mut state, &rec, T).await;
        push_changes(&f);
        m.run_cycle(&s, &mut state, &rec, T).await;
        // The first check only records the baseline, so it stays silent.
        assert_eq!(
            *rec.0.lock().unwrap(),
            vec![(NotificationSound::Glass, 100)]
        );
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
        let bad_error = bad_status.error.as_ref().unwrap();
        assert_eq!(bad_error.kind, AccessErrorKind::Vpn);
        assert_eq!(bad_error.host.as_deref(), Some("10.255.255.1"));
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
        // A local path has no host to name.
        assert_eq!(snap.repos[0].error.as_ref().unwrap().host, None);
        assert!(rec.0.lock().unwrap().is_empty());
        let key = &snap.repos[0].path;
        assert_eq!(state.repos[key].refs, before.repos[key].refs);
        assert_eq!(state.repos[key].events, before.repos[key].events);
    }

    #[tokio::test]
    async fn ignored_repo_is_skipped_and_comes_back_without_a_backlog() {
        let f = Fixture::new();
        let ws = workspace_with(&f);
        let rec = Recorder::default();
        let mut state = PersistedState::default();
        let watching = settings_for(ws.path());
        let ignoring = Settings {
            ignored_repos: vec![ws.path().join("repo").to_string_lossy().into_owned()],
            ..watching.clone()
        };
        let m = Monitor::new();
        m.run_cycle(&watching, &mut state, &rec, T).await;

        push_changes(&f);
        let snap = m.run_cycle(&ignoring, &mut state, &rec, T).await;
        assert!(snap.repos.is_empty());
        assert!(state.repos.is_empty());

        let snap = m.run_cycle(&watching, &mut state, &rec, T).await;
        assert_eq!(snap.repos.len(), 1);
        assert!(snap.repos[0].events.is_empty());
        assert!(rec.0.lock().unwrap().is_empty());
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
        let outcome = internal_error_outcome(&found, Some("git@h:x.git".into()));
        assert!(outcome.has_remote);
        let err = outcome.refs.unwrap_err();
        assert_eq!(err.kind, AccessErrorKind::Other);
        assert_eq!(err.message, "internal error");
        assert_eq!(err.host.as_deref(), Some("h"));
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
