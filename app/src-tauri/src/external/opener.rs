//! The user's browser (or mail app), opened by Tauri's opener plugin, which the mock app hasn't, on a link
//! `external_url` let through: which links may be opened is `external.rs`'s, unit-tested.

use tauri::{AppHandle, Runtime};
use tauri_plugin_opener::OpenerExt;

use super::external_url;
use crate::commands::AppError;

/// Open `url`, one of the page's external links, in the user's browser (a `mailto:` one in their mail app), after
/// checking it (`external_url`).
///
/// # Errors
/// A URL `external_url` refuses; the system not opening it.
#[tauri::command]
#[specta::specta]
pub async fn open_url<R: Runtime>(app: AppHandle<R>, url: String) -> Result<(), AppError> {
    let url = external_url(&url)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|e| AppError::Failed(e.to_string()))
}
