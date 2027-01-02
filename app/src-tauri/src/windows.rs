use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, Runtime, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::commands::{AppError, AppState};
use crate::links::{SCHEME, link_address};

/// The window the app starts with.
pub const MAIN: &str = "main";
/// The label of every other window, before its number (the capability names them `window-*`).
pub const PREFIX: &str = "window-";
const MAX_TITLE: usize = 200;

/// What the window has of the platform's own, so the page draws only the rest (§1a): it asks about features, not the
/// OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct Shell {
    /// The system's menu bar has the app's menus (macOS): the page draws none.
    pub system_menu_bar: bool,
    /// The system draws the window's buttons over the page (macOS's traffic lights): the page leaves room for them;
    /// otherwise it draws its own (Linux, whose window has no decorations, T-513).
    pub system_window_buttons: bool,
    /// The system draws the window's title bar above the page (Windows, ATM-1026: its snap layouts come only with the
    /// system's maximize button): its buttons, dragging and a double click are the system's, so the page draws none
    /// and drags nothing; its menus and tabs keep their row.
    pub system_title_bar: bool,
}

/// This platform's shell.
#[must_use]
pub const fn shell_of() -> Shell {
    Shell {
        system_menu_bar: cfg!(target_os = "macos"),
        system_window_buttons: cfg!(target_os = "macos"),
        system_title_bar: cfg!(target_os = "windows"),
    }
}

/// A title the window can show: no control characters, at most `MAX_TITLE` characters.
#[must_use]
pub fn title_of(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE)
        .collect()
}

/// The window's title: `text` as [`title_of`] makes it, then `build` (a checkout's branch and commit, which the cargo
/// make targets that run the app pass) after a `·`, so a build of a branch doesn't pass for the published app.
#[must_use]
pub fn window_title(text: &str, build: Option<&str>) -> String {
    match build.filter(|label| !label.is_empty()) {
        None => title_of(text),
        Some(label) => format!("{} · {}", title_of(text), title_of(label)),
    }
}

/// `address` when it is one of the dashboard's pages (`/projects/abc/list?task=T-1`), checked as a deep link is
/// (`link_address`, T-459): else none.
#[must_use]
pub fn page_address(address: &str) -> Option<String> {
    let rest = address.strip_prefix('/')?;
    link_address(&format!("{SCHEME}://{rest}"))
}

/// A new window labeled `label`, as the main window is configured (`tauri.conf.json`), on the dashboard's page.
///
/// # Errors
/// When Tauri can't make it.
pub fn build_window<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
) -> tauri::Result<WebviewWindow<R>> {
    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == MAIN)
        .cloned();
    let window = match config {
        Some(mut config) => {
            label.clone_into(&mut config.label);
            WebviewWindowBuilder::from_config(app, &config)?.build()
        }
        None => {
            WebviewWindowBuilder::new(app, label, WebviewUrl::App("tasks-dashboard.html".into()))
                .build()
        }
    }?;
    dress(&window);
    app.state::<AppState>().session().opened(label);
    Ok(window)
}

/// The window's frame as the page's title bar wants it (T-513, §2): on macOS the configuration's overlay title bar
/// (the system's buttons over the page); on Windows the system's title bar, the configuration's decorations kept
/// (ATM-1026); on Linux no decorations, the page draws its own buttons.
pub fn dress<R: Runtime>(window: &WebviewWindow<R>) {
    if page_draws_frame(shell_of()) {
        let _ = window.set_decorations(false);
        let _ = window.set_shadow(true);
    }
}

/// Whether the page draws the window's frame (its buttons, and drags it), the system drawing none of it.
#[must_use]
pub const fn page_draws_frame(shell: Shell) -> bool {
    !shell.system_window_buttons && !shell.system_title_bar
}

/// The window in front: the last focused, else `main`, else any; none when no window is open.
pub fn front<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    let state = app.state::<AppState>();
    state
        .front()
        .and_then(|label| app.get_webview_window(&label))
        .or_else(|| app.get_webview_window(MAIN))
        .or_else(|| app.webview_windows().into_values().next())
}

/// The window in front, or `main` made again when no window is open ([`front`] finds any that is).
pub fn front_or_new<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    front(app).or_else(|| build_window(app, MAIN).ok())
}

/// Bring `window` to the front.
pub fn focus<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

/// Minimize the calling window (the page's button, on Windows and Linux).
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn minimize<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    Ok(window.minimize()?)
}

/// Maximizing or restoring a window (`toggle_maximize`).
pub mod maximize;

/// Close the calling window, as a click on the system's close button would (its close handling runs).
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn close_window<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    Ok(window.close()?)
}

/// Print the calling window's page through the system's print dialog, whose Save as PDF makes a file (the document
/// viewer's Print / Save as PDF, ATM-909): the page's own `window.print()` does nothing in `WKWebView`, and Tauri's
/// print is a core permission the page doesn't have (I25). What it prints is the page's to say, by its print styles.
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn print_window<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    Ok(window.print()?)
}

/// Start dragging the calling window (a mouse-down on its bars outside their controls): the app's own command, as
/// Tauri's drag region needs a core permission the page doesn't have (I25).
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn start_dragging<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    Ok(window.start_dragging()?)
}

/// What the calling window has of the platform's own (§1a).
#[tauri::command]
#[specta::specta]
#[must_use]
pub fn shell() -> Shell {
    shell_of()
}

/// The calling window's title (the window switcher's, the taskbar's): the page's title, as it sets
/// `document.title`.
///
/// # Errors
/// When the window can't take it.
#[tauri::command]
#[specta::specta]
pub async fn set_title<R: Runtime>(
    window: WebviewWindow<R>,
    title: String,
) -> Result<(), AppError> {
    Ok(window.set_title(&window_title(&title, option_env!("ATM_BUILD")))?)
}

/// Open a new window at `address`, one of the dashboard's pages, checked as a deep link is; its page gets the address
/// when it subscribes to its links.
///
/// # Errors
/// An address that isn't one of the dashboard's pages; a window Tauri can't make.
#[tauri::command]
#[specta::specta]
pub async fn open_window<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    address: String,
) -> Result<(), AppError> {
    let address = page_address(&address)
        .ok_or_else(|| AppError::Invalid("not one of the dashboard's pages".into()))?;
    let label = state.new_window_label();
    state.links().send(&label, address);
    build_window(&app, &label)?;
    Ok(())
}

#[cfg(test)]
mod tests;
