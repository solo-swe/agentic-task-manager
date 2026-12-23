//! The quick add's system-wide shortcut (ATM-1173, docs/inbox-as-tasks-design.md §5.1): pressed anywhere, it brings the
//! window in front forward and opens the quick add there ([`MenuAction::QuickAdd`] on the page's menu channel, as a
//! menu item would). Settings shows it and changes it; it is kept in the app's data folder ([`FILE`]), Ctrl+Alt+Space
//! (⌃⌥Space on a Mac) until the user sets another. Only the app registers it, through the global-shortcut plugin: the
//! page has no permission of the plugin's.

use std::path::PathBuf;
use std::str::FromStr;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcut, Modifiers, Shortcut, ShortcutEvent, ShortcutState,
};

use crate::commands::{AppError, AppState};
use crate::menu::MenuAction;

/// The file in the app's data folder that keeps the shortcut, as its text (`control+alt+Space`).
pub const FILE: &str = "quick-add-shortcut";

/// The shortcut until the user sets another: Ctrl+Alt+Space, ⌃⌥Space on a Mac (⌘⇧I and ⌥⌘I are the browsers'
/// developer tools, Ctrl+Shift+Space switches input sources on some systems).
#[must_use]
pub fn default_shortcut() -> Shortcut {
    Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space)
}

/// The shortcut `text` names (`Control+Alt+Space`, `ctrl+shift+KeyK`: modifiers first, then one key, case ignored).
///
/// # Errors
/// `Invalid` when it names none.
pub fn parse(text: &str) -> Result<Shortcut, AppError> {
    Shortcut::from_str(text.trim()).map_err(|_| {
        AppError::Invalid(format!(
            "“{}” isn’t a shortcut: give one or more modifiers, then one key.",
            text.trim()
        ))
    })
}

/// The shortcut the file's `text` keeps: the default when it names none, as a malformed value reads as missing.
#[must_use]
pub fn read(text: &str) -> Shortcut {
    parse(text).unwrap_or_else(|_| default_shortcut())
}

/// The file and the shortcut it keeps.
#[derive(Default)]
struct ShortcutFile {
    /// The file, once the app knows its data folder
    path: Option<PathBuf>,
    /// The shortcut set; the default when none is
    shortcut: Option<Shortcut>,
}

/// The quick add's shortcut, kept for the next start.
#[derive(Default)]
pub struct QuickAdd {
    inner: Mutex<ShortcutFile>,
}

impl QuickAdd {
    /// Keep the shortcut in `path`, reading the one it has (the default when it has none, or can't be read). The
    /// shortcut.
    pub fn keep_in(&self, path: PathBuf) -> Shortcut {
        let shortcut =
            std::fs::read_to_string(&path).map_or_else(|_| default_shortcut(), |t| read(&t));
        let mut inner = crate::locked(&self.inner);
        inner.path = Some(path);
        inner.shortcut = Some(shortcut);
        shortcut
    }

    /// The shortcut now.
    #[must_use]
    pub fn shortcut(&self) -> Shortcut {
        crate::locked(&self.inner)
            .shortcut
            .unwrap_or_else(default_shortcut)
    }

    /// The shortcut is `shortcut` from now on: written to the file, when the app knows where.
    ///
    /// # Errors
    /// When the file can't be written: the shortcut stays as it was.
    pub fn set(&self, shortcut: Shortcut) -> std::io::Result<()> {
        let mut inner = crate::locked(&self.inner);
        if let Some(path) = &inner.path {
            path.parent().map_or(Ok(()), std::fs::create_dir_all)?;
            atm_common::home::write_private_atomic(path, &shortcut.to_string())?;
        }
        inner.shortcut = Some(shortcut);
        Ok(())
    }
}

/// The app as it starts: the shortcut read from the data folder `data` (none when the system names none) and
/// registered. One another app holds is told on stderr; Settings can set another.
pub fn start<R: Runtime>(app: &AppHandle<R>, data: Option<PathBuf>) {
    let state = app.state::<AppState>();
    let shortcut = match data {
        Some(folder) => state.quick_add().keep_in(folder.join(FILE)),
        None => state.quick_add().shortcut(),
    };
    if let Some(system) = app.try_state::<GlobalShortcut<R>>()
        && let Err(e) = system.register(shortcut)
    {
        eprintln!("atm-app: the quick add's shortcut {shortcut}: {e}");
    }
}

/// The shortcut was pressed: the window in front (a new one when none is open) comes forward, and its page opens the
/// quick add. Its release does nothing.
pub fn pressed<R: Runtime>(app: &AppHandle<R>, event: &ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    if let Some(window) = crate::windows::front_or_new(app) {
        crate::windows::focus(&window);
        app.state::<AppState>()
            .menus()
            .send(window.label(), MenuAction::QuickAdd);
    }
}

/// The quick add's shortcut, as its text (`control+alt+Space`), for Settings.
///
/// # Errors
/// None: a `Result`, as every async command with state is.
#[tauri::command]
#[specta::specta]
pub async fn quick_add_shortcut(state: State<'_, AppState>) -> Result<String, AppError> {
    Ok(state.quick_add().shortcut().to_string())
}

/// The quick add's shortcut is `shortcut` from now on (Settings): registered in place of the one before, and kept for
/// the next start. The shortcut set, as its text.
///
/// # Errors
/// `Invalid` when `shortcut` isn't one; `Refused` when the system won't register it (another app holds it), the one
/// before staying; `Failed` when it can't be kept.
#[tauri::command]
#[specta::specta]
pub async fn set_quick_add_shortcut<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    shortcut: String,
) -> Result<String, AppError> {
    let new = parse(&shortcut)?;
    let old = state.quick_add().shortcut();
    if new == old {
        return Ok(new.to_string());
    }
    let system = app.try_state::<GlobalShortcut<R>>();
    if let Some(system) = &system {
        let _ = system.unregister(old);
        if system.register(new).is_err() {
            let _ = system.register(old);
            return Err(AppError::Refused(
                "The system won’t give the app this shortcut: another app may use it. Choose another.".into(),
            ));
        }
    }
    if let Err(e) = state.quick_add().set(new) {
        if let Some(system) = &system {
            let _ = system.unregister(new);
            let _ = system.register(old);
        }
        return Err(e.into());
    }
    Ok(new.to_string())
}

#[cfg(test)]
mod tests;
