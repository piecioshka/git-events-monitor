//! Read-only report of the SSH keys git uses for each SSH remote host.
//!
//! Runs only `ssh -G` (prints the resolved config, never connects),
//! `ssh-add -l` (lists agent fingerprints) and `ssh-keygen -lf` on public key
//! files. Private key files are only checked for existence, never read.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;

const COMMAND_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentKey {
    pub bits: Option<u32>,
    pub fingerprint: String,
    pub comment: String,
    pub key_type: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentityFile {
    /// As printed by `ssh -G`, with a leading `~` kept.
    pub path: String,
    pub exists: bool,
    pub fingerprint: Option<String>,
    pub in_agent: bool,
    /// One of ssh's built-in defaults, listed by `ssh -G` although the user
    /// never configured an identity file for this host.
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHost {
    pub alias: String,
    pub hostname: String,
    pub user: Option<String>,
    pub identities_only: bool,
    pub identity_agent: Option<String>,
    pub identity_files: Vec<IdentityFile>,
    /// An agent key unrelated to this host is offered before an identity file
    /// that is not loaded in the agent.
    pub agent_keys_may_win: bool,
    /// Names of the repositories using this host, sorted.
    pub repos: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentStatus {
    Ok,
    NoKeys,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshReport {
    pub agent_keys: Vec<AgentKey>,
    pub agent_status: AgentStatus,
    /// Sorted by alias.
    pub hosts: Vec<SshHost>,
    /// Unix seconds.
    pub generated_at: i64,
}

/// The part of `ssh -G <alias>` output the report needs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SshConfig {
    pub hostname: Option<String>,
    pub user: Option<String>,
    pub identities_only: bool,
    pub identity_agent: Option<String>,
    pub identity_files: Vec<String>,
}

/// SSH host (or `~/.ssh/config` alias) of a git remote URL; `None` for
/// non-SSH URLs and local paths. Mirrors git's own rules: `ssh://[user@]host`,
/// any other `scheme://` is not SSH, `[user@]host:path` is SSH unless a slash
/// comes before the first colon (then it is a local path).
pub fn ssh_host_of(url: &str) -> Option<String> {
    let url = url.trim();
    let host = if let Some(rest) = url.strip_prefix("ssh://") {
        let authority = rest.split('/').next().unwrap_or_default();
        let without_user = match authority.split_once('@') {
            Some((_, host)) => host,
            None => authority,
        };
        without_user.split(':').next().unwrap_or_default()
    } else if url.contains("://") {
        return None;
    } else {
        let (before_colon, _) = url.split_once(':')?;
        if before_colon.contains('/') {
            return None;
        }
        match before_colon.split_once('@') {
            Some((user, host)) if !user.is_empty() => host,
            Some(_) => return None,
            None => before_colon,
        }
    };
    valid_host(host).then(|| host.to_string())
}

/// Host of a remote URL for messages: the SSH host (or alias) for SSH
/// remotes, the host of other `scheme://` URLs, `None` for local paths and
/// `file://` URLs.
pub fn remote_host(url: &str) -> Option<String> {
    if let Some(host) = ssh_host_of(url) {
        return Some(host);
    }
    let (scheme, rest) = url.trim().split_once("://")?;
    if scheme == "file" {
        return None;
    }
    let authority = rest.split('/').next().unwrap_or_default();
    let without_user = match authority.rsplit_once('@') {
        Some((_, host)) => host,
        None => authority,
    };
    let host = without_user.split(':').next().unwrap_or_default();
    valid_host(host).then(|| host.to_string())
}

/// Rejects empty hosts and anything `ssh` could read as an option.
fn valid_host(host: &str) -> bool {
    !host.is_empty() && !host.starts_with('-') && !host.chars().any(char::is_whitespace)
}

/// Parses `ssh -G` output (keys are lowercase, `identityfile` may repeat).
pub fn parse_ssh_g(output: &str) -> SshConfig {
    let mut config = SshConfig::default();
    for line in output.lines() {
        let Some((key, value)) = line.trim().split_once(' ') else {
            continue;
        };
        let value = value.trim();
        match key {
            "hostname" => config.hostname = Some(value.to_string()),
            "user" => config.user = Some(value.to_string()),
            "identitiesonly" => config.identities_only = value == "yes",
            "identityagent" => {
                config.identity_agent = (value != "none").then(|| value.to_string());
            }
            "identityfile" => config.identity_files.push(value.to_string()),
            _ => {}
        }
    }
    config
}

/// Parses `ssh-add -l` lines such as `256 SHA256:abc user@host (ED25519)`.
pub fn parse_ssh_add_l(output: &str) -> Vec<AgentKey> {
    output.lines().filter_map(parse_agent_line).collect()
}

fn parse_agent_line(line: &str) -> Option<AgentKey> {
    let mut parts = line.trim().splitn(3, ' ');
    let bits = parts.next()?.parse::<u32>().ok();
    let fingerprint = parts.next()?;
    if !fingerprint.contains(':') {
        return None;
    }
    let rest = parts.next().unwrap_or_default().trim();
    let (comment, key_type) = match rest.rsplit_once('(') {
        Some((comment, tail)) if tail.ends_with(')') => {
            (comment.trim(), tail.trim_end_matches(')'))
        }
        _ => (rest, ""),
    };
    Some(AgentKey {
        bits,
        fingerprint: fingerprint.to_string(),
        comment: comment.to_string(),
        key_type: key_type.to_string(),
    })
}

/// Maps the `ssh-add -l` result: exit 0 lists keys, exit 1 means the agent
/// has no identities, anything else (exit 2, timeout, missing binary) means
/// the agent cannot be reached.
pub fn agent_status(exit_code: Option<i32>, keys: &[AgentKey]) -> AgentStatus {
    match exit_code {
        Some(0) if !keys.is_empty() => AgentStatus::Ok,
        Some(0) | Some(1) => AgentStatus::NoKeys,
        _ => AgentStatus::Unavailable,
    }
}

/// Identity files ssh tries when none is configured (OpenSSH lists the ones
/// its build supports; older builds add `id_xmss` and `id_dsa`).
const DEFAULT_IDENTITY_FILES: [&str; 7] = [
    "~/.ssh/id_rsa",
    "~/.ssh/id_ecdsa",
    "~/.ssh/id_ecdsa_sk",
    "~/.ssh/id_ed25519",
    "~/.ssh/id_ed25519_sk",
    "~/.ssh/id_xmss",
    "~/.ssh/id_dsa",
];

/// ssh adds its defaults only when no `IdentityFile` is configured, so a list
/// made only of default paths comes from ssh, not from the user.
pub fn uses_default_identities(paths: &[String]) -> bool {
    !paths.is_empty()
        && paths
            .iter()
            .all(|path| DEFAULT_IDENTITY_FILES.contains(&path.as_str()))
}

/// ssh offers agent keys matching an identity file first, then the other
/// agent keys, then the remaining files, so another agent key can only win
/// over an identity file that is not loaded in the agent. Missing default
/// files do not count: nobody configured them.
pub fn agent_keys_may_win(
    identities_only: bool,
    agent_keys: &[AgentKey],
    identity_files: &[IdentityFile],
) -> bool {
    let has_other_agent_key = agent_keys.iter().any(|key| {
        !identity_files
            .iter()
            .any(|file| file.fingerprint.as_deref() == Some(key.fingerprint.as_str()))
    });
    let has_file_outside_agent = identity_files
        .iter()
        .any(|file| !file.in_agent && (file.exists || !file.is_default));
    !identities_only && has_other_agent_key && has_file_outside_agent
}

/// Expands a leading `~/` with `home` (for file checks only).
pub fn expand_home(path: &str, home: Option<&str>) -> PathBuf {
    match (path.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}

/// SSH host -> sorted names of the repositories using it.
pub fn group_by_host(repos: &[(String, Option<String>)]) -> BTreeMap<String, Vec<String>> {
    let mut groups: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, url) in repos {
        if let Some(host) = url.as_deref().and_then(ssh_host_of) {
            groups.entry(host).or_default().insert(name.clone());
        }
    }
    groups
        .into_iter()
        .map(|(host, names)| (host, names.into_iter().collect()))
        .collect()
}

struct CommandOutput {
    code: Option<i32>,
    stdout: String,
}

/// Runs a command with `LC_ALL=C`, no stdin and a timeout; `code` is `None`
/// when it could not start, timed out or was killed by a signal.
async fn run(program: &str, args: &[&str]) -> CommandOutput {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    match tokio::time::timeout(COMMAND_TIMEOUT, cmd.output()).await {
        Ok(Ok(out)) => CommandOutput {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        },
        _ => CommandOutput {
            code: None,
            stdout: String::new(),
        },
    }
}

/// Fingerprint of `<private key>.pub`, read with `ssh-keygen -lf` (the
/// private key itself is never opened).
async fn public_key_fingerprint(private_key: &std::path::Path) -> Option<String> {
    let mut public = private_key.as_os_str().to_owned();
    public.push(".pub");
    let public = PathBuf::from(public);
    if !public.is_file() {
        return None;
    }
    let out = run("ssh-keygen", &["-lf", public.to_str()?]).await;
    if out.code != Some(0) {
        return None;
    }
    out.stdout.split_whitespace().nth(1).map(str::to_string)
}

/// The key ssh offers first for a host, which is the one a host like GitHub
/// logs in with when it knows that key. Same order as in `agent_keys_may_win`:
/// agent keys matching an identity file, other agent keys, remaining files.
pub fn first_offered_key(host: &SshHost, agent_keys: &[AgentKey]) -> Option<String> {
    let in_agent = host.identity_files.iter().find(|file| file.in_agent);
    let other_agent_key = agent_keys.first().filter(|_| !host.identities_only);
    let on_disk = host.identity_files.iter().find(|file| file.exists);
    in_agent
        .map(|file| file.path.clone())
        .or_else(|| {
            other_agent_key.map(|key| {
                if key.comment.is_empty() {
                    key.fingerprint.clone()
                } else {
                    key.comment.clone()
                }
            })
        })
        .or_else(|| on_disk.map(|file| file.path.clone()))
}

/// SSH host -> key from `first_offered_key`, for the given repositories.
pub async fn first_keys(repos: &[(String, Option<String>)]) -> HashMap<String, String> {
    if group_by_host(repos).is_empty() {
        return HashMap::new();
    }
    let report = build_report(repos).await;
    report
        .hosts
        .iter()
        .filter_map(|host| {
            let key = first_offered_key(host, &report.agent_keys)?;
            Some((host.alias.clone(), key))
        })
        .collect()
}

/// Builds the report for the given repositories (name, remote URL).
pub async fn build_report(repos: &[(String, Option<String>)]) -> SshReport {
    let agent = run("ssh-add", &["-l"]).await;
    let agent_keys = if agent.code == Some(0) {
        parse_ssh_add_l(&agent.stdout)
    } else {
        Vec::new()
    };
    let agent_status = agent_status(agent.code, &agent_keys);
    let agent_fingerprints: BTreeSet<&str> =
        agent_keys.iter().map(|k| k.fingerprint.as_str()).collect();
    let home = std::env::var("HOME").ok();
    let mut fingerprints: HashMap<PathBuf, Option<String>> = HashMap::new();

    let mut hosts = Vec::new();
    for (alias, repo_names) in group_by_host(repos) {
        let resolved = run("ssh", &["-G", &alias]).await;
        let config = if resolved.code == Some(0) {
            parse_ssh_g(&resolved.stdout)
        } else {
            SshConfig::default()
        };
        let defaults = uses_default_identities(&config.identity_files);
        let mut identity_files = Vec::new();
        for path in &config.identity_files {
            let expanded = expand_home(path, home.as_deref());
            let exists = expanded.is_file();
            let fingerprint = if exists {
                match fingerprints.get(&expanded) {
                    Some(known) => known.clone(),
                    None => {
                        let found = public_key_fingerprint(&expanded).await;
                        fingerprints.insert(expanded.clone(), found.clone());
                        found
                    }
                }
            } else {
                None
            };
            let in_agent = fingerprint
                .as_deref()
                .is_some_and(|fp| agent_fingerprints.contains(fp));
            identity_files.push(IdentityFile {
                path: path.clone(),
                exists,
                fingerprint,
                in_agent,
                is_default: defaults,
            });
        }
        hosts.push(SshHost {
            hostname: config.hostname.unwrap_or_else(|| alias.clone()),
            alias,
            user: config.user,
            identities_only: config.identities_only,
            identity_agent: config.identity_agent,
            agent_keys_may_win: agent_keys_may_win(
                config.identities_only,
                &agent_keys,
                &identity_files,
            ),
            identity_files,
            repos: repo_names,
        });
    }

    SshReport {
        agent_keys,
        agent_status,
        hosts,
        generated_at: crate::monitor::now_secs(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered_file(path: &str, exists: bool, in_agent: bool) -> IdentityFile {
        IdentityFile {
            path: path.into(),
            exists,
            fingerprint: None,
            in_agent,
            is_default: false,
        }
    }

    fn ssh_host(identities_only: bool, identity_files: Vec<IdentityFile>) -> SshHost {
        SshHost {
            alias: "h".into(),
            hostname: "h".into(),
            user: None,
            identities_only,
            identity_agent: None,
            identity_files,
            agent_keys_may_win: false,
            repos: Vec::new(),
        }
    }

    fn offered_agent_key(comment: &str) -> AgentKey {
        AgentKey {
            bits: None,
            fingerprint: "SHA256:abc".into(),
            comment: comment.into(),
            key_type: "ED25519".into(),
        }
    }

    #[test]
    fn first_offered_key_prefers_an_identity_file_in_the_agent() {
        let host = ssh_host(
            false,
            vec![
                offered_file("~/a", true, false),
                offered_file("~/b", true, true),
            ],
        );
        assert_eq!(
            first_offered_key(&host, &[offered_agent_key("other")]).as_deref(),
            Some("~/b")
        );
    }

    #[test]
    fn first_offered_key_then_takes_another_agent_key_unless_identities_only() {
        let files = vec![offered_file("~/a", true, false)];
        let keys = [offered_agent_key("laptop")];
        assert_eq!(
            first_offered_key(&ssh_host(false, files.clone()), &keys).as_deref(),
            Some("laptop")
        );
        assert_eq!(
            first_offered_key(&ssh_host(true, files), &keys).as_deref(),
            Some("~/a")
        );
        assert_eq!(
            first_offered_key(&ssh_host(false, Vec::new()), &[offered_agent_key("")]).as_deref(),
            Some("SHA256:abc")
        );
    }

    #[test]
    fn first_offered_key_is_unknown_without_any_key() {
        let host = ssh_host(false, vec![offered_file("~/missing", false, false)]);
        assert_eq!(first_offered_key(&host, &[]), None);
    }

    #[test]
    fn ssh_host_of_handles_ssh_scheme() {
        assert_eq!(
            ssh_host_of("ssh://git@git.example.com:7999/team/repo.git").as_deref(),
            Some("git.example.com")
        );
        assert_eq!(
            ssh_host_of("ssh://example.com/repo.git").as_deref(),
            Some("example.com")
        );
        assert_eq!(ssh_host_of("ssh://user@host").as_deref(), Some("host"));
    }

    #[test]
    fn ssh_host_of_ignores_other_schemes() {
        assert_eq!(ssh_host_of("https://github.com/acme/repo.git"), None);
        assert_eq!(ssh_host_of("git://example.com/repo.git"), None);
        assert_eq!(ssh_host_of("file:///tmp/repo.git"), None);
    }

    #[test]
    fn ssh_host_of_handles_scp_like_syntax() {
        assert_eq!(
            ssh_host_of("git@github.com:acme/repo.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            ssh_host_of("git@github.com-work:Org/repo.git").as_deref(),
            Some("github.com-work")
        );
        assert_eq!(
            ssh_host_of("myalias:team/repo.git").as_deref(),
            Some("myalias")
        );
    }

    #[test]
    fn ssh_host_of_ignores_local_paths_and_garbage() {
        assert_eq!(ssh_host_of("/Users/dev/repo"), None);
        assert_eq!(ssh_host_of("./repo"), None);
        assert_eq!(ssh_host_of("../repo"), None);
        assert_eq!(ssh_host_of("/path/with:colon"), None);
        assert_eq!(ssh_host_of(""), None);
        assert_eq!(ssh_host_of("@host:repo"), None);
        // Never hand an option-like host to `ssh -G`.
        assert_eq!(ssh_host_of("-oProxyCommand=x:repo"), None);
        assert_eq!(ssh_host_of("ssh://-oProxyCommand=x/repo"), None);
    }

    #[test]
    fn remote_host_covers_ssh_https_and_local() {
        assert_eq!(
            remote_host("git@github.com:acme/repo.git").as_deref(),
            Some("github.com")
        );
        assert_eq!(
            remote_host("ssh://git@git.example.com:7999/x/repo.git").as_deref(),
            Some("git.example.com")
        );
        assert_eq!(
            remote_host("https://user@gitlab.example.com:8443/x/repo.git").as_deref(),
            Some("gitlab.example.com")
        );
        assert_eq!(
            remote_host("http://git.example.com/repo").as_deref(),
            Some("git.example.com")
        );
        assert_eq!(remote_host("file:///tmp/repo.git"), None);
        assert_eq!(remote_host("/Users/dev/repo"), None);
        assert_eq!(remote_host("https:///repo"), None);
    }

    const SSH_G_SAMPLE: &str = "host github.com-work
user git
hostname github.com
port 22
addressfamily any
batchmode no
identitiesonly yes
identityagent none
identityfile ~/.ssh/id_work
identityfile /Users/dev/.ssh/id_backup
pubkeyauthentication true
";

    #[test]
    fn parse_ssh_g_reads_identity_settings() {
        let config = parse_ssh_g(SSH_G_SAMPLE);
        assert_eq!(config.hostname.as_deref(), Some("github.com"));
        assert_eq!(config.user.as_deref(), Some("git"));
        assert!(config.identities_only);
        assert_eq!(config.identity_agent, None);
        assert_eq!(
            config.identity_files,
            vec!["~/.ssh/id_work", "/Users/dev/.ssh/id_backup"]
        );
    }

    #[test]
    fn parse_ssh_g_defaults_and_custom_agent() {
        let config = parse_ssh_g(
            "hostname git.example.com\nidentitiesonly no\nidentityagent ~/.1password/agent.sock\n",
        );
        assert_eq!(config.hostname.as_deref(), Some("git.example.com"));
        assert_eq!(config.user, None);
        assert!(!config.identities_only);
        assert_eq!(
            config.identity_agent.as_deref(),
            Some("~/.1password/agent.sock")
        );
        assert!(config.identity_files.is_empty());
        assert_eq!(parse_ssh_g(""), SshConfig::default());
    }

    #[test]
    fn parse_ssh_add_l_reads_keys() {
        let keys = parse_ssh_add_l(
            "3072 SHA256:FYabc dev@laptop (RSA)\n\
             256 SHA256:fZ0w work key with spaces (ED25519)\n\
             256 SHA256:noComment (ECDSA)\n",
        );
        assert_eq!(
            keys,
            vec![
                AgentKey {
                    bits: Some(3072),
                    fingerprint: "SHA256:FYabc".into(),
                    comment: "dev@laptop".into(),
                    key_type: "RSA".into(),
                },
                AgentKey {
                    bits: Some(256),
                    fingerprint: "SHA256:fZ0w".into(),
                    comment: "work key with spaces".into(),
                    key_type: "ED25519".into(),
                },
                AgentKey {
                    bits: Some(256),
                    fingerprint: "SHA256:noComment".into(),
                    comment: String::new(),
                    key_type: "ECDSA".into(),
                },
            ]
        );
    }

    #[test]
    fn parse_ssh_add_l_skips_messages() {
        assert!(parse_ssh_add_l("The agent has no identities.\n").is_empty());
        assert!(parse_ssh_add_l("").is_empty());
        let odd = parse_ssh_add_l("x SHA256:abc comment\n");
        assert_eq!(odd.len(), 1);
        assert_eq!(odd[0].bits, None);
        assert_eq!(odd[0].comment, "comment");
        assert_eq!(odd[0].key_type, "");
    }

    #[test]
    fn agent_status_follows_exit_code() {
        let key = AgentKey {
            bits: Some(256),
            fingerprint: "SHA256:a".into(),
            comment: String::new(),
            key_type: "ED25519".into(),
        };
        assert_eq!(agent_status(Some(0), &[key]), AgentStatus::Ok);
        assert_eq!(agent_status(Some(0), &[]), AgentStatus::NoKeys);
        assert_eq!(agent_status(Some(1), &[]), AgentStatus::NoKeys);
        assert_eq!(agent_status(Some(2), &[]), AgentStatus::Unavailable);
        assert_eq!(agent_status(None, &[]), AgentStatus::Unavailable);
    }

    #[test]
    fn default_identity_list_is_recognized() {
        let list = |paths: &[&str]| paths.iter().map(|p| p.to_string()).collect::<Vec<_>>();
        assert!(uses_default_identities(&list(&[
            "~/.ssh/id_rsa",
            "~/.ssh/id_ecdsa",
            "~/.ssh/id_ecdsa_sk",
            "~/.ssh/id_ed25519",
            "~/.ssh/id_ed25519_sk",
        ])));
        assert!(uses_default_identities(&list(&[
            "~/.ssh/id_rsa",
            "~/.ssh/id_dsa",
            "~/.ssh/id_xmss",
        ])));
        assert!(!uses_default_identities(&list(&["~/.ssh/id_work"])));
        assert!(!uses_default_identities(&list(&[
            "~/.ssh/id_work",
            "~/.ssh/id_ed25519",
        ])));
        assert!(!uses_default_identities(&list(&["/Users/dev/.ssh/id_rsa"])));
        assert!(!uses_default_identities(&[]));
    }

    fn agent_key(fingerprint: &str) -> AgentKey {
        AgentKey {
            bits: Some(256),
            fingerprint: fingerprint.into(),
            comment: String::new(),
            key_type: "ED25519".into(),
        }
    }

    fn identity(fingerprint: Option<&str>, exists: bool, in_agent: bool) -> IdentityFile {
        IdentityFile {
            path: "~/.ssh/id_test".into(),
            exists,
            fingerprint: fingerprint.map(str::to_string),
            in_agent,
            is_default: false,
        }
    }

    #[test]
    fn configured_key_in_agent_is_offered_before_other_agent_keys() {
        let agent = [agent_key("SHA256:work"), agent_key("SHA256:private")];
        let files = [identity(Some("SHA256:work"), true, true)];
        assert!(!agent_keys_may_win(false, &agent, &files));
    }

    #[test]
    fn other_agent_key_wins_over_file_outside_agent() {
        let agent = [agent_key("SHA256:private")];
        let files = [identity(Some("SHA256:work"), true, false)];
        assert!(agent_keys_may_win(false, &agent, &files));
    }

    #[test]
    fn other_agent_key_wins_over_second_file_outside_agent() {
        let agent = [agent_key("SHA256:work"), agent_key("SHA256:private")];
        let files = [
            identity(Some("SHA256:work"), true, true),
            identity(Some("SHA256:backup"), true, false),
        ];
        assert!(agent_keys_may_win(false, &agent, &files));
    }

    #[test]
    fn agent_with_only_configured_keys_cannot_win() {
        let agent = [agent_key("SHA256:work")];
        let files = [
            identity(Some("SHA256:work"), true, true),
            identity(Some("SHA256:backup"), true, false),
        ];
        assert!(!agent_keys_may_win(false, &agent, &files));
    }

    #[test]
    fn identities_only_or_empty_agent_never_warns() {
        let agent = [agent_key("SHA256:private")];
        let files = [identity(Some("SHA256:work"), true, false)];
        assert!(!agent_keys_may_win(true, &agent, &files));
        assert!(!agent_keys_may_win(false, &[], &files));
    }

    #[test]
    fn missing_configured_file_warns_but_missing_default_does_not() {
        let agent = [agent_key("SHA256:private")];
        let configured = identity(None, false, false);
        let default = IdentityFile {
            is_default: true,
            ..configured.clone()
        };
        assert!(agent_keys_may_win(false, &agent, &[configured]));
        assert!(!agent_keys_may_win(false, &agent, &[default]));
    }

    #[test]
    fn expand_home_only_touches_leading_tilde() {
        assert_eq!(
            expand_home("~/.ssh/id", Some("/Users/dev")),
            PathBuf::from("/Users/dev/.ssh/id")
        );
        assert_eq!(
            expand_home("/abs/id", Some("/Users/dev")),
            PathBuf::from("/abs/id")
        );
        assert_eq!(expand_home("~/.ssh/id", None), PathBuf::from("~/.ssh/id"));
    }

    #[test]
    fn host_groups_repos_by_ssh_host() {
        let repos = vec![
            (
                "b".to_string(),
                Some("git@github.com:acme/b.git".to_string()),
            ),
            (
                "a".to_string(),
                Some("git@github.com:acme/a.git".to_string()),
            ),
            (
                "c".to_string(),
                Some("https://github.com/acme/c.git".to_string()),
            ),
            ("d".to_string(), None),
            (
                "e".to_string(),
                Some("ssh://git@git.example.com:7999/x/e.git".to_string()),
            ),
        ];
        let groups = group_by_host(&repos);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups["github.com"], vec!["a", "b"]);
        assert_eq!(groups["git.example.com"], vec!["e"]);
    }
}
