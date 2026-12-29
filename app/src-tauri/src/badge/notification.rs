use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;

pub(super) fn show<R: Runtime>(app: &AppHandle<R>, title: &str, notices: Vec<String>) {
    for text in notices {
        let _ = app.notification().builder().title(title).body(text).show();
    }
}
