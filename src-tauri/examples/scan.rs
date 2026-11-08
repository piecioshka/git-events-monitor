//! Runs one monitoring cycle for a workspace without launching the app.
//!
//! Usage: cargo run --example scan -- <workspace path>
//!
//! It only runs `git fetch` and `git ls-remote` in the discovered repos.
use git_events_monitor_lib::model::{AccessErrorKind, PersistedState, Settings};
use git_events_monitor_lib::monitor::{Monitor, Notifier};
use std::collections::BTreeMap;
use std::time::Duration;

struct NoopNotifier;

impl Notifier for NoopNotifier {
    fn notify(&self, _title: &str, _body: &str, _url: Option<&str>) {}
}

fn kind_label(kind: AccessErrorKind) -> &'static str {
    match kind {
        AccessErrorKind::Vpn => "vpn",
        AccessErrorKind::SshKey => "ssh-key",
        AccessErrorKind::Other => "other",
    }
}

#[tokio::main]
async fn main() {
    let Some(workspace) = std::env::args().nth(1) else {
        eprintln!("usage: scan <workspace path>");
        std::process::exit(2);
    };
    let settings = Settings {
        workspaces: vec![workspace],
        notifications_enabled: false,
        ..Settings::default()
    };
    let mut state = PersistedState::default();
    let snapshot = Monitor::new()
        .run_cycle(
            &settings,
            &mut state,
            &NoopNotifier,
            Duration::from_secs(45),
        )
        .await;

    let mut ok = 0;
    let mut no_remote = 0;
    let mut errors: BTreeMap<&str, u32> = BTreeMap::new();
    for repo in &snapshot.repos {
        let status = match &repo.error {
            Some(e) => {
                *errors.entry(kind_label(e.kind)).or_default() += 1;
                format!("error:{}", kind_label(e.kind))
            }
            None if !repo.has_remote => {
                no_remote += 1;
                "no-remote".to_string()
            }
            None => {
                ok += 1;
                "ok".to_string()
            }
        };
        let latest = match &repo.latest_remote {
            Some(c) => format!("{} @ {}", c.branch, c.timestamp),
            None => "-".to_string(),
        };
        println!("{}\t{}\t{}", repo.relative_path, status, latest);
    }
    println!(
        "total={} ok={} no_remote={} errors={:?}",
        snapshot.repos.len(),
        ok,
        no_remote,
        errors
    );
}
