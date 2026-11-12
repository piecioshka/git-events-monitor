//! Where the app keeps its files, and the Uninstall action that moves them to
//! the Trash. Repositories, `~/.ssh` and the source checkout are never on the
//! list.

use crate::git::control_dir_for;
use serde::Serialize;
use std::ffi::OsStr;
use std::io;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const APP_NAME: &str = "Git Events Monitor";
const BINARY_NAME: &str = "git-events-monitor";

/// `.app` bundle of a running binary; `None` outside the installed bundle, so
/// a binary started from a build directory never removes that directory.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let expected = format!("{APP_NAME}.app");
    let is_bundle = macos.file_name()? == OsStr::new("MacOS")
        && contents.file_name()? == OsStr::new("Contents")
        && bundle.file_name()? == OsStr::new(&expected);
    is_bundle.then(|| bundle.to_path_buf())
}

/// Every file and directory that belongs to the installed app.
pub fn targets(home: &Path, temp: &Path, identifier: &str, exe: &Path, uid: u32) -> Vec<PathBuf> {
    let library = home.join("Library");
    let socket = identifier.replace(['.', '-'], "_");
    let mut paths = Vec::new();
    paths.extend(bundle_of(exe));
    paths.extend([
        library.join("Application Support").join(identifier),
        library
            .join("Preferences")
            .join(format!("{identifier}.plist")),
        library.join("Caches").join(identifier),
        library.join("Caches").join(BINARY_NAME),
        library.join("WebKit").join(identifier),
        library.join("WebKit").join(BINARY_NAME),
        library.join("HTTPStorages").join(identifier),
        library
            .join("Saved Application State")
            .join(format!("{identifier}.savedState")),
        library
            .join("LaunchAgents")
            .join(format!("{APP_NAME}.plist")),
        temp.join(identifier),
        temp.join(BINARY_NAME),
        control_dir_for(uid),
        PathBuf::from(format!("/tmp/{socket}_si.sock")),
    ]);
    paths
}

/// With a data folder moved elsewhere (tests) the system locations belong to
/// the real install and stay: only the bundle and that folder are listed.
pub fn isolated_targets(data_dir: &Path, exe: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    paths.extend(bundle_of(exe));
    paths.push(data_dir.to_path_buf());
    paths
}

/// A path for people to read: inside the home folder it starts with `~`.
pub fn display_path(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// True also for a socket or a dangling symlink.
pub fn exists(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

/// One place on the disk that holds files of the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Location {
    pub path: String,
    pub display: String,
}

/// The targets that exist right now, as shown in the Data section.
pub fn locations(targets: &[PathBuf], home: &Path) -> Vec<Location> {
    targets
        .iter()
        .filter(|path| exists(path))
        .map(|path| Location {
            path: path.display().to_string(),
            display: display_path(path, home),
        })
        .collect()
}

/// The listed location equal to `requested`; any other path is refused.
pub fn find_location<'a>(locations: &'a [Location], requested: &str) -> Option<&'a Location> {
    locations.iter().find(|location| location.path == requested)
}

/// The single dated folder Uninstall leaves in the Trash; `date` is `YYYY-MM-DD`.
pub fn trash_folder_name(date: &str) -> String {
    format!("{APP_NAME} {date}")
}

/// Today in local time, `YYYY-MM-DD`.
pub fn local_date() -> Option<String> {
    let output = Command::new("/bin/date").arg("+%Y-%m-%d").output().ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    let date = text.trim();
    (date.len() == 10).then(|| date.to_string())
}

/// Where each target goes inside the trash folder. Paths keep their place
/// relative to the home folder (or to the disk root outside it), so two
/// targets with the same name never collide.
pub fn trash_layout(targets: &[PathBuf], home: &Path, folder: &Path) -> Vec<(PathBuf, PathBuf)> {
    targets
        .iter()
        .map(|source| {
            let relative = source
                .strip_prefix(home)
                .or_else(|_| source.strip_prefix("/"))
                .unwrap_or(source);
            (source.clone(), folder.join(relative))
        })
        .collect()
}

fn move_into(source: &Path, destination: &Path) -> io::Result<()> {
    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(source, destination)
}

/// Gathers the existing targets in one dated folder inside `staging` and
/// hands that folder to `trash`, so the Trash shows a single item. A target
/// that cannot be renamed into the folder (another volume) goes to the Trash
/// on its own. Fails when a target is still in place afterwards.
pub fn trash_together(
    targets: &[PathBuf],
    home: &Path,
    staging: &Path,
    folder_name: &str,
    trash: &dyn Fn(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let folder = staging.join(folder_name);
    let present: Vec<PathBuf> = targets.iter().filter(|p| exists(p)).cloned().collect();
    for (source, destination) in trash_layout(&present, home, &folder) {
        if move_into(&source, &destination).is_err() {
            trash(&source)?;
        }
    }
    if exists(&folder) {
        trash(&folder)?;
    }
    let _ = std::fs::remove_dir_all(staging);
    match present.iter().find(|path| exists(path)) {
        Some(left) => Err(io::Error::other(format!(
            "could not move {} to the Trash",
            left.display()
        ))),
        None => Ok(()),
    }
}

/// Staging directory of one uninstall run, next to the app's temporary files.
pub fn staging_dir(temp: &Path, pid: u32) -> PathBuf {
    temp.join(format!("{BINARY_NAME}-uninstall-{pid}"))
}

/// Moves one file or directory to the user's Trash.
pub fn move_to_trash(path: &Path) -> io::Result<()> {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    let mut context = trash::TrashContext::default();
    // The Finder method sends Apple events, which needs a permission prompt.
    context.set_delete_method(DeleteMethod::NsFileManager);
    context.delete(path).map_err(io::Error::other)
}

/// Waits for the app to exit, because a running WebView writes its data back
/// while quitting; removes what reappeared after the move to the Trash. An
/// empty identifier (isolated data folder) keeps the preferences of the real
/// install.
const CLEANUP_SCRIPT: &str = r#"pid=$1; id=$2; shift 2
n=0
while kill -0 "$pid" 2>/dev/null && [ "$n" -lt 150 ]; do sleep 0.2; n=$((n + 1)); done
[ -n "$id" ] && /usr/bin/defaults delete "$id" 2>/dev/null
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

    #[test]
    fn isolated_data_folder_keeps_the_system_locations() {
        let data = Path::new("/work/tmp/data");
        assert_eq!(
            isolated_targets(data, Path::new(EXE)),
            vec![
                PathBuf::from("/Applications/Git Events Monitor.app"),
                data.to_path_buf()
            ]
        );
        assert_eq!(
            isolated_targets(data, Path::new("git-events-monitor")),
            vec![data.to_path_buf()]
        );
    }

    #[test]
    fn display_path_shortens_the_home_folder() {
        let home = Path::new("/Users/dev");
        let shown = |path: &str| display_path(Path::new(path), home);
        assert_eq!(shown("/Users/dev"), "~");
        assert_eq!(shown("/Users/dev/Library/Caches/x"), "~/Library/Caches/x");
        assert_eq!(shown("/Users/developer/x"), "/Users/developer/x");
        assert_eq!(shown("/Applications/A.app"), "/Applications/A.app");
    }

    #[test]
    fn locations_list_only_what_exists_and_refuse_other_paths() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path().join("home");
        let data = home.join("Library/Application Support/app");
        std::fs::create_dir_all(&data).unwrap();
        let missing = home.join("Library/Caches/app");

        let listed = locations(&[data.clone(), missing.clone()], &home);
        assert_eq!(
            listed,
            vec![Location {
                path: data.display().to_string(),
                display: "~/Library/Application Support/app".to_string(),
            }]
        );
        assert!(find_location(&listed, &data.display().to_string()).is_some());
        for refused in [
            missing.display().to_string(),
            home.display().to_string(),
            format!("{}/settings.json", data.display()),
            format!("{}/../..", data.display()),
            "/etc/passwd".to_string(),
            String::new(),
        ] {
            assert!(find_location(&listed, &refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn trash_folder_is_named_after_the_app_and_the_day() {
        assert_eq!(
            trash_folder_name("2026-11-12"),
            "Git Events Monitor 2026-11-12"
        );
        let today = local_date().unwrap();
        assert_eq!(today.len(), 10);
        assert_eq!(today.matches('-').count(), 2);
    }

    #[test]
    fn trash_layout_keeps_paths_apart() {
        let layout = trash_layout(
            &[
                PathBuf::from("/Users/dev/Library/Caches/app"),
                PathBuf::from("/Users/dev/Library/WebKit/app"),
                PathBuf::from("/Applications/Git Events Monitor.app"),
            ],
            Path::new("/Users/dev"),
            Path::new("/stage/folder"),
        );
        let destinations: Vec<PathBuf> = layout.into_iter().map(|(_, to)| to).collect();
        assert_eq!(
            destinations,
            vec![
                PathBuf::from("/stage/folder/Library/Caches/app"),
                PathBuf::from("/stage/folder/Library/WebKit/app"),
                PathBuf::from("/stage/folder/Applications/Git Events Monitor.app"),
            ]
        );
    }

    /// Stands in for the system Trash: moves the item into `trash_dir`.
    fn fake_trash(trash_dir: &Path) -> impl Fn(&Path) -> io::Result<()> + '_ {
        move |path| std::fs::rename(path, trash_dir.join(path.file_name().unwrap()))
    }

    #[test]
    fn trash_together_leaves_one_dated_folder_in_the_trash() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path().join("home");
        let trash_dir = dir.path().join("trash");
        let staging = dir.path().join("staging");
        let data = home.join("Library/Application Support/app");
        let prefs = home.join("Library/Preferences/app.plist");
        let bundle = dir.path().join("Applications/App.app");
        let missing = home.join("Library/Caches/app");
        let kept = home.join("Library/Application Support/other");
        for folder in [&data, &bundle, &kept, &trash_dir] {
            std::fs::create_dir_all(folder).unwrap();
        }
        std::fs::create_dir_all(prefs.parent().unwrap()).unwrap();
        std::fs::write(data.join("settings.json"), "{}").unwrap();
        std::fs::write(&prefs, "x").unwrap();

        trash_together(
            &[bundle.clone(), data.clone(), prefs.clone(), missing.clone()],
            &home,
            &staging,
            "App 2026-11-12",
            &fake_trash(&trash_dir),
        )
        .unwrap();

        let trashed: Vec<_> = std::fs::read_dir(&trash_dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(trashed, vec![std::ffi::OsString::from("App 2026-11-12")]);
        let folder = trash_dir.join("App 2026-11-12");
        assert!(folder
            .join("Library/Application Support/app/settings.json")
            .exists());
        assert!(folder.join("Library/Preferences/app.plist").exists());
        for gone in [&bundle, &data, &prefs, &staging] {
            assert!(!gone.exists(), "{gone:?}");
        }
        assert!(kept.exists());
    }

    #[test]
    fn trash_together_fails_when_a_target_stays() {
        let dir = tempfile::TempDir::new().unwrap();
        let home = dir.path().join("home");
        let data = home.join("data");
        std::fs::create_dir_all(&data).unwrap();
        // The staging path is a file, so nothing can be gathered in it.
        let staging = dir.path().join("staging");
        std::fs::write(&staging, "x").unwrap();

        let result = trash_together(&[data.clone()], &home, &staging, "App", &|_| Ok(()));
        assert!(result.is_err());
        assert!(data.exists());
    }

    #[test]
    fn staging_dir_differs_from_every_target() {
        let staging = staging_dir(Path::new("/var/tmp-dir"), 42);
        assert!(!list(EXE).contains(&staging));
        assert_eq!(staging.parent(), Some(Path::new("/var/tmp-dir")));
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
