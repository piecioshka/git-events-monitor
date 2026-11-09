use crate::model::{WindowHeight, WindowWidth};
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, WebviewWindow, Wry};
use tauri_plugin_positioner::{Position, WindowExt};

pub const TRAY_ID: &str = "main";
pub const WINDOW_LABEL: &str = "main";
/// Room left for the menu bar and the gap under it.
const SCREEN_MARGIN: f64 = 80.0;
const APP_NAME: &str = "Git Events Monitor";

const MENU_OPEN: &str = "open";
const MENU_CHECK_NOW: &str = "check_now";
const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

const LABEL_REFRESH: &str = "Refresh";
const LABEL_REFRESHING: &str = "Refreshing…";

/// The menu item that starts a check, kept to show the running state on it.
struct RefreshItem(MenuItem<Wry>);

/// Blur events this soon after showing the window are ignored (focus flicker
/// right after a tray click).
pub const SHOW_GRACE: Duration = Duration::from_millis(500);
/// A tray click this soon after the window was hidden by blur does not reopen it:
/// clicking the icon of an open window first blurs (hides) it, then clicks.
pub const REOPEN_DEBOUNCE: Duration = Duration::from_millis(300);

/// Tray tooltip, with the number of unreachable repos when there are any.
pub fn tooltip(unreachable: usize) -> String {
    if unreachable == 0 {
        return APP_NAME.to_string();
    }
    format!("{APP_NAME} - {unreachable} unreachable")
}

/// Whether a blur event should hide the window.
pub fn should_hide_on_blur(dialog_open: bool, shown_at: Option<Instant>, now: Instant) -> bool {
    if dialog_open {
        return false;
    }
    match shown_at {
        Some(at) => now.saturating_duration_since(at) >= SHOW_GRACE,
        None => true,
    }
}

/// Whether a tray click on a hidden window should show it.
pub fn should_show_on_click(hidden_by_blur_at: Option<Instant>, now: Instant) -> bool {
    match hidden_by_blur_at {
        Some(at) => now.saturating_duration_since(at) >= REOPEN_DEBOUNCE,
        None => true,
    }
}

fn refresh_label(checking: bool) -> &'static str {
    if checking {
        LABEL_REFRESHING
    } else {
        LABEL_REFRESH
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let open = MenuItem::with_id(app, MENU_OPEN, "Open", true, None::<&str>)?;
    let check = MenuItem::with_id(
        app,
        MENU_CHECK_NOW,
        refresh_label(false),
        true,
        None::<&str>,
    )?;
    let settings = MenuItem::with_id(app, MENU_SETTINGS, "Settings", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, "Quit", true, None::<&str>)?;
    app.manage(RefreshItem(check.clone()));
    Menu::with_items(app, &[&open, &check, &settings, &separator, &quit])
}

/// Shows a running check on the tray menu: new label, item disabled.
pub fn set_checking(app: &AppHandle, checking: bool) {
    if let Some(item) = app.try_state::<RefreshItem>() {
        let _ = item.0.set_text(refresh_label(checking));
        let _ = item.0.set_enabled(!checking);
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<TrayIcon> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .icon_as_template(true)
        .tooltip(APP_NAME)
        .menu(&build_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(on_tray_icon_event)
        .build(app)
}

pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

/// Tray visible: menu bar only (Accessory). Hidden: Dock icon (Regular).
pub fn apply_visibility(app: &AppHandle, visible: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_visible(visible);
    }
    #[cfg(target_os = "macos")]
    {
        let policy = if visible {
            tauri::ActivationPolicy::Accessory
        } else {
            tauri::ActivationPolicy::Regular
        };
        let _ = app.set_activation_policy(policy);
    }
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(WINDOW_LABEL)
}

/// Under the tray icon, or centered when the icon is hidden or not yet known.
fn place_window(app: &AppHandle, window: &WebviewWindow) {
    let tray_visible = app
        .try_state::<crate::AppCtx>()
        .is_none_or(|c| c.settings().tray_visible);
    let positioned = tray_visible
        && window
            .move_window_constrained(Position::TrayBottomCenter)
            .is_ok();
    if !positioned {
        let _ = window.center();
    }
}

/// Keeps the window on a screen shorter than the chosen height.
fn fit_height(wanted: f64, screen_height: Option<f64>) -> f64 {
    screen_height.map_or(wanted, |height| wanted.min(height - SCREEN_MARGIN))
}

fn screen_height(window: &WebviewWindow) -> Option<f64> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    Some(
        monitor
            .size()
            .to_logical::<f64>(monitor.scale_factor())
            .height,
    )
}

/// Resizes the window; an open window moves too, to stay under the tray icon.
pub fn apply_size(app: &AppHandle, width: WindowWidth, height: WindowHeight) {
    let Some(window) = main_window(app) else {
        return;
    };
    let height = fit_height(height.pixels(), screen_height(&window));
    let _ = window.set_size(LogicalSize::new(width.pixels(), height));
    if window.is_visible().unwrap_or(false) {
        place_window(app, &window);
    }
}

/// Shows and focuses the main window: below the tray icon when the tray is
/// visible (and its position is known), centered otherwise.
pub fn show_window(app: &AppHandle) {
    let Some(window) = main_window(app) else {
        return;
    };
    place_window(app, &window);
    if let Some(ctx) = app.try_state::<crate::AppCtx>() {
        ctx.mark_shown();
        ctx.reset_dialog_open();
    }
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn hide_window(app: &AppHandle) {
    if let Some(ctx) = app.try_state::<crate::AppCtx>() {
        ctx.reset_dialog_open();
    }
    if let Some(window) = main_window(app) {
        let _ = window.hide();
    }
}

fn toggle_window(app: &AppHandle) {
    let Some(window) = main_window(app) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        hide_window(app);
        return;
    }
    let hidden_at = app
        .try_state::<crate::AppCtx>()
        .and_then(|c| c.hidden_by_blur_at());
    if should_show_on_click(hidden_at, Instant::now()) {
        show_window(app);
    }
}

fn on_tray_icon_event(tray: &TrayIcon, event: TrayIconEvent) {
    let app = tray.app_handle();
    tauri_plugin_positioner::on_tray_event(app, &event);
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        ..
    } = event
    {
        toggle_window(app);
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    match event.id().as_ref() {
        MENU_OPEN => show_window(app),
        MENU_CHECK_NOW => crate::spawn_check(app),
        MENU_SETTINGS => {
            show_window(app);
            let _ = app.emit("navigate", "settings");
        }
        MENU_QUIT => app.exit(0),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_screen_limits_the_window_height() {
        assert_eq!(fit_height(900.0, Some(1117.0)), 900.0);
        assert_eq!(fit_height(900.0, Some(800.0)), 720.0);
        assert_eq!(fit_height(900.0, None), 900.0);
    }

    #[test]
    fn startup_window_size_matches_the_default_mode() {
        let conf: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let window = &conf["app"]["windows"][0];
        assert_eq!(
            window["width"].as_f64(),
            Some(WindowWidth::default().pixels())
        );
        assert_eq!(
            window["height"].as_f64(),
            Some(WindowHeight::default().pixels())
        );
    }

    #[test]
    fn refresh_label_follows_the_running_check() {
        assert_eq!(refresh_label(false), "Refresh");
        assert_eq!(refresh_label(true), "Refreshing…");
    }

    #[test]
    fn tooltip_shows_unreachable_count() {
        assert_eq!(tooltip(0), "Git Events Monitor");
        assert_eq!(tooltip(3), "Git Events Monitor - 3 unreachable");
    }

    #[test]
    fn blur_is_ignored_while_dialog_open_or_right_after_show() {
        let now = Instant::now();
        assert!(should_hide_on_blur(false, None, now));
        assert!(!should_hide_on_blur(true, None, now));
        let just_shown = now.checked_sub(Duration::from_millis(100));
        assert!(!should_hide_on_blur(false, just_shown, now));
        let shown_long_ago = now.checked_sub(Duration::from_secs(2));
        assert!(should_hide_on_blur(false, shown_long_ago, now));
        assert!(!should_hide_on_blur(true, shown_long_ago, now));
    }

    #[test]
    fn click_right_after_blur_hide_does_not_reopen() {
        let now = Instant::now();
        assert!(should_show_on_click(None, now));
        let just_hidden = now.checked_sub(Duration::from_millis(50));
        assert!(!should_show_on_click(just_hidden, now));
        let hidden_long_ago = now.checked_sub(Duration::from_secs(1));
        assert!(should_show_on_click(hidden_long_ago, now));
    }
}
