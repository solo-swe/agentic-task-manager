//! The routes' unit tests' fixtures (AGENTS.md, Testing conventions; ADR-013 §5): atm-lib's [`MemoryRuntime`], an
//! `AtmRuntime` of memory parts, given the projects each test needs and what they hold. A route is a mapping
//! of atm-lib onto HTTP: a test builds the state that gives each class of answer, and checks what the route makes of
//! it (the status, the body, the `ETag`, the headers). A test keeps its [`MemoryRuntime`] and writes to the project it
//! lists (`atm.open("p1")`), so an `ETag` is seen to move with what it depends on.

use atm_common::{Error, Instant, ProjectId, Task, WorkspaceId};
use atm_lib::MemoryStore;
use atm_lib::runtime::MemoryRuntime;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use serde_json::{Map, Value, json};

use super::QueryString;
use super::query::Query;

/// The fixtures' time: 2026-05-01T08:00:30Z
pub(super) const NOW: Instant = MemoryRuntime::NOW;
/// [`NOW`] as an answer is stamped with it
pub(super) const NOW_ISO: &str = "2026-05-01T08:00:30Z";

/// A task from its JSON.
pub(super) fn task(value: &Value) -> Task {
    serde_json::from_value::<Task>(value.clone()).expect("a task")
}

/// Task data in memory with these tasks (JSON) and `meta`, no archive.
pub(super) fn project_with(tasks: &Value, meta: &Value) -> MemoryStore {
    let tasks = tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(task)
        .collect();
    let meta: Map<String, Value> = meta.as_object().cloned().unwrap_or_default();
    MemoryStore::new(tasks, Vec::new(), &meta).expect("task data")
}

/// Task data in memory with these tasks, named `App`.
pub(super) fn project(tasks: &Value) -> MemoryStore {
    project_with(tasks, &json!({"project": "App"}))
}

/// A project in the folder `name` of `dir`, its task data `{meta, tasks: []}`, not in git: its folder.
pub(super) fn folder_project(
    dir: &atm_common::test_dir::TestDir,
    name: &str,
    meta: &Value,
) -> std::path::PathBuf {
    dir.with_file(
        &format!("{name}/{}/tasks.json", atm_common::TASK_DIR),
        json!({"meta": meta, "tasks": []}).to_string(),
    );
    dir.path().join(name)
}

/// The project `p1`, listed in a folder of `dir` whose task file isn't JSON: there, but it can't be opened.
pub(super) fn unopenable(dir: &atm_common::test_dir::TestDir) -> atm_lib::workspaces::Member {
    dir.with_file(
        &format!("broken/{}/tasks.json", atm_common::TASK_DIR),
        "not JSON",
    );
    MemoryRuntime::default()
        .listing_folder("default", "p1", &dir.path().join("broken"))
        .member("p1")
}

/// `task` of `atm`'s project `p1` claimed by `agent` in the worktree `worktree` until `until`, written as an agent's
/// command does.
pub(super) fn claim(atm: &MemoryRuntime, task: &str, agent: &str, worktree: &str, until: &str) {
    let claim: atm_common::Claim = serde_json::from_value(json!({
        "task": task, "agent": agent, "worktree": worktree,
        "claimed_at": "2026-05-01T07:00:00Z", "lease_expires_at": until,
    }))
    .expect("a claim");
    atm.open("p1")
        .change(|work| {
            work.coordination
                .set_claim(&atm_common::TaskId::parse(task).unwrap(), &claim);
            Ok(())
        })
        .expect("claimed");
}

/// `task` added to the working tasks of `atm`'s project `p1`.
pub(super) fn add_task(atm: &MemoryRuntime, value: &Value) {
    atm.open("p1")
        .change(|work| {
            work.tasks().push(task(value));
            Ok(())
        })
        .expect("added");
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
