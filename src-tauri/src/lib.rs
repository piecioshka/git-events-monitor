pub mod diff;
pub mod discovery;
pub mod errors;
pub mod git;
pub mod links;
pub mod model;
pub mod monitor;
pub mod notifications;
pub mod sounds;
pub mod ssh;
pub mod store;
pub mod tray;
pub mod uninstall;
pub mod visibility;

use model::{AppInfo, NotificationSound, PersistedState, RepoStatus, Settings, Snapshot};
use monitor::{Monitor, Notifier};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};
use uninstall::Location;

const FETCH_TIMEOUT: Duration = Duration::from_secs(45);
const STARTUP_DELAY: Duration = Duration::from_secs(2);
const SNAPSHOT_EVENT: &str = "snapshot-updated";
/// Passed by the LaunchAgent, so a login start can stay silent.
const AUTOSTART_ARG: &str = "--autostart";
/// Moves settings and state to another folder (tests, screenshots). The
/// system locations of the real install are then left alone.
const DATA_DIR_ENV: &str = "GIT_EVENTS_MONITOR_DATA_DIR";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shared app state. `settings` is the only writer path for settings.json
/// (saved while holding the lock); `state` is saved only by the single running
/// cycle while holding its lock.
pub struct AppCtx {
    dir: PathBuf,
    /// The data folder comes from `DATA_DIR_ENV`.
    isolated: bool,
    settings: Mutex<Settings>,
    state: tokio::sync::Mutex<PersistedState>,
    snapshot: Mutex<Snapshot>,
    gate: CheckGate,
    timer: Mutex<Option<JoinHandle<()>>>,
    dialog_open: AtomicBool,
    shown_at: Mutex<Option<Instant>>,
    hidden_by_blur_at: Mutex<Option<Instant>>,
}

impl AppCtx {
    fn new(dir: PathBuf, isolated: bool, settings: Settings, state: PersistedState) -> Self {
        let snapshot = Snapshot {
            repos: Vec::new(),
            last_check_at: state.last_check_at,
            checking: false,
        };
        Self {
            dir,
            isolated,
            settings: Mutex::new(settings),
            state: tokio::sync::Mutex::new(state),
            snapshot: Mutex::new(snapshot),
            gate: CheckGate::default(),
            timer: Mutex::new(None),
            dialog_open: AtomicBool::new(false),
            shown_at: Mutex::new(None),
            hidden_by_blur_at: Mutex::new(None),
        }
    }

    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn mark_shown(&self) {
        *lock(&self.shown_at) = Some(Instant::now());
    }

    /// Called on every show/hide so a missed `set_dialog_open(false)` cannot
    /// disable blur-hide forever.
    pub fn reset_dialog_open(&self) {
        self.dialog_open.store(false, Ordering::SeqCst);
    }

    pub fn hidden_by_blur_at(&self) -> Option<Instant> {
        *lock(&self.hidden_by_blur_at)
    }
}

/// At most one cycle runs; a check requested meanwhile is remembered and run
/// once after the current cycle (so e.g. a workspace change is never dropped).
#[derive(Debug, Default)]
pub struct CheckGate {
    running: AtomicBool,
    pending: AtomicBool,
}

impl CheckGate {
    /// True if the caller may start a cycle; otherwise marks a pending recheck.
    pub fn try_start(&self) -> bool {
        if self.running.swap(true, Ordering::SeqCst) {
            self.pending.store(true, Ordering::SeqCst);
            return false;
        }
        true
    }

    /// Ends the cycle; returns whether a recheck was requested meanwhile.
    pub fn finish(&self) -> bool {
        let pending = self.pending.swap(false, Ordering::SeqCst);
        self.running.store(false, Ordering::SeqCst);
        pending
    }
}

/// Ends a cycle on every path (normal end, panic, cancellation): clears
/// `checking`, emits the final snapshot, then releases the gate and runs a
/// pending recheck.
struct CycleGuard<'a> {
    app: &'a AppHandle,
    ctx: &'a AppCtx,
}

impl Drop for CycleGuard<'_> {
    fn drop(&mut self) {
        let snapshot = {
            let mut snapshot = lock(&self.ctx.snapshot);
            snapshot.checking = false;
            snapshot.clone()
        };
        let _ = self.app.emit(SNAPSHOT_EVENT, &snapshot);
        tray::set_checking(self.app, false);
        if self.ctx.gate.finish() {
            spawn_check(self.app);
        }
    }
}

struct TauriNotifier;

impl Notifier for TauriNotifier {
    fn notify(&self, title: &str, body: &str, url: Option<&str>) {
        notifications::show(
            title.to_string(),
            body.to_string(),
            url.map(str::to_string),
            |url| {
                let _ = open_github_page(url.to_string());
            },
        );
    }

    fn play_sound(&self, sound: NotificationSound, volume: u8) {
        sounds::play(sound, volume);
    }
}

/// Time between background checks, `None` when background checking is off.
pub fn timer_interval(settings: &Settings) -> Option<Duration> {
    settings
        .background_enabled
        .then(|| Duration::from_secs(u64::from(settings.interval_minutes.max(1)) * 60))
}

#[derive(Debug, Default, PartialEq, Eq)]
struct SettingsChanges {
    timer: bool,
    workspaces: bool,
    ignored_repos: bool,
    autostart: bool,
    tray_visible: bool,
    window_size: bool,
}

fn settings_changes(old: &Settings, new: &Settings) -> SettingsChanges {
    SettingsChanges {
        timer: old.interval_minutes != new.interval_minutes
            || old.background_enabled != new.background_enabled,
        workspaces: old.workspaces != new.workspaces,
        ignored_repos: old.ignored_repos != new.ignored_repos,
        autostart: old.launch_at_login != new.launch_at_login,
        tray_visible: old.tray_visible != new.tray_visible,
        window_size: old.window_width != new.window_width || old.window_height != new.window_height,
    }
}

/// Makes the LaunchAgent match `enabled` (registers or removes it only when it
/// differs). Skipped in debug builds so `npm run dev` never registers the dev
/// binary as a login item.
fn sync_autostart(app: &AppHandle, enabled: bool) {
    if cfg!(debug_assertions) {
        eprintln!("autostart: skipped in debug build (wanted {enabled})");
        return;
    }
    let launcher = app.autolaunch();
    if launcher.is_enabled().ok() == Some(enabled) {
        return;
    }
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    if let Err(e) = result {
        eprintln!("autostart: {e}");
    }
}

fn drop_ignored(snapshot: &mut Snapshot, ignored: &[String]) {
    snapshot.repos.retain(|repo| !ignored.contains(&repo.path));
}

async fn run_check(app: &AppHandle) {
    let ctx = app.state::<AppCtx>();
    if !ctx.gate.try_start() {
        return;
    }
    let _guard = CycleGuard { app, ctx: &ctx };
    let started = {
        let mut snapshot = lock(&ctx.snapshot);
        snapshot.checking = true;
        snapshot.clone()
    };
    let _ = app.emit(SNAPSHOT_EVENT, &started);
    tray::set_checking(app, true);

    let settings = ctx.settings();
    let notifier = TauriNotifier;
    let mut snapshot = {
        let mut state = ctx.state.lock().await;
        let snapshot = Monitor::new()
            .run_cycle(&settings, &mut state, &notifier, FETCH_TIMEOUT)
            .await;
        if let Err(e) = store::save_state(&ctx.dir, &state) {
            eprintln!("save state: {e}");
        }
        snapshot
    };
    // A repository ignored while this cycle ran must not reappear.
    drop_ignored(&mut snapshot, &ctx.settings().ignored_repos);
    *lock(&ctx.snapshot) = snapshot;
    refresh_tooltip(app);
    // `_guard` drops here: emits the final snapshot, then releases the gate.
}

fn refresh_tooltip(app: &AppHandle) {
    let ctx = app.state::<AppCtx>();
    let unreachable = lock(&ctx.snapshot)
        .repos
        .iter()
        .filter(|r| r.error.is_some())
        .count();
    tray::set_tooltip(app, &tray::tooltip(unreachable));
}

/// Starts a check in the background; if one is running, it is re-run once after.
pub fn spawn_check(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        run_check(&app).await;
    });
}

/// (Re)starts the background timer from the current settings. The timer only
/// spawns checks, so aborting it never cancels a running cycle.
fn restart_timer(app: &AppHandle) {
    let ctx = app.state::<AppCtx>();
    let mut timer = lock(&ctx.timer);
    if let Some(handle) = timer.take() {
        handle.abort();
    }
    if let Some(interval) = timer_interval(&ctx.settings()) {
        let app = app.clone();
        *timer = Some(tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                spawn_check(&app);
            }
        }));
    }
}

#[tauri::command]
fn get_settings(ctx: State<'_, AppCtx>) -> Settings {
    ctx.settings()
}

#[tauri::command]
fn save_settings(
    app: AppHandle,
    ctx: State<'_, AppCtx>,
    settings: Settings,
) -> Result<Settings, String> {
    let new = settings.sanitized();
    let old = {
        let mut current = lock(&ctx.settings);
        store::save_settings(&ctx.dir, &new).map_err(|e| e.to_string())?;
        std::mem::replace(&mut *current, new.clone())
    };
    let changes = settings_changes(&old, &new);
    if changes.tray_visible {
        // The activation policy switch can deactivate the app; the show grace
        // keeps the resulting blur from hiding the settings window.
        ctx.mark_shown();
        tray::apply_visibility(&app, new.tray_visible);
    }
    if changes.window_size {
        tray::apply_size(&app, new.window_width, new.window_height);
    }
    if changes.autostart && !ctx.isolated {
        sync_autostart(&app, new.launch_at_login);
    }
    if changes.timer {
        restart_timer(&app);
    }
    if changes.ignored_repos {
        // The next check can take a while; the repository disappears right away.
        let pruned = {
            let mut snapshot = lock(&ctx.snapshot);
            drop_ignored(&mut snapshot, &new.ignored_repos);
            snapshot.clone()
        };
        let _ = app.emit(SNAPSHOT_EVENT, &pruned);
        refresh_tooltip(&app);
    }
    if changes.workspaces || changes.ignored_repos {
        spawn_check(&app);
    }
    Ok(new)
}

#[tauri::command]
fn get_snapshot(ctx: State<'_, AppCtx>) -> Snapshot {
    lock(&ctx.snapshot).clone()
}

/// SSH keys report for the repositories of the current snapshot (no git calls).
#[tauri::command]
fn get_app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        commit: env!("APP_COMMIT").to_string(),
        commit_timestamp: env!("APP_COMMIT_TIMESTAMP").parse().ok(),
    }
}

#[tauri::command]
async fn get_ssh_report(app: AppHandle) -> ssh::SshReport {
    let repos: Vec<(String, Option<String>)> = {
        let ctx = app.state::<AppCtx>();
        let snapshot = lock(&ctx.snapshot);
        snapshot
            .repos
            .iter()
            .map(|r| (r.name.clone(), r.remote_url.clone()))
            .collect()
    };
    ssh::build_report(&repos).await
}

fn repo_status(ctx: &AppCtx, path: &str) -> Option<RepoStatus> {
    lock(&ctx.snapshot)
        .repos
        .iter()
        .find(|r| r.path == path)
        .cloned()
}

#[tauri::command]
fn preview_sound(sound: NotificationSound, volume: u8) {
    sounds::play(sound, volume);
}

/// Opens a GitHub page in the default browser. Other addresses are refused.
#[tauri::command]
fn open_github_page(url: String) -> Result<(), String> {
    let is_github_page =
        url.starts_with("https://github.com/") && !url.chars().any(char::is_whitespace);
    if !is_github_page {
        return Err("not a GitHub page".into());
    }
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Fast-forwards one repository from the snapshot, then publishes its new state.
#[tauri::command]
async fn pull_repo(app: AppHandle, path: String) -> Result<(), String> {
    let ctx = app.state::<AppCtx>();
    repo_status(&ctx, &path).ok_or("unknown repository")?;
    // Held by a running check too, so a fetch and a pull never race for the same refs.
    let _cycle = ctx.state.lock().await;
    let result = git::pull(std::path::Path::new(&path)).await;
    publish_local_state(&app, &path).await;
    result
}

/// Pushes one repository from the snapshot, then publishes its new state.
/// Does not hold the state lock: a pre-push hook can take minutes.
#[tauri::command]
async fn push_repo(app: AppHandle, path: String) -> Result<(), String> {
    let ctx = app.state::<AppCtx>();
    let upstream = repo_status(&ctx, &path)
        .ok_or("unknown repository")?
        .local_head
        .and_then(|head| head.upstream);
    let repo = std::path::Path::new(&path);
    let result = git::push(repo).await;
    if let (Ok(()), Some(upstream)) = (&result, upstream) {
        // The next check must not report the user's own push as a remote change.
        if let Some(sha) = git::remote_branch_sha(repo, &upstream).await {
            if let Some(entry) = ctx.state.lock().await.repos.get_mut(&path) {
                entry.refs.insert(format!("refs/remotes/{upstream}"), sha);
            }
        }
    }
    publish_local_state(&app, &path).await;
    result
}

/// Re-reads the local state of one repository and sends the new snapshot.
async fn publish_local_state(app: &AppHandle, path: &str) {
    let ctx = app.state::<AppCtx>();
    let Some(mut status) = repo_status(&ctx, path) else {
        return;
    };
    monitor::refresh_local(&mut status).await;
    let snapshot = {
        let mut snapshot = lock(&ctx.snapshot);
        if let Some(slot) = snapshot.repos.iter_mut().find(|r| r.path == path) {
            *slot = status;
        }
        snapshot.clone()
    };
    let _ = app.emit(SNAPSHOT_EVENT, &snapshot);
}

fn home_dir() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| "HOME is not set".to_string())
}

/// Everything the app leaves on the disk, whether it exists or not.
fn install_targets(app: &AppHandle, ctx: &AppCtx, home: &std::path::Path) -> Vec<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let exe = std::env::current_exe().unwrap_or_default();
    if ctx.isolated {
        return uninstall::isolated_targets(&ctx.dir, &exe);
    }
    let uid = std::fs::metadata(home).map(|m| m.uid()).unwrap_or_default();
    let identifier = &app.config().identifier;
    uninstall::targets(home, &std::env::temp_dir(), identifier, &exe, uid)
}

/// The places on the disk that hold files of the app right now.
#[tauri::command]
fn get_locations(app: AppHandle, ctx: State<'_, AppCtx>) -> Result<Vec<Location>, String> {
    let home = home_dir()?;
    Ok(uninstall::locations(
        &install_targets(&app, &ctx, &home),
        &home,
    ))
}

/// Shows one of the app's locations in Finder; any other path is refused.
#[tauri::command]
fn reveal_location(app: AppHandle, ctx: State<'_, AppCtx>, path: String) -> Result<(), String> {
    let locations = get_locations(app, ctx)?;
    let location = uninstall::find_location(&locations, &path).ok_or("unknown location")?;
    std::process::Command::new("/usr/bin/open")
        .arg("-R")
        .arg(&location.path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Texts of the confirmation dialog, in the language the window shows.
#[derive(Debug, Deserialize)]
struct UninstallTexts {
    message: String,
    detail: String,
    confirm: String,
    cancel: String,
}

impl UninstallTexts {
    fn valid(&self) -> bool {
        let is_text = |value: &String| !value.is_empty() && value.len() < 1000;
        [&self.message, &self.detail, &self.confirm, &self.cancel]
            .into_iter()
            .all(is_text)
            && self.confirm != self.cancel
    }
}

/// Native confirmation, attached to the window. Cancel is the first button,
/// so it is the default one; only a click on the other button confirms.
async fn confirm_uninstall(app: &AppHandle, texts: UninstallTexts) -> bool {
    let confirm = texts.confirm.clone();
    let mut dialog = app
        .dialog()
        .message(texts.detail)
        .title(texts.message)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            texts.cancel,
            texts.confirm,
        ));
    if let Some(window) = app.get_webview_window(tray::WINDOW_LABEL) {
        dialog = dialog.parent(&window);
    }
    let (sender, receiver) = tokio::sync::oneshot::channel();
    dialog.show_with_result(move |result| {
        let _ = sender.send(result);
    });
    matches!(receiver.await, Ok(MessageDialogResult::Custom(label)) if label == confirm)
}

/// Moves the app with its settings, saved state and caches to the Trash, in
/// one dated folder, then quits. Returns `false` when the user cancels.
/// Works only in the installed bundle: a development build refuses, because
/// its data directories are the ones of the installed app.
#[tauri::command]
async fn uninstall_app(app: AppHandle, texts: UninstallTexts) -> Result<bool, String> {
    const REFUSED: &str = "Uninstall works only in the installed app";
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if cfg!(debug_assertions) || uninstall::bundle_of(&exe).is_none() {
        return Err(REFUSED.into());
    }
    if !texts.valid() {
        return Err("invalid uninstall texts".into());
    }
    let ctx = app.state::<AppCtx>();
    // The dialog takes the focus; the window must not hide under it.
    ctx.dialog_open.store(true, Ordering::SeqCst);
    let confirmed = confirm_uninstall(&app, texts).await;
    ctx.dialog_open.store(false, Ordering::SeqCst);
    if !confirmed {
        return Ok(false);
    }
    let home = home_dir()?;
    let temp = std::env::temp_dir();
    let paths = install_targets(&app, &ctx, &home);
    let date = uninstall::local_date().ok_or("could not read the date")?;
    // With an isolated data folder the login item and the preferences belong
    // to the real install.
    let identifier = if ctx.isolated {
        String::new()
    } else {
        let _ = app.autolaunch().disable();
        app.config().identifier.clone()
    };
    uninstall::trash_together(
        &paths,
        &home,
        &uninstall::staging_dir(&temp, std::process::id()),
        &uninstall::trash_folder_name(&date),
        &uninstall::move_to_trash,
    )
    .map_err(|e| e.to_string())?;
    uninstall::spawn_cleanup(std::process::id(), &identifier, &paths).map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(true)
}

#[tauri::command]
fn check_now(app: AppHandle) {
    spawn_check(&app);
}

#[tauri::command]
fn hide_window(app: AppHandle) {
    tray::hide_window(&app);
}

/// The frontend sets this around native dialogs (folder picker) so the window
/// is not hidden when the dialog takes focus.
#[tauri::command]
fn set_dialog_open(ctx: State<'_, AppCtx>, open: bool) {
    ctx.dialog_open.store(open, Ordering::SeqCst);
}

fn on_window_event(app: &AppHandle, event: &WindowEvent) {
    match event {
        WindowEvent::Focused(false) => {
            let Some(window) = app.get_webview_window(tray::WINDOW_LABEL) else {
                return;
            };
            if !window.is_visible().unwrap_or(false) {
                return;
            }
            let ctx = app.state::<AppCtx>();
            let now = Instant::now();
            let shown_at = *lock(&ctx.shown_at);
            if tray::should_hide_on_blur(ctx.dialog_open.load(Ordering::SeqCst), shown_at, now) {
                let _ = window.hide();
                *lock(&ctx.hidden_by_blur_at) = Some(now);
            }
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            tray::hide_window(app);
        }
        _ => {}
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    notifications::init(&app.config().identifier);
    let isolated_dir = std::env::var_os(DATA_DIR_ENV)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute());
    let isolated = isolated_dir.is_some();
    let dir = match isolated_dir {
        Some(dir) => dir,
        None => app.path().app_config_dir()?,
    };
    std::fs::create_dir_all(&dir)?;
    let settings = store::load_settings(&dir);
    if !store::has_settings(&dir) {
        store::save_settings(&dir, &settings)?;
    }
    // Every start (incl. the first run): LaunchAgent follows the setting.
    // An isolated run never changes the login item of the real install.
    if !isolated {
        sync_autostart(&handle, settings.launch_at_login);
    }
    let state = store::load_state(&dir);
    app.manage(AppCtx::new(dir, isolated, settings.clone(), state));

    tray::create(&handle)?;
    tray::apply_visibility(&handle, settings.tray_visible);
    tray::apply_size(&handle, settings.window_width, settings.window_height);
    if let Some(window) = app.get_webview_window(tray::WINDOW_LABEL) {
        let events_handle = handle.clone();
        window.on_window_event(move |event| on_window_event(&events_handle, event));
    }
    let launched_at_login = std::env::args().any(|a| a == AUTOSTART_ARG);
    if !settings.tray_visible && !launched_at_login {
        tray::show_window(&handle);
    }

    restart_timer(&handle);
    let startup_handle = handle.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(STARTUP_DELAY).await;
        run_check(&startup_handle).await;
    });
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![AUTOSTART_ARG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_positioner::init())
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            get_snapshot,
            get_ssh_report,
            get_app_info,
            get_locations,
            reveal_location,
            pull_repo,
            push_repo,
            open_github_page,
            preview_sound,
            uninstall_app,
            check_now,
            hide_window,
            set_dialog_open
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("error while building Git Events Monitor");
    app.run(|handle, event| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            tray::show_window(handle);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (handle, event);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uninstall_texts_must_be_filled_and_distinct() {
        let texts = |confirm: &str, cancel: &str| UninstallTexts {
            message: "Uninstall?".into(),
            detail: "Moves the app to the Trash.".into(),
            confirm: confirm.into(),
            cancel: cancel.into(),
        };
        assert!(texts("Uninstall", "Cancel").valid());
        assert!(!texts("", "Cancel").valid());
        assert!(!texts("Cancel", "Cancel").valid());
        assert!(!texts(&"x".repeat(1000), "Cancel").valid());
    }

    #[test]
    fn check_gate_queues_one_recheck_when_busy() {
        let gate = CheckGate::default();
        assert!(gate.try_start());
        assert!(!gate.try_start());
        assert!(!gate.try_start());
        assert!(gate.finish(), "skipped request must trigger a recheck");
        assert!(gate.try_start());
        assert!(!gate.finish(), "no request meanwhile, no recheck");
    }

    #[test]
    fn timer_interval_follows_settings() {
        let s = Settings {
            interval_minutes: 5,
            ..Settings::default()
        };
        assert_eq!(timer_interval(&s), Some(Duration::from_secs(300)));
        let off = Settings {
            background_enabled: false,
            ..Settings::default()
        };
        assert_eq!(timer_interval(&off), None);
        let zero = Settings {
            interval_minutes: 0,
            ..Settings::default()
        };
        assert_eq!(timer_interval(&zero), Some(Duration::from_secs(60)));
    }

    #[test]
    fn settings_changes_detects_what_to_reapply() {
        let old = Settings::default();
        assert_eq!(settings_changes(&old, &old), SettingsChanges::default());
        let new = Settings {
            workspaces: vec!["/w".into()],
            interval_minutes: 10,
            launch_at_login: false,
            ..Settings::default()
        };
        assert_eq!(
            settings_changes(&old, &new),
            SettingsChanges {
                timer: true,
                workspaces: true,
                ignored_repos: false,
                autostart: true,
                tray_visible: false,
                window_size: false,
            }
        );
        let ignoring = Settings {
            ignored_repos: vec!["/w/r".into()],
            ..Settings::default()
        };
        assert!(settings_changes(&old, &ignoring).ignored_repos);
        let wider = Settings {
            window_width: model::WindowWidth::Wide,
            ..Settings::default()
        };
        assert!(settings_changes(&old, &wider).window_size);
        let taller = Settings {
            window_height: model::WindowHeight::Tall,
            ..Settings::default()
        };
        assert!(settings_changes(&old, &taller).window_size);
        let tray_off = Settings {
            tray_visible: false,
            ..Settings::default()
        };
        assert!(settings_changes(&old, &tray_off).tray_visible);
    }
}
