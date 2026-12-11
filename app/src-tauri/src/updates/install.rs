//! Installing an update with Tauri's updater, as a release build has it. Whether the offered version may be
//! installed, and how its download's progress is told, are `updates.rs`'s, unit-tested.

use tauri::{AppHandle, Runtime, ipc::Channel};

use super::check::updater;
use super::{Progress, UpdateProgress, installable};
use crate::commands::AppError;

/// Download the newer version, check its signature and install it: only on the user's click. The page hears how it
/// goes on `progress`, and restarts the app with `restart_app` once it returns `true`. Nothing to install (up to date
/// since the check, or a build without updates) is not an error: it returns `false`.
///
/// The restart is a command of its own (T-526): the install used to restart the app itself, from this command's
/// thread, and on macOS 0.35.0 stayed open on the old version instead.
///
/// # Errors
/// The download fails, its signature doesn't verify, or it can't be installed; the running app stays as it is.
#[tauri::command]
#[specta::specta]
pub async fn install_update<R: Runtime>(
    app: AppHandle<R>,
    progress: Channel<UpdateProgress>,
) -> Result<bool, AppError> {
    let failed = |e: tauri_plugin_updater::Error| AppError::Failed(e.to_string());
    let Some(updater) = updater(&app)? else {
        return Ok(false);
    };
    let Some(update) = updater.check().await.map_err(failed)? else {
        return Ok(false);
    };
    installable(&update.current_version, &update.version).map_err(AppError::Failed)?;
    let mut download = Progress::new();
    update
        .download_and_install(
            |len, total| {
                if let Some(message) = download.chunk(len, total) {
                    let _ = progress.send(message);
                }
            },
            || {
                let _ = progress.send(UpdateProgress::Installing);
            },
        )
        .await
        .map_err(failed)?;
    Ok(true)
}
