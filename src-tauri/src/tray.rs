use crate::model::Language;
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow, Wry};
use tauri_plugin_positioner::{Position, WindowExt};

pub const TRAY_ID: &str = "main";
pub const WINDOW_LABEL: &str = "main";
const APP_NAME: &str = "Git Events Monitor";

const MENU_OPEN: &str = "open";
const MENU_CHECK_NOW: &str = "check_now";
const MENU_SETTINGS: &str = "settings";
const MENU_QUIT: &str = "quit";

/// Blur events this soon after showing the window are ignored (focus flicker
/// right after a tray click).
pub const SHOW_GRACE: Duration = Duration::from_millis(500);
/// A tray click this soon after the window was hidden by blur does not reopen it:
/// clicking the icon of an open window first blurs (hides) it, then clicks.
pub const REOPEN_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuLabels {
    pub open: &'static str,
    pub check_now: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
}

pub fn menu_labels(lang: Language) -> MenuLabels {
    match lang {
        Language::En => MenuLabels {
            open: "Open",
            check_now: "Check now",
            settings: "Settings",
            quit: "Quit",
        },
        Language::Pl => MenuLabels {
            open: "Otwórz",
            check_now: "Sprawdź teraz",
            settings: "Ustawienia",
            quit: "Zakończ",
        },
    }
}

/// Tray tooltip, with the number of unreachable repos when there are any.
pub fn tooltip(lang: Language, unreachable: usize) -> String {
    if unreachable == 0 {
        return APP_NAME.to_string();
    }
    match lang {
        Language::En => format!("{APP_NAME} - {unreachable} unreachable"),
        Language::Pl => format!("{APP_NAME} - niedostępne: {unreachable}"),
    }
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

fn build_menu(app: &AppHandle, lang: Language) -> tauri::Result<Menu<Wry>> {
    let l = menu_labels(lang);
    let open = MenuItem::with_id(app, MENU_OPEN, l.open, true, None::<&str>)?;
    let check = MenuItem::with_id(app, MENU_CHECK_NOW, l.check_now, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, MENU_SETTINGS, l.settings, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, l.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &check, &settings, &separator, &quit])
}

pub fn create(app: &AppHandle, lang: Language) -> tauri::Result<TrayIcon> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .icon_as_template(true)
        .tooltip(APP_NAME)
        .menu(&build_menu(app, lang)?)
        .show_menu_on_left_click(false)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(on_tray_icon_event)
        .build(app)
}

/// Rebuilds the tray menu with labels in the given language.
pub fn set_language(app: &AppHandle, lang: Language) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(menu) = build_menu(app, lang) {
        let _ = tray.set_menu(Some(menu));
    }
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

/// Shows and focuses the main window: below the tray icon when the tray is
/// visible (and its position is known), centered otherwise.
pub fn show_window(app: &AppHandle) {
    let Some(window) = main_window(app) else {
        return;
    };
    let ctx = app.try_state::<crate::AppCtx>();
    let tray_visible = ctx.as_ref().is_none_or(|c| c.settings().tray_visible);
    let positioned = tray_visible
        && window
            .move_window_constrained(Position::TrayBottomCenter)
            .is_ok();
    if !positioned {
        let _ = window.center();
    }
    if let Some(ctx) = ctx {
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
    fn menu_labels_follow_language() {
        assert_eq!(menu_labels(Language::En).open, "Open");
        assert_eq!(menu_labels(Language::En).check_now, "Check now");
        assert_eq!(menu_labels(Language::En).settings, "Settings");
        assert_eq!(menu_labels(Language::En).quit, "Quit");
        let pl = menu_labels(Language::Pl);
        assert_eq!(pl.open, "Otwórz");
        assert_eq!(pl.check_now, "Sprawdź teraz");
        assert_eq!(pl.settings, "Ustawienia");
        assert_eq!(pl.quit, "Zakończ");
    }

    #[test]
    fn tooltip_shows_unreachable_count() {
        assert_eq!(tooltip(Language::En, 0), "Git Events Monitor");
        assert_eq!(
            tooltip(Language::En, 3),
            "Git Events Monitor - 3 unreachable"
        );
        assert_eq!(
            tooltip(Language::Pl, 2),
            "Git Events Monitor - niedostępne: 2"
        );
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
