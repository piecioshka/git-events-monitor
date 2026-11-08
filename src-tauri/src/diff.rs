use crate::git::{count_commits, is_ancestor};
use crate::model::{EventKind, RefMap, RepoEvent};
use std::path::Path;

const MAX_PARTS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefChange {
    Created {
        name: String,
        sha: String,
    },
    Deleted {
        name: String,
    },
    Updated {
        name: String,
        old: String,
        new: String,
    },
}

/// Compares two ref snapshots; result is ordered by ref name.
pub fn diff_refs(old: &RefMap, new: &RefMap) -> Vec<RefChange> {
    let mut changes = Vec::new();
    for (name, sha) in new {
        match old.get(name) {
            None => changes.push(RefChange::Created {
                name: name.clone(),
                sha: sha.clone(),
            }),
            Some(old_sha) if old_sha != sha => changes.push(RefChange::Updated {
                name: name.clone(),
                old: old_sha.clone(),
                new: sha.clone(),
            }),
            Some(_) => {}
        }
    }
    for name in old.keys() {
        if !new.contains_key(name) {
            changes.push(RefChange::Deleted { name: name.clone() });
        }
    }
    changes.sort_by(|a, b| change_name(a).cmp(change_name(b)));
    changes
}

fn change_name(change: &RefChange) -> &str {
    match change {
        RefChange::Created { name, .. }
        | RefChange::Deleted { name }
        | RefChange::Updated { name, .. } => name,
    }
}

const TAG_PREFIX: &str = "refs/remote-tags/";

fn is_tag(full: &str) -> bool {
    full.starts_with(TAG_PREFIX)
}

/// `refs/remotes/origin/main` -> `origin/main`; `refs/remote-tags/origin/v1` -> `v1`.
fn short_name(full: &str) -> &str {
    if let Some(rest) = full.strip_prefix(TAG_PREFIX) {
        return rest.split_once('/').map_or(rest, |(_, tag)| tag);
    }
    full.strip_prefix("refs/remotes/").unwrap_or(full)
}

fn event(kind: EventKind, full: &str, count: Option<u32>, at: i64) -> RepoEvent {
    RepoEvent {
        kind,
        ref_name: short_name(full).to_string(),
        count,
        at,
        sha: None,
        base_sha: None,
        url: None,
    }
}

/// An event about commits, which can link to them.
fn commit_event(
    kind: EventKind,
    full: &str,
    count: Option<u32>,
    at: i64,
    old: &str,
    new: &str,
) -> RepoEvent {
    RepoEvent {
        sha: Some(new.to_string()),
        base_sha: Some(old.to_string()),
        ..event(kind, full, count, at)
    }
}

/// Turns ref changes into events.
pub async fn to_events(repo: &Path, changes: &[RefChange], now: i64) -> Vec<RepoEvent> {
    let mut events = Vec::new();
    for change in changes {
        match change {
            RefChange::Created { name, .. } => {
                let kind = if is_tag(name) {
                    EventKind::NewTag
                } else {
                    EventKind::NewBranch
                };
                events.push(event(kind, name, None, now));
            }
            RefChange::Deleted { name } => {
                let kind = if is_tag(name) {
                    EventKind::DeletedTag
                } else {
                    EventKind::DeletedBranch
                };
                events.push(event(kind, name, None, now));
            }
            RefChange::Updated { name, old, new } => {
                if is_tag(name) {
                    events.push(event(EventKind::MovedTag, name, None, now));
                    continue;
                }
                let (kind, count) = match is_ancestor(repo, old, new).await {
                    Some(false) => (EventKind::ForcePush, None),
                    Some(true) => (EventKind::NewCommits, count_commits(repo, old, new).await),
                    None => (EventKind::NewCommits, None),
                };
                events.push(commit_event(kind, name, count, now, old, new));
            }
        }
    }
    events
}

fn describe(event: &RepoEvent) -> String {
    let b = &event.ref_name;
    match event.kind {
        EventKind::NewCommits => match event.count {
            Some(1) => format!("1 new commit on {b}"),
            Some(n) => format!("{n} new commits on {b}"),
            None => format!("new commits on {b}"),
        },
        EventKind::ForcePush => format!("force push on {b}"),
        EventKind::NewBranch => format!("new branch {b}"),
        EventKind::DeletedBranch => format!("deleted branch {b}"),
        EventKind::NewTag => format!("new tag {b}"),
        EventKind::DeletedTag => format!("deleted tag {b}"),
        EventKind::MovedTag => format!("moved tag {b}"),
    }
}

/// Notification text: title is the repo name, body lists up to 4 events.
pub fn summarize(repo_name: &str, events: &[RepoEvent]) -> (String, String) {
    let mut parts: Vec<String> = events.iter().take(MAX_PARTS).map(describe).collect();
    if events.len() > MAX_PARTS {
        parts.push(format!("+{} more", events.len() - MAX_PARTS));
    }
    (repo_name.to_string(), parts.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::test_support::*;
    use crate::git::{current_refs, fetch};
    use std::time::Duration;

    fn map(entries: &[(&str, &str)]) -> RefMap {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn ev(kind: EventKind, name: &str, count: Option<u32>) -> RepoEvent {
        RepoEvent {
            kind,
            ref_name: name.to_string(),
            count,
            at: 0,
            sha: None,
            base_sha: None,
            url: None,
        }
    }

    #[test]
    fn diff_detects_created_deleted_updated() {
        let old = map(&[
            ("refs/remotes/origin/main", "a"),
            ("refs/remotes/origin/gone", "b"),
        ]);
        let new = map(&[
            ("refs/remotes/origin/main", "c"),
            ("refs/remote-tags/origin/v1", "d"),
        ]);
        let changes = diff_refs(&old, &new);
        assert_eq!(
            changes,
            vec![
                RefChange::Created {
                    name: "refs/remote-tags/origin/v1".into(),
                    sha: "d".into()
                },
                RefChange::Deleted {
                    name: "refs/remotes/origin/gone".into()
                },
                RefChange::Updated {
                    name: "refs/remotes/origin/main".into(),
                    old: "a".into(),
                    new: "c".into()
                },
            ]
        );
    }

    #[test]
    fn diff_ignores_unchanged() {
        let m = map(&[("refs/remotes/origin/main", "a")]);
        assert!(diff_refs(&m, &m).is_empty());
    }

    #[test]
    fn summarize_en() {
        let events = [
            ev(EventKind::NewCommits, "origin/main", Some(3)),
            ev(EventKind::NewTag, "v1.2", None),
        ];
        let (title, body) = summarize("repo", &events);
        assert_eq!(title, "repo");
        assert_eq!(body, "3 new commits on origin/main, new tag v1.2");
        let (_, one) = summarize("r", &[ev(EventKind::NewCommits, "origin/main", Some(1))]);
        assert_eq!(one, "1 new commit on origin/main");
    }

    #[test]
    fn summarize_moved_tag_and_missing_count() {
        let events = [
            ev(EventKind::MovedTag, "v1", None),
            ev(EventKind::NewCommits, "origin/main", None),
        ];
        let (_, en) = summarize("r", &events);
        assert_eq!(en, "moved tag v1, new commits on origin/main");
    }

    #[tokio::test]
    async fn unknown_old_sha_is_not_force_push() {
        let f = Fixture::new();
        let head = git(&f.clone, &["rev-parse", "HEAD"]).trim().to_string();
        let changes = [RefChange::Updated {
            name: "refs/remotes/origin/main".into(),
            old: "0123456789012345678901234567890123456789".into(),
            new: head,
        }];
        let events = to_events(&f.clone, &changes, 1).await;
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::NewCommits);
        assert_eq!(events[0].count, None);
    }

    #[tokio::test]
    async fn moved_tag_event() {
        let f = Fixture::new();
        let changes = [RefChange::Updated {
            name: "refs/remote-tags/origin/v1".into(),
            old: "a".into(),
            new: "b".into(),
        }];
        let events = to_events(&f.clone, &changes, 1).await;
        assert_eq!(events[0].kind, EventKind::MovedTag);
        assert_eq!(events[0].ref_name, "v1");
    }

    #[test]
    fn summarize_other_kinds() {
        let events = [
            ev(EventKind::ForcePush, "origin/x", None),
            ev(EventKind::NewBranch, "origin/y", None),
            ev(EventKind::DeletedBranch, "origin/z", None),
            ev(EventKind::DeletedTag, "v0", None),
        ];
        let (_, body) = summarize("r", &events);
        assert_eq!(
            body,
            "force push on origin/x, new branch origin/y, deleted branch origin/z, deleted tag v0"
        );
    }

    #[test]
    fn summarize_truncates_after_4() {
        let events: Vec<_> = (0..6)
            .map(|i| ev(EventKind::NewBranch, &format!("origin/b{i}"), None))
            .collect();
        let (_, en) = summarize("r", &events);
        assert_eq!(
            en,
            "new branch origin/b0, new branch origin/b1, new branch origin/b2, new branch origin/b3, +2 more"
        );
    }

    #[tokio::test]
    async fn to_events_detects_force_push() {
        let f = Fixture::new();
        let t = Duration::from_secs(20);
        let s0 = current_refs(&f.clone, t).await.unwrap();
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "2", "second");
        git(&other, &["push", "-q", "origin", "main"]);
        git(&other, &["tag", "v1"]);
        git(&other, &["push", "-q", "origin", "v1"]);
        git(&other, &["checkout", "-q", "-b", "feature"]);
        git(&other, &["push", "-q", "origin", "feature"]);

        fetch(&f.clone, t).await.unwrap();
        let s1 = current_refs(&f.clone, t).await.unwrap();
        let events = to_events(&f.clone, &diff_refs(&s0, &s1), 100).await;
        let commits = events
            .iter()
            .find(|e| e.kind == EventKind::NewCommits)
            .unwrap();
        assert_eq!(commits.ref_name, "origin/main");
        assert_eq!(commits.count, Some(1));
        assert_eq!(commits.at, 100);
        let new_sha = git(&other, &["rev-parse", "main"]);
        assert_eq!(commits.sha.as_deref(), Some(new_sha.trim()));
        assert!(commits.base_sha.is_some());
        assert!(events
            .iter()
            .any(|e| e.kind == EventKind::NewTag && e.ref_name == "v1"));
        assert!(events
            .iter()
            .any(|e| e.kind == EventKind::NewBranch && e.ref_name == "origin/feature"));
        assert!(!events.iter().any(|e| e.ref_name.ends_with("HEAD")));

        // Rewrite remote main: drop last commit and add a different one.
        git(&other, &["checkout", "-q", "main"]);
        git(&other, &["reset", "-q", "--hard", "HEAD~1"]);
        commit_file(&other, "c.txt", "3", "rewritten");
        git(&other, &["push", "-q", "--force", "origin", "main"]);
        git(&other, &["push", "-q", "origin", "--delete", "feature"]);
        git(&other, &["tag", "-f", "v1"]);
        git(&other, &["push", "-q", "--force", "origin", "v1"]);
        fetch(&f.clone, t).await.unwrap();
        let s2 = current_refs(&f.clone, t).await.unwrap();
        let events = to_events(&f.clone, &diff_refs(&s1, &s2), 200).await;
        assert!(events
            .iter()
            .any(|e| e.kind == EventKind::ForcePush && e.ref_name == "origin/main"));
        assert!(events
            .iter()
            .any(|e| e.kind == EventKind::DeletedBranch && e.ref_name == "origin/feature"));
        assert!(events
            .iter()
            .any(|e| e.kind == EventKind::MovedTag && e.ref_name == "v1"));
    }
}
