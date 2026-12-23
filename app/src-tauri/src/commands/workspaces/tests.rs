//! The workspaces' commands, each called as the page calls it from a mock app (no menu: there is none to make again)
//! whose state is an atm of memory parts, a folder on disk a `TestDir`'s: what each writes to the workspaces, what it
//! answers, and each refusal as atm-lib's kind, nothing written. Which looks and orders atm takes is atm-lib's. The
//! folder dialog is the system's: the integration tests'.

use atm_common::TASK_DIR;
use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use serde::Serialize;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, project_id, tasks_with, workspace_id};
use super::*;

/// An atm whose `default` workspace lists `p1`, and the workspace `work` listing nothing
fn atm() -> MemoryRuntime {
    MemoryRuntime::of(tasks_with(&json!([]), &json!({"project": "App"}))).with_workspace("work")
}

/// The app's workspaces, which its commands write
fn workspaces_of(app: &tauri::App<tauri::test::MockRuntime>) -> &Workspaces {
    app.state::<AppState>().inner().workspaces()
}

/// The workspaces as atm-lib lists them now, and each one's projects: what a change wrote
fn listed(app: &tauri::App<tauri::test::MockRuntime>) -> Value {
    let workspaces = workspaces_of(app);
    let each: Vec<Value> = workspaces
        .summary()
        .workspaces
        .iter()
        .map(|w| {
            json!(
                workspaces
                    .workspace(&w.id)
                    .map(|found| found.members())
                    .ok()
            )
        })
        .collect();
    json!([workspaces.summary(), each])
}

/// The IDs of the projects `workspace` lists, as its file has them
fn members(app: &tauri::App<tauri::test::MockRuntime>, workspace: &str) -> Vec<Value> {
    workspaces_of(app)
        .workspace(&workspace_id(workspace))
        .expect("the workspace")
        .members()
        .iter()
        .map(|m| json!(m)["id"].clone())
        .collect()
}

/// An answer as the page reads it
fn sent(answer: &impl Serialize) -> Value {
    serde_json::to_value(answer).expect("an answer serializes")
}

/// A command's result, its answer as the page reads it
fn answered<T: Serialize>(result: Result<T, AppError>) -> Result<Value, AppError> {
    result.map(|answer| sent(&answer))
}

fn kind(result: &Result<Value, AppError>) -> &'static str {
    match result {
        Ok(answer) => panic!("not refused: {answer}"),
        Err(AppError::NotFound(_)) => "not_found",
        Err(AppError::Invalid(_)) => "invalid",
        Err(AppError::Refused(_)) => "refused",
        Err(AppError::Conflict(_)) => "conflict",
        Err(AppError::TooLarge(_)) => "too_large",
        Err(AppError::Failed(_)) => "failed",
    }
}

/// A workspace made with its look, changed, moved and deleted, each answering what it did as atm-lib does
#[test]
fn a_workspace_is_made_changed_moved_and_deleted() {
    let atm = atm();
    let app = app_on(&atm);
    let made = block_on(create_workspace(
        app.handle().clone(),
        app.state(),
        "home".into(),
        NewWorkspaceLook {
            name: Some("Home".into()),
            ..NewWorkspaceLook::default()
        },
    ))
    .expect("made");
    let made = sent(&made);
    assert_eq!(
        (&made["workspace"], &made["name"]),
        (&json!("home"), &json!("Home"))
    );
    assert!(workspaces_of(&app).workspace(&workspace_id("home")).is_ok());

    let renamed = block_on(edit_workspace(
        app.handle().clone(),
        app.state(),
        workspace_id("home"),
        WorkspaceChange {
            name: Some("House".into()),
            order: Some(atm_lib::workspaces::WorkspaceOrder {
                before: Some(WorkspaceId::default_workspace()),
            }),
            ..WorkspaceChange::default()
        },
    ))
    .expect("changed");
    let renamed = sent(&renamed);
    assert_eq!(renamed["name"], "House");
    assert_eq!(renamed["order"][0], "home", "{renamed}");

    let deleted = block_on(delete_workspace(
        app.handle().clone(),
        app.state(),
        workspace_id("home"),
    ))
    .expect("deleted");
    assert_eq!(
        sent(&deleted),
        json!({"workspace": "home", "deleted": true})
    );
    assert!(
        workspaces_of(&app)
            .workspace(&workspace_id("home"))
            .is_err()
    );
}

/// A project of another workspace added by its ID, removed again; one in a folder added by its path
#[test]
fn a_project_is_added_by_its_id_or_folder_and_removed() {
    let dir = TestDir::new();
    for name in ["app", "other"] {
        dir.with_file(
            &format!("{name}/{TASK_DIR}/tasks.json"),
            json!({"meta": {"project": name}, "tasks": []}).to_string(),
        );
    }
    let atm = atm().listing_folder("default", "known", &dir.path().join("other"));
    let app = app_on(&atm);
    let known = block_on(add_workspace_project(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
        ProjectSource::Known {
            workspace: WorkspaceId::default_workspace(),
            project: project_id("known"),
        },
    ))
    .expect("added");
    assert_eq!(members(&app, "work").len(), 1, "{}", sent(&known));

    let folder = block_on(add_workspace_project(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
        ProjectSource::Folder {
            path: dir.path().join("app").to_string_lossy().into_owned(),
        },
    ))
    .expect("added");
    assert_eq!(members(&app, "work").len(), 2, "{}", sent(&folder));

    // ATM-904: the second moved before the first, the order after answered
    let listed = members(&app, "work");
    let (one, two) = (
        listed[0].as_str().expect("its ID").to_owned(),
        listed[1].as_str().expect("its ID").to_owned(),
    );
    let moved = block_on(move_workspace_project(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
        project_id(&two),
        Some(project_id(&one)),
    ))
    .expect("moved");
    assert_eq!(
        sent(&moved),
        json!({"workspace": "work", "projects": [two, one]})
    );
    assert_eq!(members(&app, "work"), [json!(two), json!(one)]);

    let first = members(&app, "work")[0]
        .as_str()
        .expect("its ID")
        .to_owned();
    let removed = block_on(remove_workspace_project(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
        project_id(&first),
    ))
    .expect("removed");
    assert_eq!(members(&app, "work").len(), 1, "{}", sent(&removed));
}

/// A folder with no project yet is said so, and set up only when asked; pruning removes the projects whose folder is
/// gone
#[test]
fn a_folder_without_a_project_is_set_up_when_asked_and_a_gone_one_pruned() {
    let dir = TestDir::new();
    let empty = dir.path().join("empty");
    std::fs::create_dir_all(&empty).expect("a folder");
    let atm = atm().listing_folder("work", "gone", &dir.path().join("gone"));
    let app = app_on(&atm);
    let path = empty.to_string_lossy().into_owned();
    let none = block_on(add_workspace_project(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
        ProjectSource::Folder { path: path.clone() },
    ))
    .expect("an answer");
    let none = sent(&none);
    assert_eq!(none["result"], "no_project", "{none}");
    assert!(!empty.join(TASK_DIR).exists(), "nothing set up unasked");

    let set_up = block_on(set_up_workspace_project(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
        path,
    ))
    .expect("set up");
    let set_up = sent(&set_up);
    assert_eq!(set_up["set_up"], true, "{set_up}");
    assert!(empty.join(TASK_DIR).join("tasks.json").is_file());

    let pruned = block_on(prune_workspace(
        app.handle().clone(),
        app.state(),
        workspace_id("work"),
    ))
    .expect("pruned");
    let pruned = sent(&pruned);
    assert_eq!(pruned["removed"][0]["id"], "gone", "{pruned}");
    assert!(!members(&app, "work").contains(&json!("gone")));
}

/// Each refusal is atm-lib's kind, and writes nothing
#[test]
#[allow(clippy::too_many_lines)] // reason: one table, a row per case
fn a_change_atm_lib_refuses_is_its_kind_and_writes_nothing() {
    let dir = TestDir::new();
    let atm = atm();
    let app = app_on(&atm);
    let before = listed(&app);
    let handle = || app.handle().clone();
    let state = || app.state::<AppState>();
    for (what, refused, expected) in [
        (
            "an ID that isn't one",
            answered(block_on(create_workspace(
                handle(),
                state(),
                "Not an ID".into(),
                NewWorkspaceLook::default(),
            ))),
            "invalid",
        ),
        (
            "an ID taken",
            answered(block_on(create_workspace(
                handle(),
                state(),
                "work".into(),
                NewWorkspaceLook::default(),
            ))),
            "conflict",
        ),
        (
            "an edit of no such workspace",
            answered(block_on(edit_workspace(
                handle(),
                state(),
                workspace_id("gone"),
                WorkspaceChange {
                    name: Some("x".into()),
                    ..WorkspaceChange::default()
                },
            ))),
            "not_found",
        ),
        (
            "default deleted",
            answered(block_on(delete_workspace(
                handle(),
                state(),
                WorkspaceId::default_workspace(),
            ))),
            "refused",
        ),
        (
            "no such workspace deleted",
            answered(block_on(delete_workspace(
                handle(),
                state(),
                workspace_id("gone"),
            ))),
            "not_found",
        ),
        (
            "a project of no such workspace",
            answered(block_on(add_workspace_project(
                handle(),
                state(),
                workspace_id("work"),
                ProjectSource::Known {
                    workspace: workspace_id("gone"),
                    project: project_id("p1"),
                },
            ))),
            "not_found",
        ),
        (
            "a path that isn't absolute",
            answered(block_on(add_workspace_project(
                handle(),
                state(),
                workspace_id("work"),
                ProjectSource::Folder {
                    path: "relative/app".into(),
                },
            ))),
            "invalid",
        ),
        (
            "a project it doesn't list removed",
            answered(block_on(remove_workspace_project(
                handle(),
                state(),
                workspace_id("work"),
                project_id("p9"),
            ))),
            "not_found",
        ),
        (
            "a project it doesn't list moved",
            answered(block_on(move_workspace_project(
                handle(),
                state(),
                workspace_id("work"),
                project_id("p9"),
                None,
            ))),
            "not_found",
        ),
        (
            "no such workspace pruned",
            answered(block_on(prune_workspace(
                handle(),
                state(),
                workspace_id("gone"),
            ))),
            "not_found",
        ),
        (
            "a folder set up that isn't there",
            answered(block_on(set_up_workspace_project(
                handle(),
                state(),
                workspace_id("work"),
                dir.path().join("nowhere").to_string_lossy().into_owned(),
            ))),
            "invalid",
        ),
    ] {
        assert_eq!(kind(&refused), expected, "{what}: {refused:?}");
    }
    assert_eq!(listed(&app), before);
}

/// The page's look and edit take only their own fields; a project's source is tagged by its kind
#[test]
fn the_pages_requests_are_read_by_their_fields() {
    assert!(
        serde_json::from_value::<NewWorkspaceLook>(json!({"name": "x", "tint": "red"})).is_err()
    );
    assert!(
        serde_json::from_value::<WorkspaceChange>(json!({"order": {"after": "work"}})).is_err()
    );
    let known: ProjectSource =
        serde_json::from_value(json!({"kind": "known", "workspace": "work", "project": "p1"}))
            .expect("a known project");
    assert!(matches!(known, ProjectSource::Known { .. }));
    let folder: ProjectSource =
        serde_json::from_value(json!({"kind": "folder", "path": "/x"})).expect("a folder");
    assert!(matches!(folder, ProjectSource::Folder { path } if path == "/x"));
    assert!(serde_json::from_value::<ProjectSource>(json!({"kind": "url", "path": "/x"})).is_err());
}
