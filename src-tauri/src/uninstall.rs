//! Removes everything the app leaves on the disk. Repositories, `~/.ssh` and
//! the source checkout are never on the list.

use crate::git::control_dir_for;
use std::ffi::OsStr;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const APP_NAME: &str = "Git Events Monitor";
const BINARY_NAME: &str = "git-events-monitor";

/// `.app` bundle of a running binary; `None` outside the installed bundle, so
/// a binary started from a build directory never removes that directory.
fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let expected = format!("{APP_NAME}.app");
    let is_bundle = macos.file_name()? == OsStr::new("MacOS")
        && contents.file_name()? == OsStr::new("Contents")
        && bundle.file_name()? == OsStr::new(&expected);
    is_bundle.then(|| bundle.to_path_buf())
}

/// Every file and directory that belongs to the app.
pub fn targets(home: &Path, temp: &Path, identifier: &str, exe: &Path, uid: u32) -> Vec<PathBuf> {
    let library = home.join("Library");
    let socket = identifier.replace(['.', '-'], "_");
    let mut paths = vec![
        library.join("Application Support").join(identifier),
        library.join("Caches").join(identifier),
        library.join("Caches").join(BINARY_NAME),
        library.join("WebKit").join(identifier),
        library.join("WebKit").join(BINARY_NAME),
        library.join("HTTPStorages").join(identifier),
        library
            .join("Saved Application State")
            .join(format!("{identifier}.savedState")),
        library
            .join("Preferences")
            .join(format!("{identifier}.plist")),
        library
            .join("LaunchAgents")
            .join(format!("{APP_NAME}.plist")),
        temp.join(identifier),
        temp.join(BINARY_NAME),
        control_dir_for(uid),
        PathBuf::from(format!("/tmp/{socket}_si.sock")),
    ];
    paths.extend(bundle_of(exe));
    paths
}

/// Waits for the app to exit, because a running WebView writes its data back.
const CLEANUP_SCRIPT: &str = r#"pid=$1; id=$2; shift 2
n=0
while kill -0 "$pid" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.2; n=$((n + 1)); done
/usr/bin/defaults delete "$id" 2>/dev/null
/bin/rm -rf -- "$@"
"#;

/// Starts the removal in a separate process group, which outlives the app:
/// launchd kills what is left in the group of a job that has ended.
pub fn spawn_cleanup(pid: u32, identifier: &str, paths: &[PathBuf]) -> io::Result<()> {
    Command::new("/bin/sh")
        .arg("-c")
        .arg(CLEANUP_SCRIPT)
        .arg("sh")
        .arg(pid.to_string())
        .arg(identifier)
        .args(paths)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const ID: &str = "com.piecioshka.git-events-monitor";
    const EXE: &str = "/Applications/Git Events Monitor.app/Contents/MacOS/git-events-monitor";

    fn list(exe: &str) -> Vec<PathBuf> {
        targets(
            Path::new("/Users/dev"),
            Path::new("/var/tmp-dir"),
            ID,
            Path::new(exe),
            501,
        )
    }

    #[test]
    fn covers_the_data_the_app_leaves_behind() {
        let paths = list(EXE);
        for expected in [
            "/Applications/Git Events Monitor.app",
            "/Users/dev/Library/Application Support/com.piecioshka.git-events-monitor",
            "/Users/dev/Library/Caches/git-events-monitor",
            "/Users/dev/Library/WebKit/com.piecioshka.git-events-monitor",
            "/Users/dev/Library/Preferences/com.piecioshka.git-events-monitor.plist",
            "/Users/dev/Library/LaunchAgents/Git Events Monitor.plist",
            "/tmp/git-events-monitor-501",
            "/tmp/com_piecioshka_git_events_monitor_si.sock",
            "/var/tmp-dir/git-events-monitor",
        ] {
            assert!(paths.contains(&PathBuf::from(expected)), "{expected}");
        }
    }

    #[test]
    fn never_targets_a_shared_directory() {
        let paths = list(EXE);
        for shared in [
            "/",
            "/Applications",
            "/tmp",
            "/Users/dev",
            "/Users/dev/.ssh",
            "/Users/dev/Library",
            "/Users/dev/Library/Caches",
            "/var/tmp-dir",
        ] {
            assert!(!paths.contains(&PathBuf::from(shared)), "{shared}");
        }
    }

    #[test]
    fn keeps_a_binary_that_is_not_the_installed_bundle() {
        for exe in [
            "/Users/dev/app/src-tauri/target/release/git-events-monitor",
            "/Users/dev/Other.app/Contents/MacOS/git-events-monitor",
            "git-events-monitor",
        ] {
            assert_eq!(list(exe).len(), list(EXE).len() - 1, "{exe}");
        }
    }

    fn wait_until_gone(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while path.exists() {
            assert!(Instant::now() < deadline, "{path:?} still exists");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    #[test]
    fn cleanup_waits_for_the_process_and_removes_only_the_given_paths() {
        let dir = tempfile::TempDir::new().unwrap();
        let spaced = dir.path().join("with space");
        let file = dir.path().join("file.plist");
        let kept = dir.path().join("kept");
        std::fs::create_dir(&spaced).unwrap();
        std::fs::write(spaced.join("x"), "x").unwrap();
        std::fs::write(&file, "x").unwrap();
        std::fs::write(&kept, "x").unwrap();
        let missing = dir.path().join("missing");

        let mut app = Command::new("/bin/sleep").arg("1").spawn().unwrap();
        spawn_cleanup(
            app.id(),
            "com.piecioshka.git-events-monitor.test",
            &[spaced.clone(), missing, file.clone()],
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(spaced.exists(), "removed while the app was still running");

        app.wait().unwrap();
        wait_until_gone(&spaced);
        wait_until_gone(&file);
        assert!(kept.exists());
    }
}
