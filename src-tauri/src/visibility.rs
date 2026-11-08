//! Tells private GitHub repositories from public ones without a token: a public
//! repository answers an anonymous `git ls-remote`, a private one asks to log in.

use crate::model::{PersistedState, RepoStatus};
use std::future::Future;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const CHECK_TIMEOUT: Duration = Duration::from_secs(15);
const RECHECK_AFTER_SECS: i64 = 86_400;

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

/// Web page of a github.com remote, `None` for any other remote.
pub fn github_web_url(remote: &str) -> Option<String> {
    let (host, path) = split_remote(remote)?;
    if !is_github_host(host) {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    (is_name_part(owner) && is_name_part(repo))
        .then(|| format!("https://github.com/{owner}/{repo}"))
}

fn github_https_url(remote: &str) -> Option<String> {
    github_web_url(remote).map(|url| format!("{url}.git"))
}

/// `Some(true)` private, `Some(false)` public, `None` when the check says nothing.
fn classify(ok: bool, stderr: &str) -> Option<bool> {
    if ok {
        return Some(false);
    }
    stderr.contains("could not read Username").then_some(true)
}

/// Anonymous on purpose: no user config (a `url.insteadOf` would switch to SSH),
/// no credential helper and no prompt. Read-only, and runs outside any repo.
async fn check_anonymously(url: String) -> Option<bool> {
    let mut command = Command::new("git");
    command
        .args(["-c", "credential.helper=", "ls-remote", "--heads", &url])
        .current_dir("/")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("LC_ALL", "C")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(CHECK_TIMEOUT, command.output())
        .await
        .ok()?
        .ok()?;
    classify(
        output.status.success(),
        &String::from_utf8_lossy(&output.stderr),
    )
}

fn is_due(checked_at: Option<i64>, now: i64) -> bool {
    checked_at.is_none_or(|at| now - at >= RECHECK_AFTER_SECS)
}

/// Checks each repository at most once a day. Only after a successful fetch:
/// an anonymous refusal looks the same for a private and a missing repository.
/// The first check without an answer ends the pass, as the network is likely down.
async fn refresh_with<F, Fut>(
    check: F,
    repos: &mut [RepoStatus],
    state: &mut PersistedState,
    now: i64,
) where
    F: Fn(String) -> Fut,
    Fut: Future<Output = Option<bool>>,
{
    for repo in repos.iter_mut() {
        let url = repo.remote_url.as_deref().and_then(github_https_url);
        let (Some(url), Some(entry)) = (url, state.repos.get_mut(&repo.path)) else {
            continue;
        };
        if repo.error.is_none() && is_due(entry.visibility_checked_at, now) {
            let Some(is_private) = check(url).await else {
                break;
            };
            entry.is_private = Some(is_private);
            entry.visibility_checked_at = Some(now);
        }
    }
    for repo in repos.iter_mut() {
        repo.is_private = state
            .repos
            .get(&repo.path)
            .is_some_and(|entry| entry.is_private == Some(true));
    }
}

pub async fn refresh(repos: &mut [RepoStatus], state: &mut PersistedState, now: i64) {
    refresh_with(check_anonymously, repos, state, now).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{AccessError, AccessErrorKind, PersistedRepo};
    use std::sync::Mutex;

    #[test]
    fn builds_the_public_address_of_github_remotes_only() {
        let expected = Some("https://github.com/acme/app.git".to_string());
        for url in [
            "git@github.com:acme/app.git",
            "https://github.com/acme/app",
            "ssh://git@ssh.github.com:443/acme/app.git",
            "git@github.com-work:acme/app.git",
        ] {
            assert_eq!(github_https_url(url), expected, "{url}");
        }
        for url in [
            "git@git.example.com:acme/app.git",
            "/Users/dev/github.com/acme/app.git",
            "file:///github.com/acme/app.git",
            "https://github.com/acme",
            "https://github.com/acme/a/b",
            "https://github.com/acme/a b",
        ] {
            assert_eq!(github_https_url(url), None, "{url}");
        }
    }

    #[test]
    fn classifies_the_anonymous_answer() {
        let refused =
            "fatal: could not read Username for 'https://github.com': terminal prompts disabled";
        assert_eq!(classify(true, ""), Some(false));
        assert_eq!(classify(false, refused), Some(true));
        let offline = "fatal: unable to access 'x': Could not resolve host: github.com";
        assert_eq!(classify(false, offline), None);
    }

    fn fixture(urls: &[&str]) -> (Vec<RepoStatus>, PersistedState) {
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
                    is_private: false,
                    web_url: None,
                    ssh_key: None,
                }
            })
            .collect();
        (repos, state)
    }

    const GITHUB: &str = "git@github.com:a/b.git";

    #[tokio::test]
    async fn marks_a_private_repository_and_checks_it_once_a_day() {
        let (mut repos, mut state) = fixture(&[GITHUB]);
        let calls = Mutex::new(0);
        let check = |_: String| {
            *calls.lock().unwrap() += 1;
            async { Some(true) }
        };
        refresh_with(&check, &mut repos, &mut state, 1000).await;
        assert!(repos[0].is_private);
        refresh_with(
            &check,
            &mut repos,
            &mut state,
            1000 + RECHECK_AFTER_SECS - 1,
        )
        .await;
        assert_eq!(*calls.lock().unwrap(), 1);
        refresh_with(&check, &mut repos, &mut state, 1000 + RECHECK_AFTER_SECS).await;
        assert_eq!(*calls.lock().unwrap(), 2);
    }

    #[tokio::test]
    async fn ignores_other_hosts_and_repositories_that_failed_to_fetch() {
        let (mut repos, mut state) = fixture(&["git@git.example.com:a/b.git", GITHUB]);
        repos[1].error = Some(AccessError {
            kind: AccessErrorKind::Other,
            message: String::new(),
            host: None,
        });
        let calls = Mutex::new(0);
        let check = |_: String| {
            *calls.lock().unwrap() += 1;
            async { Some(true) }
        };
        refresh_with(&check, &mut repos, &mut state, 1).await;
        assert_eq!(*calls.lock().unwrap(), 0);
        assert!(!repos[0].is_private && !repos[1].is_private);
    }

    #[tokio::test]
    async fn no_answer_ends_the_pass_and_keeps_the_previous_result() {
        let (mut repos, mut state) = fixture(&[GITHUB, GITHUB]);
        state.repos.get_mut("/r0").unwrap().is_private = Some(true);
        let calls = Mutex::new(0);
        let check = |_: String| {
            *calls.lock().unwrap() += 1;
            async { None }
        };
        refresh_with(&check, &mut repos, &mut state, 1).await;
        assert_eq!(*calls.lock().unwrap(), 1);
        assert!(repos[0].is_private);
        assert_eq!(state.repos["/r0"].visibility_checked_at, None);
    }
}
