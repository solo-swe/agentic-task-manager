//! Workspaces through the real file watcher and git: a workspace's and a project's subscriptions, told in time by the
//! system's watcher, and a member's documents in a real repository.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use atm_db::OnChange;
use serde_json::json;

use super::Workspaces;
use super::test_support::project_named;
use atm_common::test_dir::TestDir;

/// The workspaces of the state folder `home`, kept in its files, in the real runtime: the system's watcher and git
fn in_real_runtime(home: &std::path::Path) -> Workspaces {
    let atm = crate::AtmRuntime::of(crate::AtmConfig::new(home.to_path_buf()));
    let stores = crate::register_known_stores(
        crate::StoreRegistry::default(),
        crate::ProjectRuntime::git(&atm),
    );
    atm.with_stores(stores).workspaces()
}

/// Whether nothing more is told for a second, what was told so far dropped first
fn quiet(received: &Receiver<()>) -> bool {
    while received.try_recv().is_ok() {}
    received.recv_timeout(Duration::from_secs(1)).is_err()
}

/// T-555: a workspace's subscription is its members' stores' and its list's, merged: a change in a member's task file
/// and in the workspace's file are both told, and nothing once it is dropped
#[test]
fn a_workspace_subscription_tells_its_members_changes_and_its_lists() {
    let home = TestDir::new();
    let project = home.path().join("project");
    let tasks = project.join(atm_common::TASK_DIR).join("tasks.json");
    std::fs::create_dir_all(tasks.parent().unwrap()).unwrap();
    std::fs::write(&tasks, r#"{"meta": {"id": "one"}, "tasks": []}"#).unwrap();
    let workspaces = in_real_runtime(home.path());
    let workspace = workspaces.default_workspace();
    workspace
        .add_project(Some(&project.to_string_lossy()), home.path())
        .unwrap();
    let (sent, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = sent.send(());
    });
    let subscription = workspace.subscribe(on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    std::fs::write(
        &tasks,
        r#"{"meta": {"id": "one"}, "tasks": [{"id": "T-1"}]}"#,
    )
    .unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the member's change");
    let _ = quiet(&received);
    workspace.remove_project("one", home.path()).unwrap();
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the list's change");
    drop(subscription);
    std::thread::sleep(Duration::from_millis(100));
    std::fs::write(&tasks, r#"{"meta": {"id": "one"}, "tasks": []}"#).unwrap();
    assert!(quiet(&received), "nothing once dropped");
}

/// ATM-764: a member's documents are its working copy's, through atm-docs, and its stamp moves with them
#[test]
fn a_members_documents_are_its_working_copys_markdown_with_a_stamp() {
    let home = TestDir::new();
    let project = home.path().join("project");
    let folder = project.join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("tasks.json"),
        r#"{"meta": {"id": "one"}, "tasks": []}"#,
    )
    .unwrap();
    std::fs::write(project.join("README.md"), "# The project\n").unwrap();
    assert!(
        atm_db::git::Git::system()
            .ask(&["init", "-q"], &project)
            .is_some()
    );
    let workspaces = in_real_runtime(home.path());
    let workspace = workspaces.default_workspace();
    workspace
        .add_project(Some(&project.to_string_lossy()), home.path())
        .unwrap();
    let member = workspace.member(&project_named("one")).unwrap();
    let listing = member.documents("").unwrap();
    let first = &listing.documents[0];
    assert_eq!(
        (first.path.as_str(), first.title.as_str(), first.tracked),
        ("README.md", "The project", false)
    );
    assert!(member.documents(&"x".repeat(201)).is_err());
    let stamp = member.documents_stamp().unwrap().unwrap();
    std::fs::write(project.join("NEW.md"), "# New\n").unwrap();
    assert_ne!(member.documents_stamp().unwrap().unwrap(), stamp);
}

/// ATM-767: through the real watcher, a lease renewed (the claims store rewritten, only the lease moved) tells a
/// project's subscription nothing; another holder tells it
#[test]
fn a_project_subscription_is_told_of_what_the_page_shows_not_a_lease_renewed() {
    let home = TestDir::new();
    let project = home.path().join("project");
    let folder = project.join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("tasks.json"),
        r#"{"meta": {"id": "one"}, "tasks": [{"id": "T-1", "status": "in_progress"}]}"#,
    )
    .unwrap();
    let claims = |agent: &str, until: &str| {
        std::fs::write(
            folder.join("claims-store.json"),
            json!({"claims": {"T-1": {"task": "T-1", "agent": agent,
                "lease_expires_at": until, "renewed_at": until}}})
            .to_string(),
        )
        .unwrap();
    };
    claims("claude:a", "2026-11-24T10:00:00Z");
    let workspaces = in_real_runtime(home.path());
    let workspace = workspaces.default_workspace();
    workspace
        .add_project(Some(&project.to_string_lossy()), home.path())
        .unwrap();
    let member = workspace.member(&project_named("one")).unwrap();
    let (sent, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = sent.send(());
    });
    let subscription = member.subscribe(on_change).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    claims("claude:a", "2026-11-24T10:05:00Z");
    assert!(
        received.recv_timeout(Duration::from_secs(2)).is_err(),
        "a renewal tells nothing"
    );
    claims("claude:b", "2026-11-24T10:05:00Z");
    received
        .recv_timeout(Duration::from_secs(10))
        .expect("told of the new holder");
    drop(subscription);
}
