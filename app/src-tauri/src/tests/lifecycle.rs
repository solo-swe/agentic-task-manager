//! The app as its start makes it and as its windows' events change it, on Tauri's mock runtime: what the real app's
//! start (`start.rs`, run only by the real app) hands the functions tested here.

use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use tauri::ipc::Channel;
use tauri::test::MockRuntime;
use tauri::{App, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::commands::AppState;
use crate::session::{self, Tabs};

/// The app on the mock runtime, as the real app's start builds it, with its main window
fn mock_app() -> App<MockRuntime> {
    let store = atm_lib::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new())
        .expect("task data");
    let workspaces = MemoryRuntime::of(store).workspaces();
    let app = crate::app(
        tauri::test::mock_builder(),
        workspaces,
        &crate::mock_commands(),
    )
    .build(crate::context())
    .expect("the mock app");
    WebviewWindowBuilder::new(&app, crate::windows::MAIN, WebviewUrl::default())
        .build()
        .expect("the main window");
    app
}

/// A page's tabs: the board
fn board() -> Tabs {
    serde_json::from_value(serde_json::json!({"addresses": ["/board"], "active": 0})).expect("tabs")
}

/// As it starts, the app keeps its windows in its data folder's file, bringing back those kept there; with no data
/// folder, nowhere
#[test]
fn the_app_starts_keeping_its_windows_in_its_data_folder() {
    let dir = TestDir::new();
    let before = mock_app();
    let last = before.state::<AppState>();
    last.session().keep_in(dir.path().join(session::FILE));
    last.session().show(crate::windows::MAIN, board());
    last.session().write().unwrap();
    let app = mock_app();
    crate::started(app.handle(), Some(dir.path().to_path_buf()), &[]);
    let state = app.state::<AppState>();
    assert_eq!(
        state.session().restored(crate::windows::MAIN),
        Some(board())
    );
    let elsewhere = mock_app();
    crate::started(elsewhere.handle(), None, &[]);
    let session = elsewhere.state::<AppState>();
    session.session().show(crate::windows::MAIN, board());
    assert!(session.session().write().is_ok(), "nowhere to write");
}

/// The window in front is the one focused last; a window's frame is kept as it moves; a window closed last is kept
/// and written
#[test]
fn the_windows_events_change_what_the_app_keeps() {
    let dir = TestDir::new();
    let app = mock_app();
    let handle = app.handle();
    crate::started(handle, Some(dir.path().to_path_buf()), &[]);
    let state = app.state::<AppState>();
    assert!(
        crate::window_focused(handle, crate::windows::MAIN),
        "now in front"
    );
    assert!(
        !crate::window_focused(handle, crate::windows::MAIN),
        "in front already"
    );
    assert_eq!(state.front().as_deref(), Some(crate::windows::MAIN));
    state.session().show(crate::windows::MAIN, board());
    crate::window_framed(handle, crate::windows::MAIN);
    crate::window_framed(handle, "no-such-window");
    assert!(state.session().saved()[0].frame.is_some(), "its frame kept");
    state.session().closing(crate::windows::MAIN);
    crate::window_destroyed(handle, crate::windows::MAIN);
    let written = std::fs::read_to_string(dir.path().join(session::FILE)).unwrap();
    assert!(written.contains("/board"), "{written}");
    // A window that wasn't closed by the user (the app quitting) is kept, unwritten until the app quits
    crate::window_destroyed(handle, "window-2");
}

/// A link the app is opened with goes to the window in front's page, waiting for it while it loads again
#[test]
fn a_link_waits_for_the_page_of_the_window_in_front() {
    let app = mock_app();
    let handle = app.handle();
    let state = app.state::<AppState>();
    let page = Channel::<String>::new(|_| Ok(()));
    assert_eq!(state.links().subscribe(crate::windows::MAIN, page), None);
    crate::page_started(handle, crate::windows::MAIN);
    let links = ["https://example.com", "atm://projects/abc/list?task=T-1"];
    assert!(crate::opened_with(handle, crate::windows::MAIN, &links));
    let again = Channel::<String>::new(|_| Ok(()));
    assert_eq!(
        state
            .links()
            .subscribe(crate::windows::MAIN, again)
            .as_deref(),
        Some("/projects/abc/list?task=T-1"),
        "kept for the page loading again"
    );
    assert!(!crate::opened_with(
        handle,
        crate::windows::MAIN,
        &["not a link"]
    ));
}

/// The real app's commands are those the IPC tests call on the mock: one list, the same TypeScript for both runtimes
#[test]
fn the_real_app_has_the_commands_of_the_mock() {
    let dir = TestDir::new();
    let types = |path: &std::path::Path| std::fs::read_to_string(path).expect("the types written");
    let (real, mock) = (dir.path().join("real.ts"), dir.path().join("mock.ts"));
    crate::commands()
        .export(specta_typescript::Typescript::default(), &real)
        .expect("the real app's types");
    crate::mock_commands()
        .export(specta_typescript::Typescript::default(), &mock)
        .expect("the mock's types");
    assert!(types(&real).contains("listWorkspaces"));
    assert_eq!(types(&real), types(&mock));
}

/// The app's `atm:` scheme answers its files, and refuses what isn't one, saying so
#[test]
fn the_apps_scheme_answers_its_files() {
    let request = |method: &str, path: &str| {
        tauri::http::Request::builder()
            .method(method)
            .uri(format!("atm://localhost{path}"))
            .body(Vec::new())
            .unwrap()
    };
    let missing = crate::served_asset(&request("GET", "/assets/no-such-file.js"));
    assert_eq!(missing.status(), 404);
    assert_eq!(crate::served_asset(&request("POST", "/")).status(), 405);
}
