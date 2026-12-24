use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};
use tauri::test::MockRuntime;
use tauri::{App, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::commands::AppState;

fn manifest() -> Vec<String> {
    include_str!("../../build.rs")
        .split_once("const COMMANDS: &[&str] = &[")
        .and_then(|(_, rest)| rest.split_once("];"))
        .map(|(list, _)| list)
        .expect("build.rs's command list")
        .split(',')
        .map(|c| c.trim().trim_matches('"').to_string())
        .filter(|c| !c.is_empty())
        .collect()
}

fn app() -> (App<MockRuntime>, WebviewWindow<MockRuntime>) {
    let store = atm_lib::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new())
        .expect("task data");
    let app = tauri::test::mock_builder()
        .manage(AppState::new(MemoryRuntime::of(store).workspaces()))
        .invoke_handler(crate::navigation::guarded(
            crate::mock_commands().invoke_handler(),
        ))
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("the mock app");
    let main = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
        .build()
        .expect("a window");
    (app, main)
}

fn call(window: &WebviewWindow<MockRuntime>, command: &str, body: Value) -> Result<Value, Value> {
    tauri::test::get_ipc_response(
        window,
        tauri::webview::InvokeRequest {
            cmd: command.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: crate::navigation::PLATFORM_PAGE.parse().expect("a URL"),
            body: tauri::ipc::InvokeBody::Json(body),
            headers: tauri::http::HeaderMap::new(),
            invoke_key: tauri::test::INVOKE_KEY.to_string(),
        },
    )
    .map(|answer| answer.deserialize::<Value>().expect("JSON"))
}

fn not_found(refusal: &Value) -> bool {
    refusal
        .as_str()
        .is_some_and(|text| text.contains("not found"))
}

#[test]
fn every_command_of_the_manifest_is_reached_by_its_name() {
    let (_app, main) = app();
    assert!(not_found(
        &call(&main, "no_such_command", json!({})).expect_err("refused")
    ));
    let mut names = manifest();
    names.retain(|name| !matches!(name.as_str(), "restart_app" | "choose_folder"));
    names.sort_by_key(|name| name == "close_window");
    assert!(names.len() > 60, "{names:?}");
    for name in names {
        if let Err(refusal) = call(&main, &name, json!({})) {
            assert!(!not_found(&refusal), "{name}: {refusal}");
        }
    }
}

#[test]
fn a_calls_arguments_are_read_by_their_names_and_types() {
    let (_app, main) = app();
    assert_eq!(
        call(&main, "version", json!({})),
        Ok(json!(env!("CARGO_PKG_VERSION")))
    );
    let projects = call(&main, "list_projects", json!({"workspace": "default"})).expect("listed");
    assert_eq!(
        projects["body"]["projects"][0]["id"],
        json!("p1"),
        "{projects}"
    );
    let missing = call(&main, "list_projects", json!({})).expect_err("refused");
    assert!(
        missing
            .as_str()
            .is_some_and(|text| text.contains("workspace")),
        "{missing}"
    );
    let wrong = call(&main, "list_projects", json!({"workspace": 3})).expect_err("refused");
    assert!(
        wrong
            .as_str()
            .is_some_and(|text| text.contains("workspace")),
        "{wrong}"
    );
}
