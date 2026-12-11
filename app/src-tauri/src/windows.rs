//! The app's windows (T-511, docs/app-desktop-ui-design.md §1a, §3): `main` and `window-<n>`, each one page with its
//! own subscriptions and links; the window in front (the last focused) is the one deep links and a second instance go
//! to. The page's commands about its window act on the window that calls them, never on one it names.

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, Runtime, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::commands::{AppError, AppState};
use crate::links::{SCHEME, link_address};

/// The window the app starts with.
pub const MAIN: &str = "main";
/// The label of every other window, before its number (the capability names them `window-*`).
pub const PREFIX: &str = "window-";
/// A window's title is at most this long: the tab's title, never a document.
const MAX_TITLE: usize = 200;

/// What the window has of the platform's own, so the page draws only the rest (§1a): it asks about features, not the
/// OS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
pub struct Shell {
    /// The system's menu bar has the app's menus (macOS): the page draws none.
    pub system_menu_bar: bool,
    /// The system draws the window's buttons over the page (macOS's traffic lights): the page leaves room for them;
    /// otherwise it draws its own (Windows and Linux, once their windows have no decorations, T-513).
    pub system_window_buttons: bool,
}

/// This platform's shell.
#[must_use]
pub const fn shell_of() -> Shell {
    Shell {
        system_menu_bar: cfg!(target_os = "macos"),
        system_window_buttons: cfg!(target_os = "macos"),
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
/// (the system's buttons over the page); on Windows and Linux no decorations, the page draws its own buttons, and
/// Windows 11 gives it rounded corners and a border with a shadow.
pub fn dress<R: Runtime>(window: &WebviewWindow<R>) {
    if !shell_of().system_window_buttons {
        let _ = window.set_decorations(false);
        let _ = window.set_shadow(true);
    }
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

/// The window in front, or a new one when none is open (`main` again if it is gone).
pub fn front_or_new<R: Runtime>(app: &AppHandle<R>) -> Option<WebviewWindow<R>> {
    front(app).or_else(|| {
        let state = app.state::<AppState>();
        let label = if app.get_webview_window(MAIN).is_none() {
            MAIN.to_owned()
        } else {
            state.new_window_label()
        };
        build_window(app, &label).ok()
    })
}

/// Bring `window` to the front.
pub fn focus<R: Runtime>(window: &WebviewWindow<R>) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

fn failed(e: &tauri::Error) -> AppError {
    AppError::Failed(e.to_string())
}

/// Minimize the calling window (the page's button, on Windows and Linux).
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn minimize<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    window.minimize().map_err(|e| failed(&e))
}

/// Maximize the calling window, or restore it when it is maximized (the page's button, a double click on its bars):
/// Tauri has no toggle.
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn toggle_maximize<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    if window.is_maximized().map_err(|e| failed(&e))? {
        window.unmaximize()
    } else {
        window.maximize()
    }
    .map_err(|e| failed(&e))
}

/// Close the calling window, as a click on the system's close button would (its close handling runs).
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn close_window<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    window.close().map_err(|e| failed(&e))
}

/// Start dragging the calling window (a mouse-down on its bars outside their controls): the app's own command, as
/// Tauri's drag region needs a core permission the page doesn't have (I25).
///
/// # Errors
/// When the window can't.
#[tauri::command]
#[specta::specta]
pub async fn start_dragging<R: Runtime>(window: WebviewWindow<R>) -> Result<(), AppError> {
    window.start_dragging().map_err(|e| failed(&e))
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
    Ok(window.set_title(&title_of(&title))?)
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
mod tests {
    use super::*;

    #[test]
    fn the_shell_is_the_platforms() {
        let shell = shell_of();
        assert_eq!(shell.system_menu_bar, cfg!(target_os = "macos"));
        assert_eq!(shell.system_window_buttons, cfg!(target_os = "macos"));
    }

    #[test]
    fn a_title_has_no_control_characters_and_a_limit() {
        assert_eq!(title_of("atm (2)"), "atm (2)");
        assert_eq!(title_of("a\nb\u{7}c"), "abc");
        assert_eq!(title_of(&"x".repeat(500)).chars().count(), MAX_TITLE);
        assert_eq!(title_of(""), "");
        // At the limit it is whole, counted in characters, not bytes; control characters don't count towards it
        let at_limit = "ü".repeat(MAX_TITLE);
        assert_eq!(title_of(&at_limit), at_limit);
        assert_eq!(title_of(&format!("\n{at_limit}")), at_limit);
        assert_eq!(title_of(&format!("{at_limit}x")), at_limit);
    }

    /// A mock app with the app's state (its workspaces, of an atm of memory parts with nothing in it) and the given
    /// windows.
    fn app_with(windows: &[&str]) -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_builder()
            .manage(AppState::new(
                atm_lib::runtime::MemoryRuntime::default().workspaces(),
            ))
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("the mock app");
        for label in windows {
            WebviewWindowBuilder::new(&app, *label, WebviewUrl::default())
                .build()
                .expect("a window");
        }
        app
    }

    /// The window in front is the one focused last while it is open, else `main`, else any; none without a window
    #[test]
    fn the_window_in_front_is_the_last_focused_still_open() {
        let front_of = |app: &tauri::App<tauri::test::MockRuntime>| {
            front(app.handle()).map(|w| w.label().to_owned())
        };
        assert_eq!(front_of(&app_with(&[])), None);
        let app = app_with(&[MAIN, "window-1"]);
        assert_eq!(front_of(&app).as_deref(), Some(MAIN), "nothing focused yet");
        app.state::<AppState>().focused("window-1");
        assert_eq!(front_of(&app).as_deref(), Some("window-1"));
        app.state::<AppState>().focused("window-9");
        assert_eq!(
            front_of(&app).as_deref(),
            Some(MAIN),
            "the one focused is gone"
        );
        let others = app_with(&["window-3"]);
        assert_eq!(front_of(&others).as_deref(), Some("window-3"), "no main");
    }

    /// With no window open, a link or a second instance gets a new `main`
    #[test]
    fn with_no_window_open_main_is_made_again() {
        let app = app_with(&[]);
        let window = front_or_new(app.handle()).expect("a window");
        assert_eq!(window.label(), MAIN);
        assert!(app.get_webview_window(MAIN).is_some());
        // Now there is one: it is the one in front, no other is made
        let again = front_or_new(app.handle()).expect("a window");
        assert_eq!(again.label(), MAIN);
        assert_eq!(app.webview_windows().len(), 1);
    }

    /// `open_window` checks its address before it makes anything; a page's address waits for the new window's page
    #[test]
    fn a_new_window_opens_at_a_checked_address_only() {
        let app = app_with(&[MAIN]);
        let open = |address: &str| {
            tauri::async_runtime::block_on(open_window(
                app.handle().clone(),
                app.state::<AppState>(),
                address.to_owned(),
            ))
        };
        for refused in ["/api/v2/workspaces", "https://example.com", ""] {
            assert!(
                matches!(open(refused), Err(AppError::Invalid(_))),
                "{refused}"
            );
        }
        assert_eq!(app.webview_windows().len(), 1, "no window for a refusal");
        assert_eq!(open("/projects/abc/list?task=T-1"), Ok(()));
        assert!(app.get_webview_window("window-1").is_some());
        let state = app.state::<AppState>();
        assert_eq!(
            state
                .links()
                .subscribe("window-1", tauri::ipc::Channel::new(|_| Ok(())))
                .as_deref(),
            Some("/projects/abc/list?task=T-1")
        );
        // The refusals took no label
        assert_eq!(state.new_window_label(), "window-2");
    }

    /// The page's window buttons and title each reach its window; the shell is the platform's
    #[test]
    fn the_pages_window_commands_reach_its_window() {
        use tauri::async_runtime::block_on;
        let app = app_with(&[MAIN]);
        let window = app.get_webview_window(MAIN).expect("main");
        assert_eq!(block_on(minimize(window.clone())), Ok(()));
        focus(&window);
        assert_eq!(block_on(toggle_maximize(window.clone())), Ok(()));
        assert_eq!(block_on(start_dragging(window.clone())), Ok(()));
        assert_eq!(block_on(set_title(window.clone(), "a\nb".into())), Ok(()));
        assert_eq!(shell(), shell_of());
        assert_eq!(block_on(close_window(window)), Ok(()));
    }

    #[test]
    fn a_window_opens_only_at_one_of_the_dashboards_pages() {
        for (address, page) in [
            ("/projects/abc/list?task=T-1", "/projects/abc/list?task=T-1"),
            ("/w/work/board", "/w/work/board"),
            ("/", "/"),
        ] {
            assert_eq!(page_address(address).as_deref(), Some(page), "{address}");
        }
        for address in [
            "projects/abc",
            "//example.com/projects",
            "/api/v2/workspaces",
            "/projects/../api",
            "https://example.com",
            "/projects/abc#x",
            "",
        ] {
            assert_eq!(page_address(address), None, "{address}");
        }
    }
}
