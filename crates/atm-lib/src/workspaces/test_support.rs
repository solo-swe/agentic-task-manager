//! What the workspaces' tests share: projects in a test's own folder, and a workspace's file written as a test wants it.

use std::path::{Path, PathBuf};

use atm_common::{ProjectId, WorkspaceId};
use serde_json::{Value, json};

use super::{Workspace, Workspaces};
use crate::runtime::MemoryRuntime;

/// `id` as a workspace's ID, which a test gives as a valid one
pub(super) fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// `id` as a project's ID, which a test gives as a valid one
pub(super) fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

/// Workspaces kept in memory, only `default` there, in the test runtime ([`MemoryRuntime`]: an empty environment, a
/// scripted git, fake processes) with a state folder that isn't there: a test that writes atm's state fails rather
/// than writing the user's.
pub(super) fn in_memory() -> Workspaces {
    MemoryRuntime::default().workspaces()
}

/// The workspaces of the state folder `home`, kept in its files, in the test runtime ([`MemoryRuntime`]).
pub(super) fn in_folder(home: &Path) -> Workspaces {
    MemoryRuntime::default()
        .in_state_folder(home)
        .keeping_workspaces_in_state_folder()
        .workspaces()
}

/// A folder `name` with a project in it, `{meta: {id: <name>-id, project: <name>}}` and `tasks`, not in git.
pub(super) fn a_project_with(home: &Path, name: &str, tasks: &Value) -> PathBuf {
    let folder = home.join(name);
    let file = folder.join(atm_common::TASK_DIR).join("tasks.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(
        &file,
        json!({"meta": {"id": format!("{name}-id"), "project": name}, "tasks": tasks}).to_string(),
    )
    .unwrap();
    folder
}

/// [`a_project_with`] no tasks
pub(super) fn a_project(home: &Path, name: &str) -> PathBuf {
    a_project_with(home, name, &json!([]))
}

/// The `default` workspace's file in the state folder `home`, listing `entries`, as an earlier atm wrote it (JSON,
/// moved to config when it is first read)
pub(super) fn listing_in_default(home: &Path, entries: &Value) {
    std::fs::create_dir_all(home.join("workspaces")).unwrap();
    std::fs::write(
        home.join("workspaces/default.json"),
        json!({"version": 1, "projects": entries}).to_string(),
    )
    .unwrap();
}

/// The IDs of the projects `workspace` lists, in its order
pub(super) fn ids_in(workspace: &Workspace) -> Vec<String> {
    workspace
        .entries()
        .iter()
        .filter_map(|e| e.id().map(ToString::to_string))
        .collect()
}
