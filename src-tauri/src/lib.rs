pub mod diff;
pub mod discovery;
pub mod errors;
pub mod git;
pub mod model;
pub mod monitor;
pub mod store;
pub mod tray;

use model::{PersistedState, Settings, Snapshot};
use monitor::{Monitor, Notifier};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};
use tauri_plugin_notification::NotificationExt;

const FETCH_TIMEOUT: Duration = Duration::from_secs(45);
const STARTUP_DELAY: Duration = Duration::from_secs(2);
const SNAPSHOT_EVENT: &str = "snapshot-updated";
/// Passed by the LaunchAgent, so a login start can stay silent.
const AUTOSTART_ARG: &str = "--autostart";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Shared app state. `settings` is the only writer path for settings.json
/// (saved while holding the lock); `state` is saved only by the single running
/// cycle while holding its lock.
pub struct AppCtx {
    dir: PathBuf,
    settings: Mutex<Settings>,
    state: tokio::sync::Mutex<PersistedState>,
    snapshot: Mutex<Snapshot>,
    running: AtomicBool,
    timer: Mutex<Option<JoinHandle<()>>>,
    dialog_open: AtomicBool,
    shown_at: Mutex<Option<Instant>>,
    hidden_by_blur_at: Mutex<Option<Instant>>,
}

impl AppCtx {
    fn new(dir: PathBuf, settings: Settings, state: PersistedState) -> Self {
        let snapshot = Snapshot {
            repos: Vec::new(),
            last_check_at: state.last_check_at,
            checking: false,
        };
        Self {
            dir,
            settings: Mutex::new(settings),
            state: tokio::sync::Mutex::new(state),
            snapshot: Mutex::new(snapshot),
            running: AtomicBool::new(false),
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

    pub fn hidden_by_blur_at(&self) -> Option<Instant> {
        *lock(&self.hidden_by_blur_at)
    }
}

/// Resets the `running` flag even if the cycle panics or is cancelled.
struct RunningGuard<'a>(&'a AtomicBool);

impl Drop for RunningGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

struct TauriNotifier {
    app: AppHandle,
}

impl Notifier for TauriNotifier {
    fn notify(&self, title: &str, body: &str) {
        let _ = self
            .app
            .notification()
            .builder()
            .title(title)
            .body(body)
            .show();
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
    language: bool,
    autostart: bool,
}

fn settings_changes(old: &Settings, new: &Settings) -> SettingsChanges {
    SettingsChanges {
        timer: old.interval_minutes != new.interval_minutes
            || old.background_enabled != new.background_enabled,
        workspaces: old.workspaces != new.workspaces,
        language: old.language != new.language,
        autostart: old.launch_at_login != new.launch_at_login,
    }
}

/// Registers or removes the LaunchAgent. Skipped in debug builds so `npm run dev`
/// never registers the dev binary as a login item.
fn apply_autostart(app: &AppHandle, enabled: bool) {
    if cfg!(debug_assertions) {
        eprintln!("autostart: skipped in debug build (wanted {enabled})");
        return;
    }
    let launcher = app.autolaunch();
    let result = if enabled {
        launcher.enable()
    } else {
        launcher.disable()
    };
    if let Err(e) = result {
        eprintln!("autostart: {e}");
    }
}

async fn run_check(app: &AppHandle) {
    let ctx = app.state::<AppCtx>();
    if ctx.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let _guard = RunningGuard(&ctx.running);
    let started = {
        let mut snapshot = lock(&ctx.snapshot);
        snapshot.checking = true;
        snapshot.clone()
    };
    let _ = app.emit(SNAPSHOT_EVENT, &started);

    let settings = ctx.settings();
    let notifier = TauriNotifier { app: app.clone() };
    let snapshot = {
        let mut state = ctx.state.lock().await;
        let snapshot = Monitor::new()
            .run_cycle(&settings, &mut state, &notifier, FETCH_TIMEOUT)
            .await;
        if let Err(e) = store::save_state(&ctx.dir, &state) {
            eprintln!("save state: {e}");
        }
        snapshot
    };
    *lock(&ctx.snapshot) = snapshot.clone();
    let unreachable = snapshot.repos.iter().filter(|r| r.error.is_some()).count();
    tray::set_tooltip(app, &tray::tooltip(settings.language, unreachable));
    drop(_guard);
    let _ = app.emit(SNAPSHOT_EVENT, &snapshot);
}

/// Starts a check in the background; no-op if one is already running.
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
    tray::apply_visibility(&app, new.tray_visible);
    if changes.language {
        tray::set_language(&app, new.language);
    }
    if changes.autostart {
        apply_autostart(&app, new.launch_at_login);
    }
    if changes.timer {
        restart_timer(&app);
    }
    if changes.workspaces {
        spawn_check(&app);
    }
    Ok(new)
}

#[tauri::command]
fn get_snapshot(ctx: State<'_, AppCtx>) -> Snapshot {
    lock(&ctx.snapshot).clone()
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
    let dir = app.path().app_config_dir()?;
    std::fs::create_dir_all(&dir)?;
    let first_run = !store::has_settings(&dir);
    let settings = store::load_settings(&dir);
    if first_run {
        store::save_settings(&dir, &settings)?;
        if settings.launch_at_login {
            apply_autostart(&handle, true);
        }
    }
    let state = store::load_state(&dir);
    app.manage(AppCtx::new(dir, settings.clone(), state));

    tray::create(&handle, settings.language)?;
    tray::apply_visibility(&handle, settings.tray_visible);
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
        .plugin(tauri_plugin_notification::init())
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
            language: model::Language::Pl,
            launch_at_login: false,
            ..Settings::default()
        };
        assert_eq!(
            settings_changes(&old, &new),
            SettingsChanges {
                timer: true,
                workspaces: true,
                language: true,
                autostart: true,
            }
        );
        let theme_only = Settings {
            theme: Some(model::Theme::Dark),
            ..Settings::default()
        };
        assert_eq!(
            settings_changes(&old, &theme_only),
            SettingsChanges::default()
        );
    }
}
