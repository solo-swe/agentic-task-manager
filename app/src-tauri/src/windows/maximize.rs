use tauri::{Runtime, WebviewWindow};

use crate::commands::AppError;

/// Maximize the calling window, or restore it when it is maximized (the page's button, a double click on its bars):
/// Tauri has no toggle.
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn toggle_maximize<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    if window.is_maximized()? {
        window.unmaximize()?;
    } else {
        window.maximize()?;
    }
    Ok(())
}
