//! `inbox_asked` called as the page calls it, from a mock app whose state is an atm of memory parts (a project keyed
//! `APP`): nothing asked of a project alone, and an unknown workspace its error. What it reads across projects is
//! atm-lib's.

use atm_lib::runtime::MemoryRuntime;
use serde_json::json;
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, project_id, tasks_with, workspace_id};
use super::*;

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(tasks_with(
        &json!([]),
        &json!({"project": "App", "key": "APP"}),
    ))
}

/// Asked of you: none here, for a project known by its name
#[test]
fn nothing_is_asked_of_a_project_alone() {
    let atm = fixture();
    let app = app_on(&atm);
    assert_eq!(
        block_on(inbox_asked(
            app.state(),
            WorkspaceId::default_workspace(),
            project_id("p1")
        )),
        Ok(AskedList { asked: vec![] })
    );
    assert_eq!(
        serde_json::to_value(AskedList { asked: vec![] }).expect("json"),
        json!({"asked": []})
    );
}

#[test]
fn asked_of_a_workspace_there_isnt_is_not_found() {
    let atm = fixture();
    let app = app_on(&atm);
    assert!(matches!(
        block_on(inbox_asked(
            app.state::<AppState>(),
            workspace_id("gone"),
            project_id("p1")
        )),
        Err(AppError::NotFound(_))
    ));
}
