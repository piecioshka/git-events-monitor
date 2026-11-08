//! GitHub pages of events. Only events with a page of their own get a link.

use crate::model::{EventKind, RepoEvent};

/// Keeps `/` (branch names contain it) and encodes what would break the address.
fn encode_path(path: &str) -> String {
    let mut encoded = String::new();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn commits_url(web_url: &str, event: &RepoEvent) -> Option<String> {
    let sha = event.sha.as_deref()?;
    let base = event.base_sha.as_deref();
    let is_range = event.kind == EventKind::NewCommits && event.count.is_some_and(|n| n > 1);
    Some(match base.filter(|_| is_range) {
        Some(base) => format!("{web_url}/compare/{base}...{sha}"),
        None => format!("{web_url}/commit/{sha}"),
    })
}

/// One commit opens its page, several the comparison of the whole range.
pub fn event_url(web_url: &str, event: &RepoEvent) -> Option<String> {
    match event.kind {
        EventKind::NewCommits | EventKind::ForcePush => commits_url(web_url, event),
        EventKind::NewBranch => {
            let (_remote, branch) = event.ref_name.split_once('/')?;
            Some(format!("{web_url}/tree/{}", encode_path(branch)))
        }
        EventKind::NewTag | EventKind::MovedTag => Some(format!(
            "{web_url}/releases/tag/{}",
            encode_path(&event.ref_name)
        )),
        EventKind::DeletedBranch | EventKind::DeletedTag => None,
    }
}

fn importance(event: &RepoEvent) -> u8 {
    match event.kind {
        EventKind::NewCommits | EventKind::ForcePush => 0,
        EventKind::NewTag | EventKind::MovedTag => 1,
        EventKind::NewBranch => 2,
        EventKind::DeletedBranch | EventKind::DeletedTag => 3,
    }
}

/// A notification sums up several events and opens one page: the most
/// important event with a link, or the repository when none has one.
pub fn notification_url(web_url: &str, events: &[RepoEvent]) -> String {
    events
        .iter()
        .filter(|event| event.url.is_some())
        .min_by_key(|event| importance(event))
        .and_then(|event| event.url.clone())
        .unwrap_or_else(|| web_url.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEB: &str = "https://github.com/a/b";

    fn event(kind: EventKind, ref_name: &str, count: Option<u32>) -> RepoEvent {
        RepoEvent {
            kind,
            ref_name: ref_name.into(),
            count,
            at: 0,
            sha: Some("new".into()),
            base_sha: Some("old".into()),
            url: None,
        }
    }

    fn url(kind: EventKind, ref_name: &str, count: Option<u32>) -> Option<String> {
        event_url(WEB, &event(kind, ref_name, count))
    }

    #[test]
    fn commits_open_the_commit_or_the_whole_range() {
        let commit = Some(format!("{WEB}/commit/new"));
        assert_eq!(url(EventKind::NewCommits, "origin/main", Some(1)), commit);
        assert_eq!(url(EventKind::NewCommits, "origin/main", None), commit);
        assert_eq!(url(EventKind::ForcePush, "origin/main", None), commit);
        assert_eq!(
            url(EventKind::NewCommits, "origin/main", Some(3)),
            Some(format!("{WEB}/compare/old...new"))
        );
    }

    #[test]
    fn branches_and_tags_open_their_pages() {
        assert_eq!(
            url(EventKind::NewBranch, "origin/feature/a b", None),
            Some(format!("{WEB}/tree/feature/a%20b"))
        );
        assert_eq!(
            url(EventKind::NewTag, "v1.2", None),
            Some(format!("{WEB}/releases/tag/v1.2"))
        );
        assert_eq!(
            url(EventKind::MovedTag, "v#1", None),
            Some(format!("{WEB}/releases/tag/v%231"))
        );
    }

    #[test]
    fn deleted_refs_have_no_page() {
        assert_eq!(url(EventKind::DeletedBranch, "origin/x", None), None);
        assert_eq!(url(EventKind::DeletedTag, "v1", None), None);
    }

    fn linked(kind: EventKind, page: Option<&str>) -> RepoEvent {
        RepoEvent {
            url: page.map(str::to_string),
            ..event(kind, "x", None)
        }
    }

    #[test]
    fn a_notification_opens_the_most_important_event() {
        let events = [
            linked(EventKind::DeletedBranch, None),
            linked(EventKind::NewBranch, Some("branch")),
            linked(EventKind::NewTag, Some("tag")),
            linked(EventKind::NewCommits, Some("commit")),
        ];
        assert_eq!(notification_url(WEB, &events), "commit");
        assert_eq!(notification_url(WEB, &events[..3]), "tag");
    }

    #[test]
    fn a_notification_without_any_link_opens_the_repository() {
        let events = [linked(EventKind::DeletedBranch, None)];
        assert_eq!(notification_url(WEB, &events), WEB);
    }
}
