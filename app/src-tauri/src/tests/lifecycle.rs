use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use tauri::ipc::Channel;
use tauri::test::MockRuntime;
use tauri::{App, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::commands::AppState;
use crate::session::{self, Tabs};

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

fn board() -> Tabs {
    serde_json::from_value(serde_json::json!({"addresses": ["/board"], "active": 0})).expect("tabs")
}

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
    crate::window_destroyed(handle, "window-2");
}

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
