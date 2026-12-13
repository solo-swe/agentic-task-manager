//! The system's own menu items (Undo, Copy, Hide, …), made by Tauri for the native menu ([`super::native`]): an
//! adapter, as that file is, run by the app started by hand (ATM-997).

use tauri::menu::PredefinedMenuItem;
use tauri::{AppHandle, Runtime};

use super::{APP_NAME, SystemItem};

/// The system's item `item`.
///
/// # Errors
/// When Tauri can't make it.
pub fn predefined<R: Runtime>(
    app: &AppHandle<R>,
    item: SystemItem,
) -> tauri::Result<PredefinedMenuItem<R>> {
    use SystemItem as S;
    match item {
        S::Undo => PredefinedMenuItem::undo(app, None),
        S::Redo => PredefinedMenuItem::redo(app, None),
        S::Cut => PredefinedMenuItem::cut(app, None),
        S::Copy => PredefinedMenuItem::copy(app, None),
        S::Paste => PredefinedMenuItem::paste(app, None),
        S::SelectAll => PredefinedMenuItem::select_all(app, None),
        S::Services => PredefinedMenuItem::services(app, None),
        S::Hide => PredefinedMenuItem::hide(app, Some(&format!("Hide {APP_NAME}"))),
        S::HideOthers => PredefinedMenuItem::hide_others(app, None),
        S::ShowAll => PredefinedMenuItem::show_all(app, None),
        S::Minimize => PredefinedMenuItem::minimize(app, None),
        S::Zoom => PredefinedMenuItem::maximize(app, Some("Zoom")),
        S::Fullscreen => PredefinedMenuItem::fullscreen(app, None),
    }
}
