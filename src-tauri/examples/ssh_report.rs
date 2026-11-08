//! Prints the SSH keys report for a workspace without launching the app.
//!
//! Usage: cargo run --example ssh_report -- <workspace path>
//!
//! Runs only `git remote`, `ssh -G`, `ssh-add -l` and `ssh-keygen -lf` on
//! public keys; never fetches, never connects to a host and never reads
//! private keys (only paths and fingerprints are printed).
use git_events_monitor_lib::{discovery, git, ssh};

#[tokio::main]
async fn main() {
    let Some(workspace) = std::env::args().nth(1) else {
        eprintln!("usage: ssh_report <workspace path>");
        std::process::exit(2);
    };
    let mut repos = Vec::new();
    for found in discovery::discover(&[workspace]) {
        let url = git::remote_url(&found.path).await;
        repos.push((found.name, url));
    }
    let report = ssh::build_report(&repos).await;
    println!(
        "repos={} agent={:?} agent_keys={} hosts={}",
        repos.len(),
        report.agent_status,
        report.agent_keys.len(),
        report.hosts.len()
    );
    for key in &report.agent_keys {
        println!(
            "agent: {} {} {}",
            key.key_type, key.fingerprint, key.comment
        );
    }
    for host in &report.hosts {
        println!(
            "{} -> {} user={} identitiesOnly={} identityAgent={} agentKeysMayWin={} repos={}",
            host.alias,
            host.hostname,
            host.user.as_deref().unwrap_or("-"),
            host.identities_only,
            host.identity_agent.as_deref().unwrap_or("-"),
            host.agent_keys_may_win,
            host.repos.len()
        );
        for file in &host.identity_files {
            println!(
                "  {} exists={} inAgent={} fp={}",
                file.path,
                file.exists,
                file.in_agent,
                file.fingerprint.as_deref().unwrap_or("-")
            );
        }
    }
}
