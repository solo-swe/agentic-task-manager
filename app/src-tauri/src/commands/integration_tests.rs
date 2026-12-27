use super::*;
use serde_json::{Value, json};
use std::time::Duration;
use tauri::ipc::Channel;

#[test]
fn a_subscription_says_when_a_watched_folder_changes_and_ends_with_unsubscribe() {
    let dir = std::env::temp_dir().join(format!("atm-app-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("workspaces")).expect("a folder");
    let state = AppState::new(crate::integration_tests::in_real_runtime(&dir));
    let (sent, received) = std::sync::mpsc::channel();
    let channel = Channel::new(move |body| {
        let _ = sent.send(body);
        Ok(())
    });
    let message = ChangeNotice {
        workspace: atm_common::WorkspaceId::parse("work").expect("a workspace ID"),
        project: Some(atm_common::ProjectId::parse("abcd1234").expect("a project ID")),
    };
    let workspace = state.workspaces.default_workspace();
    let id = state
        .watch("main", |c| workspace.subscribe(c), channel, message)
        .expect("watching");
    let changed = dir.join("workspaces").join("default.conf");
    let body = (0..20)
        .find_map(|round| {
            std::fs::write(&changed, format!("{round}")).expect("a change");
            received.recv_timeout(Duration::from_millis(500)).ok()
        })
        .expect("told of the change");
    let tauri::ipc::InvokeResponseBody::Json(text) = body else {
        panic!("a JSON message");
    };
    assert_eq!(
        serde_json::from_str::<Value>(&text).expect("json"),
        json!({"workspace": "work", "project": "abcd1234"})
    );
    assert!(!state.unwatch("window-1", id));
    assert!(state.unwatch("main", id) && !state.unwatch("main", id));
    std::fs::remove_dir_all(&dir).expect("clean up");
}
