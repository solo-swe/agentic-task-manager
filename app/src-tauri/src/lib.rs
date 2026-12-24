//! The atm app (T-455, docs/guides/tauri.md): the dashboard in a window of its own, on atm-lib as `atm serve` is.
//!
//! Its commands are in `commands`; tauri-specta writes their TypeScript types (`.generated/app/bindings.ts`, never
//! edited by hand). The window may call only the commands its capability lists (`capabilities/main.json`).

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

pub mod assets;
pub mod badge;
pub mod commands;
pub mod external;
pub mod freeze;
pub mod links;
pub mod menu;
pub mod navigation;
pub mod quick_add;
pub mod session;
pub mod updates;
pub mod windows;

use tauri::Manager;

use badge::needs_you;
use session::{
    pinned_tabs, reload_window, restored_tabs, save_tabs, set_pinned_tabs, subscribe_pinned_tabs,
};

use commands::workspaces::folder_dialog::choose_folder;
use commands::{
    AppState, agents_status, claims, connect_agents, document, file, list_projects,
    list_workspaces, logo, project_clashes, project_documents, project_graph, project_history,
    project_releases, project_sprints, project_stats, project_sync, project_tally, project_task,
    project_tasks, project_work, search, subscribe_links, subscribe_project,
    subscribe_working_copy, subscribe_workspace, task_changes, unsubscribe, version,
    workspace_members, worktrees,
};
use commands::{
    add_machine, add_remote_projects, list_machines, machine_projects, machine_suggestions,
    remove_machine, rename_machine,
};
use commands::{
    add_review_comment, add_review_draft, close_review, create_review, list_review_drafts,
    poke_review, project_annotations, project_review, project_reviews, remove_review_draft,
    reopen_review, reply_to_review_comment, set_review_baseline, set_review_tasks,
    submit_review_decision, update_review_comment, update_review_draft,
};
use commands::{
    add_task, comment_on_task, edit_task, inbox_asked, move_task_status, redo_task,
    resolve_task_thread, settle_clash, undo_task,
};
use commands::{
    add_workspace_project, create_workspace, delete_workspace, edit_workspace, move_remote_project,
    move_workspace_project, prune_workspace, remove_remote_project, remove_workspace_project,
    set_up_workspace_project,
};
use commands::{customization, customize};
use commands::{project_timeline, timeline};
use commands::{remote_request, retry_machine, subscribe_machine, subscribe_remote};
use external::opener::open_url;
use menu::{menu, menu_state, subscribe_menu};
use quick_add::{quick_add_shortcut, set_quick_add_shortcut};
use updates::check::check_update;
use updates::install::install_update;
use updates::restart::restart_app;
use windows::maximize::toggle_maximize;
use windows::{
    close_window, minimize, open_window, print_window, set_title, shell, start_dragging,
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
    /// What a page gave: a text, or anything else, read as none.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum GivenWorkspace {
        Text(String),
        Other(serde::de::IgnoredAny),
    }
    Ok(match Option::<GivenWorkspace>::deserialize(deserializer)? {
        Some(GivenWorkspace::Text(w)) => atm_common::WorkspaceId::parse(&w).ok(),
        Some(GivenWorkspace::Other(_)) | None => None,
    })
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
            project_sync,
            project_tally,
            project_task,
            task_changes,
            project_graph,
            project_sprints,
            project_releases,
            project_work,
            project_clashes,
            project_history,
            claims,
            worktrees,
            document,
            file,
            logo,
            project_reviews,
            project_review,
            project_annotations,
            subscribe_workspace::<$runtime>,
            subscribe_project::<$runtime>,
            subscribe_working_copy::<$runtime>,
            unsubscribe::<$runtime>,
            agents_status,
            connect_agents,
            create_review,
            close_review,
            set_review_tasks,
            set_review_baseline,
            submit_review_decision,
            add_review_comment,
            update_review_comment,
            reply_to_review_comment,
            poke_review,
            reopen_review,
            list_review_drafts,
            add_review_draft,
            update_review_draft,
            remove_review_draft,
            project_documents,
            inbox_asked,
            add_task,
            edit_task,
            undo_task,
            redo_task,
            settle_clash,
            move_task_status,
            comment_on_task,
            resolve_task_thread,
            project_timeline,
            timeline,
            customization,
            customize,
            remote_request,
            subscribe_machine::<$runtime>,
            retry_machine,
            subscribe_remote::<$runtime>,
            list_machines,
            machine_suggestions,
            add_machine,
            rename_machine,
            remove_machine,
            machine_projects,
            add_remote_projects,
            create_workspace::<$runtime>,
            edit_workspace::<$runtime>,
            delete_workspace::<$runtime>,
            add_workspace_project::<$runtime>,
            set_up_workspace_project::<$runtime>,
            move_workspace_project::<$runtime>,
            move_remote_project::<$runtime>,
            remove_remote_project::<$runtime>,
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
            print_window::<$runtime>,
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
            quick_add_shortcut,
            set_quick_add_shortcut::<$runtime>,
        ])
        // Counts are `usize`, which TypeScript reads as `number`: none comes near 2^53 (as the page's types, ATM-1197)
        .dangerously_cast_bigints_to_number()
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

pub use start::run;

/// The app on `base` (the single instance's, in the real app): its plugins and schemes, `workspaces` in its state,
/// `commands` answered for the app's page only. What the real app's windows and menus tell it is handed to
/// [`page_started`], [`started`], [`window_focused`] and the others below by its start.
fn app<R: tauri::Runtime>(
    base: tauri::Builder<R>,
    workspaces: atm_lib::Workspaces,
    commands: &tauri_specta::Builder<R>,
) -> tauri::Builder<R> {
    with_plugins(base)
        .manage(AppState::new(workspaces))
        // Only the app's page calls the commands (ATM-677, audit A6): Tauri counts CompMD's frames as local too
        .invoke_handler(navigation::guarded(commands.invoke_handler()))
}

/// A window's page loading again (a reload) ends that page's subscriptions (T-506, T-511): it can't say so itself;
/// other windows' stay. Its links and menu channels too (ATM-677, audit A8), so a link sent meanwhile waits for the new
/// page.
fn page_started<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) {
    let state = app.state::<AppState>();
    state.unwatch_window(window);
    state.links().page_started(window);
    state.menus().page_started(window);
}

/// The app as it starts (its menus, T-512, set by the real app's start, as only it has a menu bar): the main window's
/// frame for the page's title bar (T-513; new windows get theirs as they are made), and the windows as they were when
/// the app last quit, with their tabs (T-518), from the app's data folder `data` (none when the system names none), on
/// the `screens` it has now; the quick add's shortcut read from there and registered (ATM-1173).
fn started<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    data: Option<std::path::PathBuf>,
    screens: &[session::Screen],
) {
    if let Some(window) = app.get_webview_window(windows::MAIN) {
        windows::dress(&window);
        app.state::<AppState>().session().opened(window.label());
    }
    if let Some(folder) = &data {
        session::restore(app, folder.join(session::FILE), screens);
    }
    quick_add::start(app, data);
}

/// `window` in front: links, a second instance and the menu go to it. Whether it wasn't before, so the menu bar,
/// the window in front's, changes.
fn window_focused<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) -> bool {
    let state = app.state::<AppState>();
    let changed = state.front().as_deref() != Some(window);
    state.focused(window);
    changed
}

/// `window` gone: its subscriptions end; the session written when it was the last one's to keep (T-518).
fn window_destroyed<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) {
    let state = app.state::<AppState>();
    state.window_closed(window);
    if state.session().destroyed(window) {
        let _ = state.session().write();
    }
}

/// `window` moved or resized: its frame kept for the session.
fn window_framed<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) {
    if let Some(frame) = app
        .get_webview_window(window)
        .as_ref()
        .and_then(session::frame_of)
    {
        app.state::<AppState>().session().framed(window, frame);
    }
}

/// The `atm://` links the app is opened with (macOS hands them to it, started by one or running), to the page of
/// `window`, the one in front. Whether one was a link the app opens, so that the window comes to the front.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn opened_with<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str, links: &[&str]) -> bool {
    let state = app.state::<AppState>();
    links.iter().any(|link| state.links().open(window, link))
}

/// What the app answers on its own `atm:` scheme ([`assets`]), a request it can't answer told on stderr.
fn served_asset(
    request: &tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<std::borrow::Cow<'static, [u8]>> {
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
}

mod start;
mod unreadable;

/// The plugins and schemes the app starts with, after the single instance: the same in the tests, which build the
/// app's context with them, so a plugin that can't start (its configuration, T-483) fails a test, not the app.
fn with_plugins<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        // The page frozen, its frames not (I26, ATM-1016): first, so the other plugins' scripts run after the freeze, as
        // they did after Tauri's own
        .plugin(freeze::plugin())
        // Every webview loads only the app's own origins (ATM-677, audit A6, A10)
        .plugin(navigation::plugin())
        // CompMD's bundle (the sandbox's frames, the packs' modules), embedded by build.rs, on a scheme of its own,
        // `compmd:`, so the frames keep their own policy and origin; the plugin gives the page that origin (ADR-006)
        .plugin(tauri_plugin_compmd::init(
            tauri_plugin_compmd::include_bundle!(),
        ))
        // What atm ships for its page itself (CompMD's processor and its WebAssembly) on `atm:`
        .register_uri_scheme_protocol(assets::SCHEME, |_context, request| served_asset(&request))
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
#[allow(
    clippy::disallowed_types,
    reason = "Tauri's generated context holds its configuration as JSON"
)]
fn context<R: tauri::Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
