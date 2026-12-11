//! The system's folder dialog, for Add project: shown by the dialog plugin over the window that asks, on the system's
//! windows, which Tauri's mock runtime hasn't. What is done with the folder picked is `add_workspace_project`'s,
//! unit-tested.

use tauri::Runtime;

use crate::commands::AppError;

/// The folder the user picks in the system's folder dialog, over the window that asks, for Add project: its path, or
/// none when they cancel. It only reads the user's choice: the page hands the path to `add_workspace_project`, which
/// checks it. The dialog plugin is used from Rust only; the page has no permission of its own (I25).
///
/// # Errors
/// A pick that isn't a path on disk.
#[tauri::command]
#[specta::specta]
pub async fn choose_folder<R: Runtime>(
    window: tauri::WebviewWindow<R>,
) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    // An async command runs off the main thread, where the dialog's blocking call may wait for the user
    let picked = window
        .dialog()
        .file()
        .set_parent(&window)
        .set_title("Add a folder")
        .blocking_pick_folder();
    picked
        .map(|folder| {
            folder
                .into_path()
                .map(|path| path.to_string_lossy().into_owned())
                .map_err(|e| AppError::Failed(e.to_string()))
        })
        .transpose()
}
