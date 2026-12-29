use atm_common::{Error, Instant, ProjectId, Task, WorkspaceId};
use atm_lib::MemoryStore;
use atm_lib::runtime::MemoryRuntime;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use serde_json::{Map, Value, json};

use super::QueryString;
use super::query::Query;

pub(super) const NOW: Instant = MemoryRuntime::NOW;
pub(super) const NOW_ISO: &str = "2026-05-01T08:00:30Z";

pub(crate) fn task(value: &Value) -> Task {
    serde_json::from_value::<Task>(value.clone()).expect("a task")
}

pub(crate) fn project_with(tasks: &Value, meta: &Value) -> MemoryStore {
    let tasks = tasks
        .as_array()
        .expect("a list of tasks")
        .iter()
        .map(task)
        .collect();
    let meta: Map<String, Value> = meta.as_object().cloned().unwrap_or_default();
    MemoryStore::new(tasks, Vec::new(), &meta).expect("task data")
}

pub(crate) fn project(tasks: &Value) -> MemoryStore {
    project_with(tasks, &json!({"project": "App"}))
}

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

pub(super) fn unopenable(dir: &atm_common::test_dir::TestDir) -> atm_lib::workspaces::Member {
    dir.with_file(
        &format!("broken/{}/tasks.json", atm_common::TASK_DIR),
        "not JSON",
    );
    MemoryRuntime::default()
        .listing_folder("default", "p1", &dir.path().join("broken"))
        .member("p1")
}

pub(crate) fn claim(atm: &MemoryRuntime, task: &str, agent: &str, worktree: &str, until: &str) {
    let claim: atm_common::Claim = serde_json::from_value(json!({
        "task": task, "agent": agent, "worktree": worktree,
        "claimed_at": "2026-05-01T07:00:00Z", "lease_expires_at": until,
    }))
    .expect("a claim");
    atm.open("p1")
        .write_records(
            &[],
            &[atm_lib::changes::ClaimChange::Set(
                atm_common::TaskId::parse(task).unwrap(),
                claim,
            )],
        )
        .expect("claimed");
}

pub(crate) fn add_task(atm: &MemoryRuntime, value: &Value) {
    atm.open("p1")
        .write_records(
            &[atm_lib::changes::RecordWrite::CreateTask(
                atm_lib::TaskPlace::Working,
                Box::new(task(value)),
            )],
            &[],
        )
        .expect("added");
}

pub(super) fn workspace_named(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

pub(super) fn project_named(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

pub(super) fn query(text: &str) -> Query {
    QueryString(text).parse()
}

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

pub(super) fn plain() -> HeaderMap {
    HeaderMap::new()
}

pub(super) fn having(tag: &str) -> HeaderMap {
    let mut request = HeaderMap::new();
    request.insert(
        header::IF_NONE_MATCH,
        HeaderValue::from_str(tag).expect("a tag"),
    );
    request
}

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
