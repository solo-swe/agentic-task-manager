//! The routes' unit tests' fixtures (AGENTS.md, Testing conventions; ADR-013 §5): an [`AtmRuntime`] of memory parts,
//! on a fixed clock in an empty environment, its workspaces in memory listing `memory:` projects. A route is a mapping
//! of atm-lib onto HTTP: a test builds the state that gives each class of answer, and checks what the route makes of
//! it (the status, the body, the `ETag`, the headers). A test keeps its [`MemoryProject`] and writes through it, so an
//! `ETag` is seen to move with what it depends on.

use std::sync::Arc;

use atm_common::{Error, FakeEnvironment, FixedClock, ProjectEntry, ProjectId, Task, WorkspaceId};
use atm_lib::schemes::{MemoryProject, MemoryScheme};
use atm_lib::workspaces::Member;
use atm_lib::{AtmConfig, AtmRuntime, MemoryStore, MemoryWorkspaceStore, Workspaces};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use serde_json::{Map, Value, json};

use super::query::Query;
use super::{Projects, QueryString};

/// The fixtures' time: 2026-05-01T08:00:30Z
pub(super) const NOW: i64 = 1_777_622_430;
/// [`NOW`] as an answer is stamped with it
pub(super) const NOW_ISO: &str = "2026-05-01T08:00:30Z";

/// When each fixture's project joined its workspace
const JOINED: &str = "2026-05-01T08:00:00Z";

/// A task from its JSON.
pub(super) fn task(value: &Value) -> Task {
    Task::from_value(value.clone()).expect("a task")
}

/// A project in memory with these tasks (JSON) and `meta`, no archive, no reviews, outside version control.
pub(super) fn project_with(tasks: &Value, meta: &Value) -> MemoryProject {
    let tasks = tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(task)
        .collect();
    let meta: Map<String, Value> = meta.as_object().cloned().unwrap_or_default();
    MemoryProject::new(MemoryStore::new(tasks, Vec::new(), &meta).expect("task data"))
}

/// A project in memory with these tasks, named `App`.
pub(super) fn project(tasks: &Value) -> MemoryProject {
    project_with(tasks, &json!({"project": "App"}))
}

/// A project in the folder `name` of `dir`, its task data `{meta, tasks: []}`, not in git: its folder.
pub(super) fn folder_project(
    dir: &crate::test_dir::TestDir,
    name: &str,
    meta: &Value,
) -> std::path::PathBuf {
    dir.with_file(
        &format!("{name}/{}/tasks.json", atm_common::TASK_DIR),
        json!({"meta": meta, "tasks": []}).to_string(),
    );
    dir.path().join(name)
}

/// `task` claimed by `agent` in the worktree `worktree` until `until`, written as an agent's command does.
pub(super) fn claim(project: &MemoryProject, task: &str, agent: &str, worktree: &str, until: &str) {
    let claim = atm_common::Claim::from_value(&json!({
        "task": task, "agent": agent, "worktree": worktree,
        "claimed_at": "2026-05-01T07:00:00Z", "lease_expires_at": until,
    }));
    project
        .open()
        .change(|work| {
            work.coordination.set_claim(task, &claim);
            Ok(())
        })
        .expect("claimed");
}

/// `task` added to the project's working tasks.
pub(super) fn add_task(project: &MemoryProject, value: &Value) {
    project
        .open()
        .change(|work| {
            work.tasks().push(task(value));
            Ok(())
        })
        .expect("added");
}

/// A project a fixture's workspace lists: in memory, or in a folder (for what is read from its working copy).
#[derive(Clone)]
pub(super) enum Listed {
    Memory(MemoryProject),
    Folder(std::path::PathBuf),
}

/// Workspaces in memory and the projects they list: `default` is always there.
pub(super) struct Fixture {
    /// Each workspace's projects, by ID, in order
    listed: Vec<(WorkspaceId, Vec<(String, Listed)>)>,
    /// atm's state folder, where a reviewer's drafts are kept: none that exists, unless a test gives one
    state: std::path::PathBuf,
}

impl Default for Fixture {
    fn default() -> Self {
        Self {
            listed: vec![(WorkspaceId::default_workspace(), Vec::new())],
            state: "/nonexistent/atm-state".into(),
        }
    }
}

impl Fixture {
    /// atm's state folder in `dir`, for what is kept there.
    pub fn with_state_dir(mut self, dir: &crate::test_dir::TestDir) -> Self {
        self.state = dir.path().join("state");
        self
    }

    /// `default` listing `project` as `p1`.
    pub fn of(project: MemoryProject) -> Self {
        Self::default().listing("default", "p1", project)
    }

    /// The workspace `workspace` (made when not there yet) listing `project` as `id` too.
    pub fn listing(mut self, workspace: &str, id: &str, project: MemoryProject) -> Self {
        self.workspace_mut(workspace)
            .push((id.into(), Listed::Memory(project)));
        self
    }

    /// The workspace `workspace` listing the project in `folder` as `id` too.
    pub fn listing_folder(mut self, workspace: &str, id: &str, folder: &std::path::Path) -> Self {
        self.workspace_mut(workspace)
            .push((id.into(), Listed::Folder(folder.to_path_buf())));
        self
    }

    /// The workspace `workspace`, listing nothing yet when it is new.
    pub fn with_workspace(mut self, workspace: &str) -> Self {
        self.workspace_mut(workspace);
        self
    }

    fn workspace_mut(&mut self, workspace: &str) -> &mut Vec<(String, Listed)> {
        let id = workspace_named(workspace);
        let at = self
            .listed
            .iter()
            .position(|(w, _)| *w == id)
            .unwrap_or_else(|| {
                self.listed.push((id, Vec::new()));
                self.listed.len() - 1
            });
        &mut self.listed[at].1
    }

    /// The runtime: its projects in memory opened by the `memory` scheme, each by its workspace and ID; those in
    /// folders by `file`.
    pub fn runtime(&self) -> AtmRuntime {
        let mut store = MemoryWorkspaceStore::new();
        let mut scheme = MemoryScheme::default();
        for (workspace, projects) in &self.listed {
            let mut entries = Vec::new();
            for (id, listed) in projects {
                let path = match listed {
                    Listed::Memory(project) => {
                        // By workspace too: two workspaces may each list a project of their own as `p1`
                        let name = format!("{workspace}.{id}");
                        scheme = scheme.with(&name, project.clone());
                        format!("memory:{name}")
                    }
                    Listed::Folder(folder) => folder.to_string_lossy().into_owned(),
                };
                entries.push(ProjectEntry::new(id, id, &path, JOINED));
            }
            store = store.with_projects(workspace, entries);
        }
        AtmRuntime::new(AtmConfig::new(self.state.clone()), Arc::new(store))
            .with_clock(Arc::new(FixedClock::at(NOW)))
            .with_environment(Arc::new(FakeEnvironment::default()))
            .with_scheme(Arc::new(scheme))
    }

    /// Its workspaces.
    pub fn workspaces(&self) -> Workspaces {
        Workspaces::of(self.runtime())
    }

    /// What the server shows of them.
    pub fn projects(&self) -> Projects {
        Projects::of(self.workspaces())
    }

    /// The project `id` of `default`, as a route gets it.
    ///
    /// # Panics
    /// It isn't there: the test fails.
    pub fn member(&self, id: &str) -> Member {
        self.workspaces()
            .default_workspace()
            .member(&project_named(id))
            .expect("the project")
    }
}

/// `id` as a workspace's ID, which a test gives as a valid one
pub(super) fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// `id` as a project's ID, which a test gives as a valid one
pub(super) fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

/// `text` as a route gets its query.
pub(super) fn query(text: &str) -> Query {
    QueryString(text).parse()
}

/// Each of atm-lib's refusals, with the status a route answers it with.
pub(super) fn refusals() -> [(Error, StatusCode); 6] {
    [
        (Error::Invalid("malformed".into()), StatusCode::BAD_REQUEST),
        (Error::NotFound("no such".into()), StatusCode::NOT_FOUND),
        (
            Error::TooLarge("too large".into()),
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        (Error::Refused("not shown".into()), StatusCode::FORBIDDEN),
        (Error::Conflict("claimed".into()), StatusCode::CONFLICT),
        (Error::failed("broken"), StatusCode::INTERNAL_SERVER_ERROR),
    ]
}

/// No headers.
pub(super) fn plain() -> HeaderMap {
    HeaderMap::new()
}

/// A request that has the version `tag` already.
pub(super) fn having(tag: &str) -> HeaderMap {
    let mut request = HeaderMap::new();
    request.insert(
        header::IF_NONE_MATCH,
        HeaderValue::from_str(tag).expect("a tag"),
    );
    request
}

/// An answer, read back.
pub(super) struct Answer {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Answer {
    /// The body as JSON (Null when it isn't JSON).
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or(Value::Null)
    }

    /// The body as JSON, without `generated_at`, which is the fixtures' time, first.
    ///
    /// # Panics
    /// The body isn't stamped with the fixtures' time, first: the test fails.
    pub fn unstamped(&self) -> Value {
        let mut body = self.json();
        if let Some(map) = body.as_object_mut() {
            assert_eq!(
                map.keys().next().map(String::as_str),
                Some("generated_at"),
                "stamped first"
            );
            assert_eq!(map.shift_remove("generated_at"), Some(json!(NOW_ISO)));
        }
        body
    }

    /// The header `name`, or an empty text.
    pub fn header(&self, name: &str) -> &str {
        self.headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
    }

    /// The `ETag`.
    pub fn tag(&self) -> String {
        self.header("etag").to_string()
    }

    /// The refusal's message, `{"error": …}`.
    pub fn error(&self) -> String {
        self.json()["error"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }
}

/// `response`, read.
pub(super) fn answer(response: Response) -> Answer {
    let status = response.status();
    let headers = response.headers().clone();
    let body = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime")
        .block_on(axum::body::to_bytes(response.into_body(), usize::MAX))
        .expect("the body")
        .to_vec();
    Answer {
        status,
        headers,
        body,
    }
}
