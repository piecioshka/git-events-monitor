//! Activity that `git fetch` cannot see (pull requests, issues, releases, ...),
//! read from the GitHub Events API for repositories hosted on github.com.
//! Push, create and delete events are skipped: the ref diff already covers them.
//! These events only feed the Events view and never raise a notification.

use crate::model::{EventKind, GithubIssue, PersistedState, RepoEvent, Snapshot};
use crate::monitor::MAX_EVENTS;
use serde_json::Value;
use std::future::Future;
use std::process::Stdio;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

const CURL: &str = "/usr/bin/curl";
const MAX_TIME_SECONDS: &str = "15";
const SHORT_SHA: usize = 7;

fn split_remote(url: &str) -> Option<(&str, &str)> {
    let (authority, path) = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/')?,
        None => {
            let (authority, path) = url.split_once(':')?;
            if authority.contains('/') {
                return None;
            }
            (authority, path)
        }
    };
    let host = authority.rsplit('@').next()?;
    Some((host.split(':').next()?, path))
}

fn is_github_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    // `github.com-work` is the usual SSH alias for a second account.
    host == "github.com" || host == "ssh.github.com" || host.starts_with("github.com-")
}

fn is_name_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// `owner/repo` of a github.com remote, `None` for every other remote.
pub fn github_repo_of(url: &str) -> Option<String> {
    let (host, path) = split_remote(url)?;
    if !is_github_host(host) {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    (is_name_part(owner) && is_name_part(repo)).then(|| format!("{owner}/{repo}"))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146097 + day_of_era - 719468
}

/// `YYYY-MM-DDTHH:MM:SSZ` -> Unix seconds.
fn parse_timestamp(text: &str) -> Option<i64> {
    let part = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    if text.len() != 20 || !text.ends_with('Z') {
        return None;
    }
    let days = days_from_civil(part(0..4)?, part(5..7)?, part(8..10)?);
    Some(days * 86400 + part(11..13)? * 3600 + part(14..16)? * 60 + part(17..19)?)
}

fn text(event: &Value, pointer: &str) -> Option<String> {
    event.pointer(pointer)?.as_str().map(str::to_string)
}

/// `#12 Title`; the API leaves the title out of some payloads.
fn numbered(event: &Value, subject: &str) -> String {
    let number = event
        .pointer(&format!("{subject}/number"))
        .and_then(Value::as_u64)
        .map_or_else(String::new, |n| format!("#{n}"));
    match text(event, &format!("{subject}/title")) {
        Some(title) => format!("{number} {title}").trim().to_string(),
        None => number,
    }
}

fn wiki_pages(event: &Value) -> String {
    event
        .pointer("/payload/pages")
        .and_then(Value::as_array)
        .map(|pages| {
            pages
                .iter()
                .filter_map(|p| p.get("page_name")?.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

/// Kind, action and short text of an event; `None` for the types git covers.
fn classify(event: &Value) -> Option<(EventKind, Option<String>, String)> {
    let action = text(event, "/payload/action");
    Some(match event.get("type")?.as_str()? {
        "PullRequestEvent" => (
            EventKind::PullRequest,
            action,
            numbered(event, "/payload/pull_request"),
        ),
        "PullRequestReviewEvent" => (
            EventKind::PullRequestReview,
            text(event, "/payload/review/state").map(|s| s.to_lowercase()),
            numbered(event, "/payload/pull_request"),
        ),
        "PullRequestReviewCommentEvent" => (
            EventKind::PullRequestReviewComment,
            action,
            numbered(event, "/payload/pull_request"),
        ),
        "IssuesEvent" => (EventKind::Issue, action, numbered(event, "/payload/issue")),
        "IssueCommentEvent" => (
            EventKind::IssueComment,
            action,
            numbered(event, "/payload/issue"),
        ),
        "CommitCommentEvent" => (
            EventKind::CommitComment,
            action,
            text(event, "/payload/comment/commit_id")
                .map(|sha| sha.chars().take(SHORT_SHA).collect())
                .unwrap_or_default(),
        ),
        "ReleaseEvent" => (
            EventKind::Release,
            action,
            text(event, "/payload/release/tag_name").unwrap_or_default(),
        ),
        "DiscussionEvent" => (
            EventKind::Discussion,
            action,
            numbered(event, "/payload/discussion"),
        ),
        "DiscussionCommentEvent" => (
            EventKind::DiscussionComment,
            action,
            numbered(event, "/payload/discussion"),
        ),
        "ForkEvent" => (
            EventKind::Fork,
            action,
            text(event, "/payload/forkee/full_name").unwrap_or_default(),
        ),
        "WatchEvent" => (EventKind::Star, action, String::new()),
        "MemberEvent" => (
            EventKind::Member,
            action,
            text(event, "/payload/member/login").unwrap_or_default(),
        ),
        "PublicEvent" => (EventKind::Public, action, String::new()),
        "GollumEvent" => (EventKind::Wiki, action, wiki_pages(event)),
        _ => return None,
    })
}

pub fn to_repo_event(event: &Value) -> Option<RepoEvent> {
    let (kind, action, ref_name) = classify(event)?;
    Some(RepoEvent {
        kind,
        ref_name,
        count: None,
        at: parse_timestamp(event.get("created_at")?.as_str()?)?,
        actor: text(event, "/actor/login"),
        action,
    })
}

fn event_id(event: &Value) -> Option<u64> {
    event.get("id")?.as_str()?.parse().ok()
}

/// Events newer than `last_id`, and the id to remember. The first answer for a
/// repo is only a baseline, like the first ref snapshot.
fn select_new(events: &[Value], last_id: Option<u64>) -> (Vec<RepoEvent>, Option<u64>) {
    let newest = events.iter().filter_map(event_id).max().or(last_id);
    let Some(last_id) = last_id else {
        return (Vec::new(), newest);
    };
    let fresh = events
        .iter()
        .filter(|e| event_id(e).is_some_and(|id| id > last_id))
        .filter_map(to_repo_event)
        .collect();
    (fresh, newest)
}

#[derive(Debug, Clone, PartialEq)]
pub enum FetchResult {
    NotModified,
    Events {
        etag: Option<String>,
        events: Vec<Value>,
    },
    Unauthorized,
    RateLimited,
    /// No access to this one repo, or an unexpected answer: other repos may work.
    Skipped,
    /// The request never got an answer.
    Unreachable,
}

fn header<'a>(block: &'a str, name: &str) -> Option<&'a str> {
    block.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name).then(|| value.trim())
    })
}

/// Parses `curl --dump-header -` output; redirects add more header blocks.
pub fn parse_response(raw: &str) -> FetchResult {
    let mut rest = raw;
    let mut block = "";
    while rest.starts_with("HTTP/") {
        let Some((head, tail)) = rest.split_once("\r\n\r\n") else {
            return FetchResult::Skipped;
        };
        block = head;
        rest = tail;
    }
    let status = block
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1));
    match status {
        Some("200") => match serde_json::from_str::<Vec<Value>>(rest) {
            Ok(events) => FetchResult::Events {
                etag: header(block, "etag").map(str::to_string),
                events,
            },
            Err(_) => FetchResult::Skipped,
        },
        Some("304") => FetchResult::NotModified,
        Some("401") => FetchResult::Unauthorized,
        Some("429") => FetchResult::RateLimited,
        Some("403")
            if header(block, "x-ratelimit-remaining") == Some("0")
                || header(block, "retry-after").is_some()
                || rest.contains("rate limit") =>
        {
            FetchResult::RateLimited
        }
        _ => FetchResult::Skipped,
    }
}

fn curl_quote(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The request goes to curl as a config on stdin, so the token stays out of
/// the process list. System curl keeps the app free of an HTTP stack.
fn curl_config(token: &str, repo: &str, etag: Option<&str>) -> String {
    let mut config = format!(
        "url = \"https://api.github.com/repos/{repo}/events?per_page=100\"\n\
         header = \"Accept: application/vnd.github+json\"\n\
         header = \"User-Agent: GitEventsMonitor\"\n\
         header = \"Authorization: Bearer {}\"\n",
        curl_quote(token)
    );
    if let Some(etag) = etag {
        config.push_str(&format!(
            "header = \"If-None-Match: {}\"\n",
            curl_quote(etag)
        ));
    }
    config
}

async fn fetch_events(token: &str, repo: &str, etag: Option<&str>) -> FetchResult {
    let spawned = Command::new(CURL)
        .args(["--silent", "--location", "--proto", "=https"])
        .args(["--proto-redir", "=https", "--max-time", MAX_TIME_SECONDS])
        .args(["--dump-header", "-", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn();
    let Ok(mut child) = spawned else {
        return FetchResult::Unreachable;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let config = curl_config(token, repo, etag);
        if stdin.write_all(config.as_bytes()).await.is_err() {
            return FetchResult::Unreachable;
        }
    }
    match child.wait_with_output().await {
        Ok(output) if output.status.success() => {
            parse_response(&String::from_utf8_lossy(&output.stdout))
        }
        _ => FetchResult::Unreachable,
    }
}

/// Reads the events of every github.com repo in turn and merges them into the
/// state and the snapshot. A problem that would hit every next repo too ends
/// the pass and is reported through `Snapshot::github_issue`.
pub async fn poll_repos<F, Fut>(fetch: F, state: &mut PersistedState, snapshot: &mut Snapshot)
where
    F: Fn(String, Option<String>) -> Fut,
    Fut: Future<Output = FetchResult>,
{
    snapshot.github_issue = None;
    for repo in &mut snapshot.repos {
        let Some(name) = repo.remote_url.as_deref().and_then(github_repo_of) else {
            continue;
        };
        let Some(entry) = state.repos.get_mut(&repo.path) else {
            continue;
        };
        match fetch(name, entry.github_etag.clone()).await {
            FetchResult::Events { etag, events } => {
                let (fresh, newest) = select_new(&events, entry.github_last_event_id);
                entry.github_etag = etag;
                entry.github_last_event_id = newest;
                if !fresh.is_empty() {
                    entry.events.extend(fresh);
                    // The API reports past times, so a plain prepend would misorder.
                    entry.events.sort_by_key(|e| std::cmp::Reverse(e.at));
                    entry.events.truncate(MAX_EVENTS);
                    repo.events = entry.events.clone();
                }
            }
            FetchResult::NotModified | FetchResult::Skipped => {}
            FetchResult::Unauthorized => {
                snapshot.github_issue = Some(GithubIssue::InvalidToken);
                return;
            }
            FetchResult::RateLimited => {
                snapshot.github_issue = Some(GithubIssue::RateLimited);
                return;
            }
            FetchResult::Unreachable => {
                snapshot.github_issue = Some(GithubIssue::Unreachable);
                return;
            }
        }
    }
}

pub async fn poll(token: &str, state: &mut PersistedState, snapshot: &mut Snapshot) {
    let token = token.to_string();
    poll_repos(
        |repo, etag| {
            let token = token.clone();
            async move { fetch_events(&token, &repo, etag.as_deref()).await }
        },
        state,
        snapshot,
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{PersistedRepo, RepoStatus};
    use serde_json::json;
    use std::sync::Mutex;

    #[test]
    fn recognizes_github_remotes_only() {
        for url in [
            "git@github.com:acme/app.git",
            "https://github.com/acme/app.git",
            "https://github.com/acme/app",
            "ssh://git@github.com/acme/app.git",
            "ssh://git@ssh.github.com:443/acme/app.git",
            "git@github.com-work:acme/app.git",
        ] {
            assert_eq!(github_repo_of(url).as_deref(), Some("acme/app"), "{url}");
        }
        for url in [
            "git@git.example.com:acme/app.git",
            "https://gitlab.com/acme/app.git",
            "ssh://git@git.example.com:7999/acme/app.git",
            "/Users/dev/github.com/acme/app.git",
            "file:///github.com/acme/app.git",
            "https://github.com/acme",
            "https://github.com/acme/a/b",
            "https://github.com/acme/a\"b",
        ] {
            assert_eq!(github_repo_of(url), None, "{url}");
        }
    }

    #[test]
    fn parses_api_timestamps() {
        assert_eq!(parse_timestamp("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_timestamp("2000-03-01T00:00:00Z"), Some(951868800));
        assert_eq!(parse_timestamp("2024-02-29T12:00:00Z"), Some(1709208000));
        assert_eq!(parse_timestamp("yesterday"), None);
    }

    fn raw(id: u64, kind: &str, payload: Value) -> Value {
        json!({
            "id": id.to_string(),
            "type": kind,
            "actor": { "login": "octocat" },
            "created_at": "1970-01-01T00:01:40Z",
            "payload": payload,
        })
    }

    fn mapped(kind: &str, payload: Value) -> (EventKind, Option<String>, String) {
        let event = to_repo_event(&raw(1, kind, payload)).unwrap();
        assert_eq!(event.at, 100);
        assert_eq!(event.actor.as_deref(), Some("octocat"));
        (event.kind, event.action, event.ref_name)
    }

    #[test]
    fn maps_every_event_type_the_git_diff_cannot_see() {
        let issue = json!({ "number": 7, "title": "Crash" });
        let pr = json!({ "number": 8 });
        let cases = [
            (
                "PullRequestEvent",
                json!({ "action": "merged", "pull_request": pr }),
                EventKind::PullRequest,
                Some("merged"),
                "#8",
            ),
            (
                "PullRequestReviewEvent",
                json!({ "action": "created", "review": { "state": "APPROVED" }, "pull_request": pr }),
                EventKind::PullRequestReview,
                Some("approved"),
                "#8",
            ),
            (
                "PullRequestReviewCommentEvent",
                json!({ "action": "created", "pull_request": pr }),
                EventKind::PullRequestReviewComment,
                Some("created"),
                "#8",
            ),
            (
                "IssuesEvent",
                json!({ "action": "opened", "issue": issue }),
                EventKind::Issue,
                Some("opened"),
                "#7 Crash",
            ),
            (
                "IssueCommentEvent",
                json!({ "action": "created", "issue": issue }),
                EventKind::IssueComment,
                Some("created"),
                "#7 Crash",
            ),
            (
                "CommitCommentEvent",
                json!({ "comment": { "commit_id": "abcdef0123" } }),
                EventKind::CommitComment,
                None,
                "abcdef0",
            ),
            (
                "ReleaseEvent",
                json!({ "action": "published", "release": { "tag_name": "v1" } }),
                EventKind::Release,
                Some("published"),
                "v1",
            ),
            (
                "DiscussionEvent",
                json!({ "action": "created", "discussion": { "number": 3, "title": "Idea" } }),
                EventKind::Discussion,
                Some("created"),
                "#3 Idea",
            ),
            (
                "DiscussionCommentEvent",
                json!({ "action": "created", "discussion": { "number": 3, "title": "Idea" } }),
                EventKind::DiscussionComment,
                Some("created"),
                "#3 Idea",
            ),
            (
                "ForkEvent",
                json!({ "forkee": { "full_name": "me/app" } }),
                EventKind::Fork,
                None,
                "me/app",
            ),
            (
                "WatchEvent",
                json!({ "action": "started" }),
                EventKind::Star,
                Some("started"),
                "",
            ),
            (
                "MemberEvent",
                json!({ "action": "added", "member": { "login": "pat" } }),
                EventKind::Member,
                Some("added"),
                "pat",
            ),
            ("PublicEvent", json!({}), EventKind::Public, None, ""),
            (
                "GollumEvent",
                json!({ "pages": [{ "page_name": "Home" }, { "page_name": "FAQ" }] }),
                EventKind::Wiki,
                None,
                "Home, FAQ",
            ),
        ];
        for (name, payload, kind, action, text) in cases {
            assert_eq!(
                mapped(name, payload),
                (kind, action.map(str::to_string), text.to_string()),
                "{name}"
            );
        }
    }

    #[test]
    fn git_covered_and_unknown_types_are_ignored() {
        for kind in ["PushEvent", "CreateEvent", "DeleteEvent", "SomeNewEvent"] {
            assert_eq!(to_repo_event(&raw(1, kind, json!({}))), None, "{kind}");
        }
    }

    #[test]
    fn parses_responses() {
        let ok = "HTTP/2 200 \r\nETag: W/\"abc\"\r\n\r\n[{\"id\":\"1\"}]";
        assert_eq!(
            parse_response(ok),
            FetchResult::Events {
                etag: Some("W/\"abc\"".into()),
                events: vec![json!({ "id": "1" })],
            }
        );
        let moved = "HTTP/2 301 \r\nlocation: x\r\n\r\nHTTP/2 304 \r\n\r\n";
        assert_eq!(parse_response(moved), FetchResult::NotModified);
        assert_eq!(
            parse_response("HTTP/2 401 \r\n\r\n{}"),
            FetchResult::Unauthorized
        );
        assert_eq!(
            parse_response("HTTP/2 404 \r\n\r\n{}"),
            FetchResult::Skipped
        );
        assert_eq!(
            parse_response("HTTP/2 200 \r\n\r\nnot json"),
            FetchResult::Skipped
        );
        assert_eq!(
            parse_response("HTTP/2 429 \r\n\r\n"),
            FetchResult::RateLimited
        );
        assert_eq!(
            parse_response("HTTP/2 403 \r\nx-ratelimit-remaining: 0\r\n\r\n{}"),
            FetchResult::RateLimited
        );
        assert_eq!(
            parse_response("HTTP/2 403 \r\n\r\nsecondary rate limit"),
            FetchResult::RateLimited
        );
        assert_eq!(
            parse_response("HTTP/2 403 \r\n\r\nforbidden"),
            FetchResult::Skipped
        );
    }

    #[test]
    fn curl_config_escapes_quotes_and_sends_the_etag() {
        let config = curl_config("tok", "a/b", Some("W/\"x\""));
        assert!(config.contains("repos/a/b/events"));
        assert!(config.contains("Bearer tok"));
        assert!(config.contains("If-None-Match: W/\\\"x\\\""));
        assert!(!curl_config("tok", "a/b", None).contains("If-None-Match"));
    }

    /// Sends one real request, so it runs only on request.
    #[tokio::test]
    #[ignore]
    async fn real_api_rejects_a_fake_token() {
        let result = fetch_events("fake_token", "octocat/Hello-World", None).await;
        assert_eq!(result, FetchResult::Unauthorized);
    }

    fn snapshot_with(urls: &[&str]) -> (Snapshot, PersistedState) {
        let mut state = PersistedState::default();
        let repos = urls
            .iter()
            .enumerate()
            .map(|(i, url)| {
                let path = format!("/r{i}");
                state.repos.insert(path.clone(), PersistedRepo::default());
                RepoStatus {
                    path,
                    name: format!("r{i}"),
                    workspace: "/".into(),
                    relative_path: format!("r{i}"),
                    remote_url: Some((*url).to_string()),
                    has_remote: true,
                    latest_remote: None,
                    local_head: None,
                    untracked_files: 0,
                    unpushed_commits: 0,
                    last_fetch_at: None,
                    error: None,
                    events: Vec::new(),
                }
            })
            .collect();
        let snapshot = Snapshot {
            repos,
            last_check_at: None,
            checking: false,
            github_issue: None,
        };
        (snapshot, state)
    }

    fn answer(ids: &[u64]) -> FetchResult {
        FetchResult::Events {
            etag: Some("e".into()),
            events: ids
                .iter()
                .map(|id| raw(*id, "IssuesEvent", json!({ "action": "opened" })))
                .collect(),
        }
    }

    #[tokio::test]
    async fn first_answer_is_a_baseline_and_later_ones_add_only_new_events() {
        let (mut snapshot, mut state) = snapshot_with(&["git@github.com:a/b.git"]);
        poll_repos(|_, _| async { answer(&[10, 9]) }, &mut state, &mut snapshot).await;
        assert!(snapshot.repos[0].events.is_empty());
        assert_eq!(state.repos["/r0"].github_last_event_id, Some(10));
        assert_eq!(state.repos["/r0"].github_etag.as_deref(), Some("e"));

        poll_repos(
            |_, _| async { answer(&[12, 11, 10]) },
            &mut state,
            &mut snapshot,
        )
        .await;
        assert_eq!(snapshot.repos[0].events.len(), 2);
        assert_eq!(state.repos["/r0"].events.len(), 2);
        assert_eq!(state.repos["/r0"].github_last_event_id, Some(12));
    }

    #[tokio::test]
    async fn merged_events_are_ordered_by_time() {
        let (mut snapshot, mut state) = snapshot_with(&["git@github.com:a/b.git"]);
        let entry = state.repos.get_mut("/r0").unwrap();
        entry.github_last_event_id = Some(1);
        entry.events.push(RepoEvent {
            kind: EventKind::NewCommits,
            ref_name: "origin/main".into(),
            count: Some(1),
            at: 50,
            actor: None,
            action: None,
        });
        poll_repos(|_, _| async { answer(&[2]) }, &mut state, &mut snapshot).await;
        let kinds: Vec<EventKind> = snapshot.repos[0].events.iter().map(|e| e.kind).collect();
        assert_eq!(kinds, vec![EventKind::Issue, EventKind::NewCommits]);
    }

    #[tokio::test]
    async fn sends_the_stored_etag_and_skips_other_hosts() {
        let (mut snapshot, mut state) =
            snapshot_with(&["git@github.com:a/b.git", "git@git.example.com:c/d.git"]);
        state.repos.get_mut("/r0").unwrap().github_etag = Some("old".into());
        let calls = Mutex::new(Vec::new());
        poll_repos(
            |repo, etag| {
                calls.lock().unwrap().push((repo, etag));
                async { FetchResult::NotModified }
            },
            &mut state,
            &mut snapshot,
        )
        .await;
        assert_eq!(
            *calls.lock().unwrap(),
            vec![("a/b".to_string(), Some("old".to_string()))]
        );
        assert_eq!(state.repos["/r0"].github_etag.as_deref(), Some("old"));
    }

    #[tokio::test]
    async fn account_wide_problems_stop_the_pass_and_are_reported() {
        let cases = [
            (FetchResult::Unauthorized, GithubIssue::InvalidToken),
            (FetchResult::RateLimited, GithubIssue::RateLimited),
            (FetchResult::Unreachable, GithubIssue::Unreachable),
        ];
        for (result, issue) in cases {
            let (mut snapshot, mut state) =
                snapshot_with(&["git@github.com:a/b.git", "git@github.com:c/d.git"]);
            let calls = Mutex::new(0);
            poll_repos(
                |_, _| {
                    *calls.lock().unwrap() += 1;
                    let result = result.clone();
                    async move { result }
                },
                &mut state,
                &mut snapshot,
            )
            .await;
            assert_eq!(*calls.lock().unwrap(), 1);
            assert_eq!(snapshot.github_issue, Some(issue));
        }
    }

    #[tokio::test]
    async fn one_inaccessible_repo_does_not_stop_the_others() {
        let (mut snapshot, mut state) =
            snapshot_with(&["git@github.com:a/b.git", "git@github.com:c/d.git"]);
        let calls = Mutex::new(0);
        poll_repos(
            |_, _| {
                *calls.lock().unwrap() += 1;
                async { FetchResult::Skipped }
            },
            &mut state,
            &mut snapshot,
        )
        .await;
        assert_eq!(*calls.lock().unwrap(), 2);
        assert_eq!(snapshot.github_issue, None);
    }
}
