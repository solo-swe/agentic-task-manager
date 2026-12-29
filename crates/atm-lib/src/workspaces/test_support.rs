use std::path::{Path, PathBuf};

use atm_common::{ProjectId, WorkspaceId};
use serde_json::{Value, json};

use super::{Workspace, Workspaces};
use crate::runtime::MemoryRuntime;

pub(super) fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

pub(super) fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

pub(super) fn in_memory() -> Workspaces {
    MemoryRuntime::default().workspaces()
}

pub(super) fn in_folder(home: &Path) -> Workspaces {
    MemoryRuntime::default()
        .in_state_folder(home)
        .keeping_workspaces_in_state_folder()
        .workspaces()
}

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

pub(super) fn a_project(home: &Path, name: &str) -> PathBuf {
    a_project_with(home, name, &json!([]))
}

pub(super) fn listing_in_default(home: &Path, entries: &Value) {
    std::fs::create_dir_all(home.join("workspaces")).unwrap();
    std::fs::write(
        home.join("workspaces/default.json"),
        json!({"version": 1, "projects": entries}).to_string(),
    )
    .unwrap();
}

pub(super) fn ids_in(workspace: &Workspace) -> Vec<String> {
    workspace
        .entries()
        .iter()
        .filter_map(|e| e.id().map(ToString::to_string))
        .collect()
}
