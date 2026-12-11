//! The system's notifications, shown by the notification plugin, which Tauri's mock runtime hasn't. Which notices are
//! due is `badge.rs`'s, unit-tested.

use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;

/// Each of `notices` as a notification titled `title`; one the system won't show is left.
pub(super) fn show<R: Runtime>(app: &AppHandle<R>, title: &str, notices: Vec<String>) {
    for text in notices {
        let _ = app.notification().builder().title(title).body(text).show();
    }
}
