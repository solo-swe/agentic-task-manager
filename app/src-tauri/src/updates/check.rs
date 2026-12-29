use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::{Updater, UpdaterExt};

use super::{ENDPOINT, PUBKEY, ReleaseStatus, UpdateInfo, status_of};
use crate::commands::AppError;

pub(super) fn updater<R: Runtime>(app: &AppHandle<R>) -> Result<Option<Updater>, AppError> {
    if cfg!(debug_assertions) {
        return Ok(None);
    }
    let failed = |e: tauri_plugin_updater::Error| AppError::Failed(e.to_string());
    let endpoint = Url::parse(ENDPOINT).map_err(|e| AppError::Failed(e.to_string()))?;
    let updater = app
        .updater_builder()
        .pubkey(PUBKEY)
        .endpoints(vec![endpoint])
        .map_err(failed)?
        .build()
        .map_err(failed)?;
    Ok(Some(updater))
}

/// Where the running app stands against the latest published release (ATM-908): a newer one to install, up to date,
/// or a build that doesn't update itself.
///
/// # Errors
/// The latest release's manifest can't be fetched or read, or its version isn't a release's.
#[tauri::command]
#[specta::specta]
pub async fn check_update<R: Runtime>(app: AppHandle<R>) -> Result<ReleaseStatus, AppError> {
    let current_version = app.package_info().version.to_string();
    let Some(updater) = updater(&app)? else {
        return Ok(ReleaseStatus::NotUpdatable { current_version });
    };
    let found = updater
        .check()
        .await
        .map_err(|e| AppError::Failed(format!("the latest release couldn’t be read: {e}")))?;
    let found = found.map(|u| UpdateInfo {
        version: u.version,
        current_version: u.current_version,
        notes: u.body,
    });
    status_of(&current_version, found).map_err(AppError::Failed)
}
