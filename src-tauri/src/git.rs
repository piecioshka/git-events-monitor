use crate::errors::classify;
use crate::model::{AccessError, CommitInfo, LocalHead, RefMap};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const SSH_BASE: &str =
    "ssh -o BatchMode=yes -o ConnectTimeout=10 -o ServerAliveInterval=15 -o ServerAliveCountMax=2";

/// Directory for the shared SSH connection sockets of user `uid`. It lives
/// in `/tmp` because a Unix socket path must stay under 104 bytes.
pub fn control_dir_for(uid: u32) -> PathBuf {
    PathBuf::from(format!("/tmp/git-events-monitor-{uid}"))
}

/// `GIT_SSH_COMMAND`: non-interactive ssh; with a control dir also one shared
/// connection per host (`ControlMaster`), kept for 60 s. The socket is named
/// after the alias: `%C` hashes the resolved `HostName`, so two aliases of
/// github.com would share the login, and the account, of whichever came first.
pub fn ssh_command(control_dir: Option<&Path>) -> String {
    match control_dir {
        Some(dir) => format!(
            "{SSH_BASE} -o ControlMaster=auto -o ControlPersist=60 -o ControlPath={}/%n-%r-%p",
            dir.display()
        ),
        None => SSH_BASE.to_string(),
    }
}

/// Creates `dir` with mode 0700, or accepts an existing one only when it is
/// a real directory owned by `uid` and closed to others.
pub fn prepare_control_dir(dir: &Path, uid: u32) -> bool {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    match std::fs::DirBuilder::new().mode(0o700).create(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return false,
    }
    match std::fs::symlink_metadata(dir) {
        Ok(meta) => meta.is_dir() && meta.uid() == uid && meta.mode() & 0o077 == 0,
        Err(_) => false,
    }
}

/// Uid of the current user, read from the owner of `$HOME` (std only).
fn current_uid() -> Option<u32> {
    use std::os::unix::fs::MetadataExt;
    let home = std::env::var_os("HOME")?;
    std::fs::metadata(home).ok().map(|meta| meta.uid())
}

/// `GIT_SSH_COMMAND` for this process. The socket dir is checked before every
/// git call (one `mkdir` + `lstat`), so a dir removed from `/tmp` comes back;
/// when it is unsafe or cannot be made, ssh runs without sharing.
fn git_ssh_command() -> String {
    let dir = current_uid().and_then(|uid| {
        let dir = control_dir_for(uid);
        prepare_control_dir(&dir, uid).then_some(dir)
    });
    ssh_command(dir.as_deref())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOutput {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

/// Runs git in `repo` with non-interactive env; kills the process on timeout.
pub async fn run_git(repo: &Path, args: &[&str], timeout: Duration) -> GitOutput {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_SSH_COMMAND", git_ssh_command())
        .env("GCM_INTERACTIVE", "never")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    match tokio::time::timeout(timeout, cmd.output()).await {
        Ok(Ok(out)) => GitOutput {
            ok: out.status.success(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
            timed_out: false,
        },
        Ok(Err(e)) => GitOutput {
            ok: false,
            stdout: String::new(),
            stderr: e.to_string(),
            timed_out: false,
        },
        Err(_) => GitOutput {
            ok: false,
            stdout: String::new(),
            stderr: String::new(),
            timed_out: true,
        },
    }
}

const QUERY_TIMEOUT: Duration = Duration::from_secs(15);

async fn query(repo: &Path, args: &[&str]) -> Option<String> {
    let out = run_git(repo, args, QUERY_TIMEOUT).await;
    if out.ok {
        Some(out.stdout)
    } else {
        None
    }
}

/// Snapshot of remote-tracking branches (symbolic `*/HEAD` refs skipped).
pub async fn snapshot_refs(repo: &Path) -> Result<RefMap, AccessError> {
    let mut map = RefMap::new();
    let out = run_git(
        repo,
        &[
            "for-each-ref",
            "--format=%(refname)%09%(objectname)",
            "refs/remotes",
        ],
        QUERY_TIMEOUT,
    )
    .await;
    if !out.ok {
        return Err(classify(&out.stderr, out.timed_out));
    }
    let out = out.stdout;
    for line in out.lines() {
        let Some((name, sha)) = line.split_once('\t') else {
            continue;
        };
        if name.ends_with("/HEAD") {
            continue;
        }
        map.insert(name.to_string(), sha.to_string());
    }
    Ok(map)
}

pub async fn fetch(repo: &Path, timeout: Duration) -> Result<(), AccessError> {
    let out = run_git(repo, &["fetch", "--all", "--prune", "--no-tags"], timeout).await;
    if out.ok {
        Ok(())
    } else {
        Err(classify(&out.stderr, out.timed_out))
    }
}

/// Remote tags read without writing anything locally:
/// `refs/remote-tags/<remote>/<tag>` -> sha.
pub async fn remote_tags(repo: &Path, timeout: Duration) -> Result<RefMap, AccessError> {
    let mut map = RefMap::new();
    let listed = run_git(repo, &["remote"], QUERY_TIMEOUT).await;
    if !listed.ok {
        return Err(classify(&listed.stderr, listed.timed_out));
    }
    for remote in listed
        .stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
    {
        let out = run_git(repo, &["ls-remote", "--tags", "--refs", remote], timeout).await;
        if !out.ok {
            return Err(classify(&out.stderr, out.timed_out));
        }
        for line in out.stdout.lines() {
            let Some((sha, name)) = line.split_once('\t') else {
                continue;
            };
            if let Some(tag) = name.strip_prefix("refs/tags/") {
                map.insert(format!("refs/remote-tags/{remote}/{tag}"), sha.to_string());
            }
        }
    }
    Ok(map)
}

/// Remote-tracking branches plus remote tags.
pub async fn current_refs(repo: &Path, timeout: Duration) -> Result<RefMap, AccessError> {
    let mut refs = snapshot_refs(repo).await?;
    refs.extend(remote_tags(repo, timeout).await?);
    Ok(refs)
}

pub async fn remote_url(repo: &Path) -> Option<String> {
    let remotes = query(repo, &["remote"]).await?;
    let name = remotes.lines().map(str::trim).find(|l| !l.is_empty())?;
    let url = query(repo, &["remote", "get-url", name]).await?;
    let url = url.trim();
    if url.is_empty() {
        None
    } else {
        Some(url.to_string())
    }
}

pub async fn latest_remote_commit(repo: &Path) -> Option<CommitInfo> {
    let out = query(
        repo,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--format=%(refname:short)%09%(objectname:short)%09%(authorname)%09%(subject)%09%(committerdate:unix)",
            "refs/remotes",
        ],
    )
    .await?;
    for line in out.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 5 {
            continue;
        }
        let branch = parts[0];
        if branch.ends_with("/HEAD") || !branch.contains('/') {
            continue;
        }
        let Ok(timestamp) = parts[parts.len() - 1].trim().parse::<i64>() else {
            continue;
        };
        return Some(CommitInfo {
            sha: parts[1].to_string(),
            branch: branch.to_string(),
            author: parts[2].to_string(),
            subject: parts[3..parts.len() - 1].join("\t"),
            timestamp,
        });
    }
    None
}

/// None for a repository without commits.
pub async fn local_head(repo: &Path) -> Option<LocalHead> {
    query(repo, &["rev-parse", "--verify", "-q", "HEAD"]).await?;
    let branch = query(repo, &["symbolic-ref", "--short", "-q", "HEAD"])
        .await
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let upstream = if branch.is_some() {
        query(repo, &["rev-parse", "--abbrev-ref", "@{upstream}"])
            .await
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    let (ahead, behind) = if upstream.is_some() {
        query(
            repo,
            &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
        )
        .await
        .and_then(|s| {
            let mut it = s.split_whitespace();
            let a = it.next()?.parse().ok()?;
            let b = it.next()?.parse().ok()?;
            Some((a, b))
        })
        .unwrap_or((0, 0))
    } else {
        (0, 0)
    };
    Some(LocalHead {
        detached: branch.is_none(),
        branch,
        upstream,
        ahead,
        behind,
    })
}

const PULL_TIMEOUT: Duration = Duration::from_secs(60);

/// Fast-forwards the current branch, on request only. Never creates a merge or
/// a rebase, never stashes and never writes local tags; anything else fails and
/// leaves the repository as it was. The error is what git printed.
pub async fn pull(repo: &Path) -> Result<(), String> {
    let args = [
        "pull",
        "--ff-only",
        "--no-rebase",
        "--no-tags",
        "--no-autostash",
    ];
    let out = run_git(repo, &args, PULL_TIMEOUT).await;
    if out.ok {
        Ok(())
    } else if out.timed_out {
        Err("git pull timed out".into())
    } else {
        Err(out.stderr.trim().to_string())
    }
}

/// Long enough for a pre-push hook that runs the project's checks.
const PUSH_TIMEOUT: Duration = Duration::from_secs(300);

/// Pushes the current branch to its upstream, on request only. Never forces and
/// never sends tags; a rejected push leaves everything as it was.
pub async fn push(repo: &Path) -> Result<(), String> {
    let out = run_git(repo, &["push", "--no-follow-tags"], PUSH_TIMEOUT).await;
    if out.ok {
        Ok(())
    } else if out.timed_out {
        Err("git push timed out".into())
    } else {
        Err(out.stderr.trim().to_string())
    }
}

/// Sha of a remote-tracking branch such as `origin/main`.
pub async fn remote_branch_sha(repo: &Path, upstream: &str) -> Option<String> {
    let name = format!("refs/remotes/{upstream}");
    let out = query(repo, &["rev-parse", "--verify", "-q", &name]).await?;
    Some(out.trim().to_string())
}

/// Commits on any local branch that no remote-tracking branch contains.
pub async fn unpushed_commits(repo: &Path) -> u32 {
    query(
        repo,
        &["rev-list", "--count", "--branches", "--not", "--remotes"],
    )
    .await
    .and_then(|s| s.trim().parse().ok())
    .unwrap_or(0)
}

/// Untracked files that are not ignored. `ls-files` never writes to the index.
pub async fn untracked_files(repo: &Path) -> u32 {
    query(repo, &["ls-files", "--others", "--exclude-standard", "-z"])
        .await
        .map_or(0, |s| s.matches('\0').count() as u32)
}

pub async fn count_commits(repo: &Path, old: &str, new: &str) -> Option<u32> {
    let range = format!("{old}..{new}");
    query(repo, &["rev-list", "--count", &range])
        .await?
        .trim()
        .parse()
        .ok()
}

/// `Some(false)` when `old` is not an ancestor (exit 1, no stderr); `None` on git error or timeout.
pub async fn is_ancestor(repo: &Path, old: &str, new: &str) -> Option<bool> {
    let out = run_git(
        repo,
        &["merge-base", "--is-ancestor", old, new],
        QUERY_TIMEOUT,
    )
    .await;
    if out.ok {
        Some(true)
    } else if !out.timed_out && out.stderr.trim().is_empty() {
        Some(false)
    } else {
        None
    }
}

#[cfg(test)]
pub mod test_support {
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use tempfile::TempDir;

    /// Runs git synchronously with a hermetic config; panics on failure.
    pub fn git(dir: &Path, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@t"])
            .args([
                "-c",
                "commit.gpgsign=false",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .expect("git runs");
        assert!(
            out.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    pub fn commit_file(repo: &Path, file: &str, content: &str, message: &str) {
        std::fs::write(repo.join(file), content).unwrap();
        git(repo, &["add", file]);
        git(repo, &["commit", "-q", "-m", message]);
    }

    pub struct Fixture {
        pub tmp: TempDir,
        pub bare: PathBuf,
        /// Clone with one initial commit pushed to `main`, `origin/HEAD` set.
        pub clone: PathBuf,
    }

    impl Fixture {
        pub fn new() -> Self {
            let tmp = TempDir::new().unwrap();
            let bare = tmp.path().join("remote.git");
            std::fs::create_dir(&bare).unwrap();
            git(&bare, &["init", "-q", "--bare", "--initial-branch=main"]);
            let clone = tmp.path().join("clone");
            git(
                tmp.path(),
                &["clone", "-q", bare.to_str().unwrap(), "clone"],
            );
            commit_file(&clone, "a.txt", "one", "initial");
            git(&clone, &["push", "-q", "-u", "origin", "main"]);
            git(&clone, &["remote", "set-head", "origin", "main"]);
            Fixture { tmp, bare, clone }
        }

        /// Another clone of the bare remote (for pushing new commits).
        pub fn second_clone(&self, name: &str) -> PathBuf {
            git(
                self.tmp.path(),
                &["clone", "-q", self.bare.to_str().unwrap(), name],
            );
            self.tmp.path().join(name)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;
    use crate::model::AccessErrorKind;

    const T: Duration = Duration::from_secs(20);

    /// A long alias, `-git-22`, and the 17-char temporary suffix ssh adds
    /// while it binds the socket.
    const SOCKET_NAME_LEN: usize = 1 + 40 + 7 + 17;

    #[test]
    fn ssh_command_shares_one_connection_per_host() {
        let dir = control_dir_for(501);
        assert_eq!(dir, PathBuf::from("/tmp/git-events-monitor-501"));
        let cmd = ssh_command(Some(&dir));
        assert!(cmd.starts_with("ssh -o BatchMode=yes -o ConnectTimeout=10"));
        assert!(cmd.contains("-o ServerAliveInterval=15 -o ServerAliveCountMax=2"));
        assert!(cmd.contains("-o ControlMaster=auto -o ControlPersist=60"));
        assert!(cmd.ends_with("-o ControlPath=/tmp/git-events-monitor-501/%n-%r-%p"));
    }

    #[test]
    fn control_socket_path_fits_a_unix_socket() {
        let dir = control_dir_for(u32::MAX);
        assert!(dir.as_os_str().len() + SOCKET_NAME_LEN < 104);
    }

    #[test]
    fn ssh_command_without_control_dir_keeps_base_options() {
        let cmd = ssh_command(None);
        assert_eq!(cmd, SSH_BASE);
        assert!(!cmd.contains("Control"));
    }

    #[test]
    fn prepare_control_dir_creates_private_dir_and_rejects_open_ones() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let tmp = tempfile::TempDir::new().unwrap();
        let uid = std::fs::metadata(tmp.path()).unwrap().uid();
        let dir = tmp.path().join("sockets");
        assert!(prepare_control_dir(&dir, uid));
        let meta = std::fs::metadata(&dir).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o700);
        assert!(prepare_control_dir(&dir, uid));
        assert!(!prepare_control_dir(&dir, uid.wrapping_add(1)));
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!prepare_control_dir(&dir, uid));
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(tmp.path().join("elsewhere"), &link).unwrap();
        std::fs::create_dir(tmp.path().join("elsewhere")).unwrap();
        assert!(!prepare_control_dir(&link, uid));
    }

    #[tokio::test]
    async fn snapshot_skips_origin_head() {
        let f = Fixture::new();
        let refs = snapshot_refs(&f.clone).await.unwrap();
        assert!(refs.contains_key("refs/remotes/origin/main"));
        assert!(!refs.keys().any(|k| k.ends_with("/HEAD")));
    }

    #[tokio::test]
    async fn fetch_picks_up_new_commit() {
        let f = Fixture::new();
        let before = snapshot_refs(&f.clone).await.unwrap();
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "two", "second");
        git(&other, &["push", "-q", "origin", "main"]);
        fetch(&f.clone, T).await.unwrap();
        let after = snapshot_refs(&f.clone).await.unwrap();
        assert_ne!(before, after);
    }

    #[tokio::test]
    async fn fetch_from_missing_local_path_is_other_kind() {
        let f = Fixture::new();
        git(
            &f.clone,
            &["remote", "set-url", "origin", "/nonexistent/repo.git"],
        );
        let err = fetch(&f.clone, T).await.unwrap_err();
        assert_eq!(err.kind, AccessErrorKind::Other);
    }

    #[tokio::test]
    async fn current_refs_has_remote_tags_but_not_local_ones() {
        let f = Fixture::new();
        git(&f.clone, &["tag", "local-only"]);
        let other = f.second_clone("other");
        git(&other, &["tag", "v1"]);
        git(&other, &["push", "-q", "origin", "v1"]);
        fetch(&f.clone, T).await.unwrap();
        let refs = current_refs(&f.clone, T).await.unwrap();
        assert!(refs.contains_key("refs/remote-tags/origin/v1"));
        assert!(refs.contains_key("refs/remotes/origin/main"));
        assert!(!refs.keys().any(|k| k.contains("local-only")));
        assert!(!refs.keys().any(|k| k.starts_with("refs/tags/")));
    }

    #[tokio::test]
    async fn fetch_never_writes_local_tags() {
        let f = Fixture::new();
        let tags_before = git(&f.clone, &["for-each-ref", "refs/tags"]);
        let other = f.second_clone("other");
        commit_file(&other, "t.txt", "t", "tagged");
        git(&other, &["tag", "v9"]);
        git(&other, &["push", "-q", "origin", "main", "v9"]);
        fetch(&f.clone, T).await.unwrap();
        assert_eq!(git(&f.clone, &["for-each-ref", "refs/tags"]), tags_before);
        git(&f.clone, &["config", "remote.origin.tagOpt", "--tags"]);
        fetch(&f.clone, T).await.unwrap();
        assert_eq!(git(&f.clone, &["for-each-ref", "refs/tags"]), tags_before);
    }

    #[tokio::test]
    async fn ref_reads_fail_outside_a_repository() {
        let tmp = tempfile::TempDir::new().unwrap();
        assert!(snapshot_refs(tmp.path()).await.is_err());
        assert!(remote_tags(tmp.path(), T).await.is_err());
        assert!(current_refs(tmp.path(), T).await.is_err());
    }

    #[tokio::test]
    async fn moved_remote_tag_does_not_break_fetch() {
        let f = Fixture::new();
        let other = f.second_clone("other");
        git(&other, &["tag", "v1"]);
        git(&other, &["push", "-q", "origin", "v1"]);
        fetch(&f.clone, T).await.unwrap();
        let before = current_refs(&f.clone, T).await.unwrap()["refs/remote-tags/origin/v1"].clone();
        commit_file(&other, "m.txt", "m", "moved");
        git(&other, &["tag", "-f", "v1"]);
        git(&other, &["push", "-q", "--force", "origin", "v1"]);
        fetch(&f.clone, T).await.unwrap();
        let after = current_refs(&f.clone, T).await.unwrap()["refs/remote-tags/origin/v1"].clone();
        assert_ne!(before, after);
    }

    #[tokio::test]
    async fn latest_remote_commit_reports_branch_author_subject() {
        let f = Fixture::new();
        let info = latest_remote_commit(&f.clone).await.unwrap();
        assert_eq!(info.branch, "origin/main");
        assert_eq!(info.author, "t");
        assert_eq!(info.subject, "initial");
        assert!(info.timestamp > 0);
        assert!(!info.sha.is_empty());
    }

    #[tokio::test]
    async fn counts_unpushed_commits_on_every_branch_and_untracked_files() {
        let f = Fixture::new();
        assert_eq!(unpushed_commits(&f.clone).await, 0);
        assert_eq!(untracked_files(&f.clone).await, 0);

        git(&f.clone, &["checkout", "-q", "-b", "local-only"]);
        commit_file(&f.clone, "n.txt", "1", "not pushed");
        git(&f.clone, &["checkout", "-q", "main"]);
        assert_eq!(unpushed_commits(&f.clone).await, 1);

        std::fs::write(f.clone.join(".gitignore"), "ignored.txt\n").unwrap();
        std::fs::write(f.clone.join("ignored.txt"), "x").unwrap();
        std::fs::write(f.clone.join("new file.txt"), "x").unwrap();
        assert_eq!(untracked_files(&f.clone).await, 2);
    }

    #[tokio::test]
    async fn push_sends_the_branch_and_updates_its_remote_tracking_ref() {
        let f = Fixture::new();
        commit_file(&f.clone, "b.txt", "2", "local");
        git(&f.clone, &["tag", "local-tag"]);
        let head = git(&f.clone, &["rev-parse", "HEAD"]);

        push(&f.clone).await.unwrap();
        assert_eq!(git(&f.bare, &["rev-parse", "main"]), head);
        assert_eq!(git(&f.bare, &["tag", "--list"]).trim(), "");
        assert_eq!(
            remote_branch_sha(&f.clone, "origin/main").await.as_deref(),
            Some(head.trim())
        );
    }

    #[tokio::test]
    async fn push_is_refused_when_the_remote_has_other_commits() {
        let f = Fixture::new();
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "2", "remote");
        git(&other, &["push", "-q", "origin", "main"]);
        commit_file(&f.clone, "c.txt", "3", "local");
        let remote = git(&f.bare, &["rev-parse", "main"]);

        assert!(push(&f.clone).await.is_err());
        assert_eq!(git(&f.bare, &["rev-parse", "main"]), remote);
    }

    #[tokio::test]
    async fn pull_fast_forwards_without_writing_tags() {
        let f = Fixture::new();
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "2", "second");
        git(&other, &["tag", "v1"]);
        git(&other, &["push", "-q", "origin", "main", "v1"]);
        let remote = git(&other, &["rev-parse", "HEAD"]);

        pull(&f.clone).await.unwrap();
        assert_eq!(git(&f.clone, &["rev-parse", "HEAD"]), remote);
        assert_eq!(git(&f.clone, &["tag", "--list"]).trim(), "");
    }

    #[tokio::test]
    async fn pull_refuses_diverged_history_and_keeps_head() {
        let f = Fixture::new();
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "2", "remote");
        git(&other, &["push", "-q", "origin", "main"]);
        commit_file(&f.clone, "c.txt", "3", "local");
        let before = git(&f.clone, &["rev-parse", "HEAD"]);

        let error = pull(&f.clone).await.unwrap_err();
        assert!(!error.is_empty());
        assert_eq!(git(&f.clone, &["rev-parse", "HEAD"]), before);
    }

    #[tokio::test]
    async fn local_head_ahead_behind() {
        let f = Fixture::new();
        commit_file(&f.clone, "local.txt", "l", "local one");
        let other = f.second_clone("other");
        commit_file(&other, "b.txt", "2", "r1");
        commit_file(&other, "c.txt", "3", "r2");
        git(&other, &["push", "-q", "origin", "main"]);
        fetch(&f.clone, T).await.unwrap();
        let head = local_head(&f.clone).await.unwrap();
        assert_eq!(head.branch.as_deref(), Some("main"));
        assert!(!head.detached);
        assert_eq!(head.upstream.as_deref(), Some("origin/main"));
        assert_eq!((head.ahead, head.behind), (1, 2));
    }

    #[tokio::test]
    async fn empty_repo_has_no_head_and_no_remote() {
        let tmp = tempfile::TempDir::new().unwrap();
        git(tmp.path(), &["init", "-q"]);
        assert!(local_head(tmp.path()).await.is_none());
        assert!(remote_url(tmp.path()).await.is_none());
        assert!(snapshot_refs(tmp.path()).await.unwrap().is_empty());
        assert!(latest_remote_commit(tmp.path()).await.is_none());
    }

    #[tokio::test]
    async fn remote_url_returns_first_remote() {
        let f = Fixture::new();
        let url = remote_url(&f.clone).await.unwrap();
        assert!(url.ends_with("remote.git"));
    }

    #[tokio::test]
    async fn fetch_never_touches_worktree() {
        let f = Fixture::new();
        let head_before = git(&f.clone, &["rev-parse", "HEAD"]);
        let other = f.second_clone("other");
        commit_file(&other, "a.txt", "changed", "edit a");
        git(&other, &["push", "-q", "origin", "main"]);
        fetch(&f.clone, T).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(f.clone.join("a.txt")).unwrap(),
            "one"
        );
        assert_eq!(git(&f.clone, &["rev-parse", "HEAD"]), head_before);
    }

    #[tokio::test]
    async fn count_and_ancestor() {
        let f = Fixture::new();
        let old = git(&f.clone, &["rev-parse", "HEAD"]).trim().to_string();
        commit_file(&f.clone, "x.txt", "x", "x");
        commit_file(&f.clone, "y.txt", "y", "y");
        let new = git(&f.clone, &["rev-parse", "HEAD"]).trim().to_string();
        assert_eq!(count_commits(&f.clone, &old, &new).await, Some(2));
        assert_eq!(is_ancestor(&f.clone, &old, &new).await, Some(true));
        assert_eq!(is_ancestor(&f.clone, &new, &old).await, Some(false));
        let bogus = "0123456789012345678901234567890123456789";
        assert_eq!(is_ancestor(&f.clone, bogus, &new).await, None);
    }

    #[tokio::test]
    async fn run_git_times_out() {
        let tmp = tempfile::TempDir::new().unwrap();
        let out = run_git(
            tmp.path(),
            &["-c", "alias.slp=!sleep 5", "slp"],
            Duration::from_millis(200),
        )
        .await;
        assert!(out.timed_out);
        assert!(!out.ok);
    }
}
