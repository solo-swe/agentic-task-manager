//! Tauri's updater, as a release build has it (a debug build has none): built on the endpoint and the key of
//! `updates.rs`, and asked whether a newer version is published. What may be installed is `updates.rs`'s, unit-tested.

use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::{Updater, UpdaterExt};

use super::{ENDPOINT, PUBKEY, UpdateInfo};
use crate::commands::AppError;

/// The updater, when this build has one: a release build with the public key. A debug build never offers to replace
/// itself with a release.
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

/// Whether a newer version is published: it, or nothing (up to date, or a build without updates).
///
/// # Errors
/// The manifest can't be fetched or read.
#[tauri::command]
#[specta::specta]
pub async fn check_update<R: Runtime>(app: AppHandle<R>) -> Result<Option<UpdateInfo>, AppError> {
    let Some(updater) = updater(&app)? else {
        return Ok(None);
    };
    let update = updater
        .check()
        .await
        .map_err(|e| AppError::Failed(e.to_string()))?;
    Ok(update.map(|u| UpdateInfo {
        version: u.version,
        current_version: u.current_version,
        notes: u.body,
    }))
}
