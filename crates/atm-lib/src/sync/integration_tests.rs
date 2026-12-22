//! The service's background sync through the real runtime, git and sidedb: each project on sidedb the workspaces list
//! is followed, its feed telling of changes; a project in task files is left to its own watcher.

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use atm_common::test_dir::TestDir;
use serde_json::json;

use super::follow_listed;
use crate::OnChange;

fn git(args: &[&str], folder: &std::path::Path) {
    let done = atm_db::git::Git::system().ask(args, folder);
    assert!(done.is_some(), "git {args:?}");
}

/// ATM-1082: the projects on sidedb are followed, once each, their changes told; one in task files isn't followed
#[test]
fn each_listed_project_on_sidedb_is_followed_and_one_in_task_files_isnt() {
    let home = TestDir::new();
    let files = home.path().join("files");
    let tasks = files.join(atm_common::TASK_DIR).join("tasks.json");
    std::fs::create_dir_all(tasks.parent().unwrap()).unwrap();
    std::fs::write(&tasks, r#"{"meta": {"id": "files1"}, "tasks": []}"#).unwrap();
    let items = home.path().join("items");
    std::fs::create_dir_all(items.join(atm_common::TASK_DIR)).unwrap();
    git(&["init", "-q", "-b", "main"], &items);
    git(&["config", "user.name", "atm test"], &items);
    git(&["config", "user.email", "test@example.com"], &items);
    std::fs::write(
        items.join(atm_common::TASK_DIR).join("config"),
        "store = sidedb\nvcs = git\nreviews = folder\n",
    )
    .unwrap();
    let runtime = crate::AtmRuntime::of(crate::AtmConfig::new(home.path().to_path_buf()));
    let address = atm_common::ProjectAddress::of_folder(&items);
    let mut project = runtime.open_project(&address, false).unwrap();
    project
        .store_mut()
        .create(&json!({"meta": {"id": "items1", "key": "ITM"}, "tasks": [
            {"id": "01a00000-0000-7000-8000-000000000001", "number": 1, "name": "One", "type": "feature",
             "status": "todo"}
        ]}))
        .unwrap();
    let workspaces = runtime.workspaces();
    let workspace = workspaces.default_workspace();
    for folder in [&files, &items] {
        workspace
            .add_project(Some(&folder.to_string_lossy()), home.path())
            .unwrap();
    }

    let (sent, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = sent.send(());
    });
    let following = follow_listed(&runtime, &on_change);
    std::thread::sleep(Duration::from_millis(300));
    // The task file changed: not followed here
    std::fs::write(
        &tasks,
        r#"{"meta": {"id": "files1"}, "tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    assert!(
        received.recv_timeout(Duration::from_secs(1)).is_err(),
        "a project in task files isn't followed"
    );
    // The items changed, from another process's handle: told
    let mut again = runtime.open_project(&address, false).unwrap();
    again
        .store_mut()
        .change(&mut |work| {
            work.tasks().pop();
            Ok(())
        })
        .unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the items' change");
    drop(following);
}
