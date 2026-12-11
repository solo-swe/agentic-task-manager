//! The atm app (T-455, docs/guides/tauri.md): the dashboard in a window of its own, on atm-lib as `atm serve` is.
//!
//! Its commands are in `commands`; tauri-specta writes their TypeScript types (`.generated/app/bindings.ts`, never
//! edited by hand). The window may call only the commands its capability lists (`capabilities/main.json`).

pub mod assets;
pub mod badge;
pub mod commands;
pub mod external;
pub mod links;
pub mod menu;
pub mod navigation;
pub mod session;
pub mod updates;
pub mod windows;

use tauri::Manager;

use badge::needs_you;
use session::{
    pinned_tabs, reload_window, restored_tabs, save_tabs, set_pinned_tabs, subscribe_pinned_tabs,
};

use commands::{
    AppState, agents_status, claims, connect_agents, document, file, list_projects,
    list_workspaces, logo, project_documents, project_stats, project_tasks, search,
    subscribe_links, subscribe_project, subscribe_working_copy, subscribe_workspace, unsubscribe,
    version, workspace_members, worktrees,
};
use commands::{
    add_inbox_item, decide_inbox_item, edit_inbox_item, inbox_asked, project_inbox,
    reply_inbox_item,
};
use commands::{
    add_review_comment, add_review_draft, close_review, create_review, list_review_drafts,
    poke_review, project_review, project_reviews, remove_review_draft, reply_to_review_comment,
    set_review_tasks, submit_review_decision, update_review_comment, update_review_draft,
};
use commands::{
    add_workspace_project, choose_folder, create_workspace, delete_workspace, edit_workspace,
    prune_workspace, remove_workspace_project, set_up_workspace_project,
};
use commands::{project_timeline, timeline};
use external::open_url;
use menu::{menu, menu_state, subscribe_menu};
use updates::{check_update, install_update, restart_app};
use windows::{
    close_window, minimize, open_window, set_title, shell, start_dragging, toggle_maximize,
};

/// `mutex`, locked: a lock a panicking thread left poisoned is taken as it is, as the app's state is never left half
/// changed by a panic (ATM-682: the one way the app locks).
pub(crate) fn locked<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A window's workspace as a page or the app's own file gives it (`menu_state`, a window's tabs): one that can't be a
/// workspace's ID, or isn't text, reads as none, as a malformed value does.
pub(crate) fn workspace_or_none<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<atm_common::WorkspaceId>, D::Error> {
    use serde::Deserialize;
    let given = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(given
        .as_ref()
        .and_then(serde_json::Value::as_str)
        .and_then(|w| atm_common::WorkspaceId::parse(w).ok()))
}

// What the app serves on its own `atm:` scheme (`assets`), embedded by build.rs
include!(concat!(env!("OUT_DIR"), "/atm_assets.rs"));

/// The app's commands, on the runtime `$runtime`: the one list, which [`commands`] gives Tauri and the TypeScript types
/// (each also in `build.rs`'s manifest and the main window's capability), and the IPC tests the mock runtime. A macro,
/// as specta's list can't be generic over the runtime.
macro_rules! app_commands {
    ($runtime:ty) => {
        tauri_specta::Builder::<$runtime>::new().commands(tauri_specta::collect_commands![
            version,
            list_workspaces,
            list_projects,
            workspace_members,
            search,
            project_tasks,
            project_stats,
            claims,
            worktrees,
            document,
            file,
            logo,
            project_reviews,
            project_review,
            subscribe_workspace::<$runtime>,
            subscribe_project::<$runtime>,
            subscribe_working_copy::<$runtime>,
            unsubscribe::<$runtime>,
            agents_status,
            connect_agents,
            create_review,
            close_review,
            set_review_tasks,
            submit_review_decision,
            add_review_comment,
            update_review_comment,
            reply_to_review_comment,
            poke_review,
            list_review_drafts,
            add_review_draft,
            update_review_draft,
            remove_review_draft,
            project_inbox,
            project_documents,
            add_inbox_item,
            edit_inbox_item,
            decide_inbox_item,
            reply_inbox_item,
            inbox_asked,
            project_timeline,
            timeline,
            create_workspace::<$runtime>,
            edit_workspace::<$runtime>,
            delete_workspace::<$runtime>,
            add_workspace_project::<$runtime>,
            set_up_workspace_project::<$runtime>,
            remove_workspace_project::<$runtime>,
            prune_workspace::<$runtime>,
            choose_folder::<$runtime>,
            subscribe_links::<$runtime>,
            check_update::<$runtime>,
            install_update::<$runtime>,
            restart_app::<$runtime>,
            shell,
            set_title::<$runtime>,
            open_window::<$runtime>,
            subscribe_menu::<$runtime>,
            menu::<$runtime>,
            menu_state::<$runtime>,
            minimize::<$runtime>,
            toggle_maximize::<$runtime>,
            close_window::<$runtime>,
            start_dragging::<$runtime>,
            save_tabs::<$runtime>,
            restored_tabs::<$runtime>,
            pinned_tabs,
            set_pinned_tabs::<$runtime>,
            subscribe_pinned_tabs::<$runtime>,
            reload_window::<$runtime>,
            needs_you::<$runtime>,
            open_url::<$runtime>,
        ])
    };
}

/// The app's commands, for Tauri and for the TypeScript types (each also in `build.rs`'s manifest and the main
/// window's capability).
#[must_use]
pub fn commands() -> tauri_specta::Builder<tauri::Wry> {
    app_commands!(tauri::Wry)
}

/// The app's commands on the mock runtime, for the tests that call them as the page does.
#[cfg(test)]
pub(crate) fn mock_commands() -> tauri_specta::Builder<tauri::test::MockRuntime> {
    app_commands!(tauri::test::MockRuntime)
}

/// Start the app: one instance (opening it again focuses the window in front), the user's registry in its state, the
/// `atm://` links it is opened with sent to the page of the window in front (T-459, T-511).
///
/// When atm's configuration can't be read, it says why instead, and stops ([`say_unreadable_configuration`]).
///
/// # Panics
/// When Tauri can't start (no window system, a broken build).
pub fn run() {
    let workspaces = match atm_lib::Workspaces::open() {
        Ok(workspaces) => workspaces,
        Err(error) => return say_unreadable_configuration(&error),
    };
    let commands = commands();
    // The single instance first, so a second instance stops before it sets anything up
    let first =
        tauri::Builder::default().plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = windows::front_or_new(app) {
                windows::focus(&window);
            }
        }));
    let app = with_plugins(first)
        .manage(AppState::new(workspaces))
        // Only the app's page calls the commands (ATM-677, audit A6): Tauri counts CompMD's frames as local too
        .invoke_handler(navigation::guarded(commands.invoke_handler()))
        // A window's page loading again (a reload) ends that page's subscriptions (T-506, T-511): it can't say so
        // itself; other windows' stay. Its links and menu channels too (ATM-677, audit A8), so a link sent meanwhile
        // waits for the new page
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Started {
                let state = webview.state::<AppState>();
                state.unwatch_window(webview.label());
                state.links().page_started(webview.label());
                state.menus().page_started(webview.label());
            }
        })
        .setup(move |app| {
            commands.mount_events(app);
            // The menus (T-512): macOS's menu bar; on Windows and Linux hidden, for the page to draw
            menu::refresh(app.handle());
            // The main window's frame for the page's title bar (T-513); new windows get theirs as they are made
            if let Some(window) = app.get_webview_window(windows::MAIN) {
                windows::dress(&window);
                app.state::<AppState>().session().opened(window.label());
            }
            // The windows as they were when the app last quit, with their tabs (T-518), from the app's data folder
            if let Ok(folder) = app.path().app_data_dir() {
                let screens: Vec<session::Screen> = app
                    .available_monitors()
                    .unwrap_or_default()
                    .iter()
                    .map(|m| session::Screen {
                        x: m.position().x,
                        y: m.position().y,
                        width: m.size().width,
                        height: m.size().height,
                    })
                    .collect();
                session::restore(app.handle(), folder.join(session::FILE), &screens);
            }
            Ok(())
        })
        .on_menu_event(|app, event| menu::chosen(app, event.id().as_ref()))
        .build(context())
        .expect("the atm app");
    app.run(|app, event| match event {
        // The window in front is the one links, a second instance and the menu go to; a closed one's subscriptions end
        tauri::RunEvent::WindowEvent { label, event, .. } => {
            let state = app.state::<AppState>();
            match event {
                tauri::WindowEvent::Focused(true) => {
                    let changed = state.front().as_deref() != Some(label.as_str());
                    state.focused(&label);
                    if changed {
                        menu::refresh(app);
                    }
                }
                // A window closed by the user (or its page's last tab) is forgotten; one destroyed as the app quits
                // is kept, to come back (T-518)
                tauri::WindowEvent::CloseRequested { .. } => state.session().closing(&label),
                tauri::WindowEvent::Destroyed => {
                    state.window_closed(&label);
                    if state.session().destroyed(&label) {
                        let _ = state.session().write();
                    }
                }
                tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_) => {
                    if let Some(frame) = app
                        .get_webview_window(&label)
                        .as_ref()
                        .and_then(session::frame_of)
                    {
                        state.session().framed(&label, frame);
                    }
                }
                _ => {}
            }
        }
        // The windows' last frames, as the app quits
        tauri::RunEvent::Exit => {
            let _ = app.state::<AppState>().session().write();
        }
        // macOS hands the app the links it is opened with (the scheme is in Info.plist), started by one or running
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Opened { urls } => {
            let Some(window) = windows::front_or_new(app) else {
                return;
            };
            let state = app.state::<AppState>();
            if urls
                .iter()
                .any(|url| state.links().open(window.label(), url.as_str()))
            {
                windows::focus(&window);
            }
        }
        _ => {}
    });
}

/// atm's configuration can't be read (ADR-013): every command reads the workspaces it keeps, so the app opens no
/// window. It says why in the system's message box, and stops when that is dismissed.
fn say_unreadable_configuration(error: &atm_common::Error) {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    eprintln!("atm-app: {error}");
    let message = format!("atm's configuration can't be read, so the app can't start.\n\n{error}");
    let mut context = context();
    context.config_mut().app.windows.clear();
    let shown = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let handle = app.handle().clone();
            app.dialog()
                .message(message)
                .title("Agentic Task Manager")
                .kind(MessageDialogKind::Error)
                .show(move |_| handle.exit(1));
            Ok(())
        })
        .run(context);
    if let Err(error) = shown {
        eprintln!("atm-app: {error}");
    }
}

/// The plugins and schemes the app starts with, after the single instance: the same in the tests, which build the
/// app's context with them, so a plugin that can't start (its configuration, T-483) fails a test, not the app.
fn with_plugins<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        // Every webview loads only the app's own origins (ATM-677, audit A6, A10)
        .plugin(navigation::plugin())
        // CompMD's bundle (the sandbox's frames, the packs' modules), embedded by build.rs, on a scheme of its own,
        // `compmd:`, so the frames keep their own policy and origin; the plugin gives the page that origin (ADR-006)
        .plugin(tauri_plugin_compmd::init(
            tauri_plugin_compmd::include_bundle!(),
        ))
        // What atm ships for its page itself (CompMD's processor and its WebAssembly) on `atm:`
        .register_uri_scheme_protocol(assets::SCHEME, |_context, request| {
            let response = assets::respond(ATM_ASSETS, request.method(), request.uri().path());
            if !response.status().is_success() {
                eprintln!(
                    "atm-app: {} {} {}",
                    response.status().as_u16(),
                    request.method(),
                    request.uri().path()
                );
            }
            response
        })
        // Its own updates (T-483), through the two commands in `updates`: the page has no permission of the plugin's.
        // The plugin reads `plugins.updater` in tauri.conf.json when it starts (the key, as `updates.rs` has it)
        .plugin(tauri_plugin_updater::Builder::new().build())
        // System notifications of what needs the user (T-520), sent by the app from Rust (`badge`): the page has no
        // permission of the plugin's
        .plugin(tauri_plugin_notification::init())
        // The page's external links in the user's browser (T-551), opened by the app's `open_url` after it checks them
        // (`external`): the page has no permission of the plugin's, and the plugin's own script, which would send the
        // page's link clicks to its command, is left out
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        // The system's folder dialog for Add project (ATM-844), shown by the app's `choose_folder`: the page has no
        // permission of the plugin's
        .plugin(tauri_plugin_dialog::init())
}

/// The app's context (`tauri.conf.json`, the capabilities, the dashboard's files), made once: it can be generated only
/// once in a crate.
fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
