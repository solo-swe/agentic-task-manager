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

/// The checkout this app was built from, when the cargo make target that runs it named one (`ATM_BUILD`,
/// [`atm_common::checkout_label`]).
pub const CHECKOUT: Option<&str> = atm_common::checkout_label(option_env!("ATM_BUILD"));

use badge::needs_you;
use session::{
    pinned_tabs, reload_window, restored_tabs, save_tabs, set_pinned_tabs, subscribe_pinned_tabs,
};

use commands::workspaces::folder_dialog::choose_folder;
use commands::{
    AppState, agents_status, checkout, claims, connect_agents, document, file, list_projects,
    list_workspaces, logo, project_clashes, project_documents, project_graph, project_history,
    project_list, project_releases, project_sprints, project_stats, project_sync, project_tally,
    project_task, project_tasks, project_work, search, subscribe_links, subscribe_project,
    subscribe_working_copy, subscribe_workspace, task_changes, unsubscribe, version,
    workspace_members, worktrees,
};
use commands::{
    add_machine, add_remote_projects, list_machines, machine_projects, machine_suggestions,
    remove_machine, rename_machine,
};
use commands::{
    add_review_comment, add_review_draft, close_review, create_review, list_review_drafts,
    poke_review, project_annotations, project_review, project_review_files, project_reviews,
    remove_review_draft, reopen_review, reply_to_review_comment, set_review_baseline,
    set_review_tasks, submit_review_decision, update_review_comment, update_review_draft,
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

pub(crate) fn locked<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(crate) fn workspace_or_none<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<atm_common::WorkspaceId>, D::Error> {
    use serde::Deserialize;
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

include!(concat!(env!("OUT_DIR"), "/atm_assets.rs"));

macro_rules! app_commands {
    ($runtime:ty) => {
        tauri_specta::Builder::<$runtime>::new()
            .commands(tauri_specta::collect_commands![
                version,
                checkout,
                list_workspaces,
                list_projects,
                workspace_members,
                search,
                project_tasks,
                project_stats,
                project_sync,
                project_tally,
                project_list,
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
                project_review_files,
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
            .dangerously_cast_bigints_to_number()
    };
}

/// The app's commands, for Tauri and for the TypeScript types (each also in `build.rs`'s manifest and the main
/// window's capability).
#[must_use]
pub fn commands() -> tauri_specta::Builder<tauri::Wry> {
    app_commands!(tauri::Wry)
}

#[cfg(test)]
pub(crate) fn mock_commands() -> tauri_specta::Builder<tauri::test::MockRuntime> {
    app_commands!(tauri::test::MockRuntime)
}

pub use start::run;

fn app<R: tauri::Runtime>(
    base: tauri::Builder<R>,
    workspaces: atm_lib::Workspaces,
    commands: &tauri_specta::Builder<R>,
) -> tauri::Builder<R> {
    with_plugins(base)
        .manage(AppState::new(workspaces))
        .invoke_handler(navigation::guarded(commands.invoke_handler()))
}

fn page_started<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) {
    let state = app.state::<AppState>();
    state.unwatch_window(window);
    state.links().page_started(window);
    state.menus().page_started(window);
}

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

fn window_focused<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) -> bool {
    let state = app.state::<AppState>();
    let changed = state.front().as_deref() != Some(window);
    state.focused(window);
    changed
}

fn window_destroyed<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) {
    let state = app.state::<AppState>();
    state.window_closed(window);
    if state.session().destroyed(window) {
        let _ = state.session().write();
    }
}

fn window_framed<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str) {
    if let Some(frame) = app
        .get_webview_window(window)
        .as_ref()
        .and_then(session::frame_of)
    {
        app.state::<AppState>().session().framed(window, frame);
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn opened_with<R: tauri::Runtime>(app: &tauri::AppHandle<R>, window: &str, links: &[&str]) -> bool {
    let state = app.state::<AppState>();
    links.iter().any(|link| state.links().open(window, link))
}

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

fn with_plugins<R: tauri::Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(freeze::plugin())
        .plugin(navigation::plugin())
        .plugin(tauri_plugin_compmd::init(
            tauri_plugin_compmd::include_bundle!(),
        ))
        .register_uri_scheme_protocol(assets::SCHEME, |_context, request| served_asset(&request))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
}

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
