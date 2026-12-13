//! The restart into an update just installed, which Tauri's mock app can't do: it quits the process. The install is
//! `install.rs`'s.

use tauri::{AppHandle, Runtime};

/// Restart the app into the version just installed: the page calls it once `install_update` returned `true`. It asks
/// the app to quit as the user's Quit does (the windows' frames are written, the plugins' locks let go, the single
/// instance's among them) and starts it again only after that, not from a command's thread while the old app still
/// runs. It returns before the app quits; a page still there seconds later offers Restart Now again.
#[tauri::command]
#[specta::specta]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri hands a command its AppHandle by value"
)]
pub fn restart_app<R: Runtime>(app: AppHandle<R>) {
    app.request_restart();
}
