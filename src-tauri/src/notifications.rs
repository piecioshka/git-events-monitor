//! macOS notifications that can report a click. The Tauri plugin goes through
//! `notify-rust`, which never asks macOS to report a click on a plain notification.

use mac_notification_sys::{set_application, Notification, NotificationResponse};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A notification with a link keeps a thread until it is clicked or goes away.
/// Beyond this many, new ones are shown without waiting for a click.
const MAX_WAITING: usize = 32;

static WAITING: AtomicUsize = AtomicUsize::new(0);

/// Takes a waiting slot; false when all of them are in use.
fn try_acquire(counter: &AtomicUsize, limit: usize) -> bool {
    if counter.fetch_add(1, Ordering::SeqCst) < limit {
        return true;
    }
    counter.fetch_sub(1, Ordering::SeqCst);
    false
}

/// Must run before the first notification.
pub fn init(identifier: &str) {
    // A development binary has no bundle of its own to send notifications from.
    let application = if cfg!(debug_assertions) {
        "com.apple.Terminal"
    } else {
        identifier
    };
    let _ = set_application(application);
}

/// Shows a notification from its own thread; `on_click` gets `url` after a click.
pub fn show<F>(title: String, body: String, url: Option<String>, on_click: F)
where
    F: FnOnce(&str) + Send + 'static,
{
    std::thread::spawn(move || {
        let waits = url.is_some() && try_acquire(&WAITING, MAX_WAITING);
        let mut notification = Notification::new();
        notification
            .title(&title)
            .message(&body)
            .wait_for_click(waits);
        let response = notification.send();
        if waits {
            WAITING.fetch_sub(1, Ordering::SeqCst);
        }
        if let (Ok(NotificationResponse::Click), Some(url)) = (response, url) {
            on_click(&url);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waiting_slots_run_out_at_the_limit() {
        let counter = AtomicUsize::new(0);
        assert!(try_acquire(&counter, 2));
        assert!(try_acquire(&counter, 2));
        assert!(!try_acquire(&counter, 2));
        assert_eq!(counter.load(Ordering::SeqCst), 2);
    }
}
