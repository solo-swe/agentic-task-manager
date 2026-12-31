mod annotations;
mod changes;
mod claims;
mod clashes;
mod conversation;
mod customization;
mod documents;
mod edits;
mod graph;
mod history;
mod inbox;
mod kanban;
mod list;
mod logo;
mod plan;
mod query;
mod reviews;
mod stats;
mod sync;
mod tab_pages;
mod tally;
mod task;
mod tasks;
#[cfg(test)]
pub(crate) mod test_support;
mod timeline;
mod work;
mod workspaces;

use atm_common::Instant;
use atm_common::json_text::to_json;
use atm_common::sha1::sha1_hex;
use atm_lib::project_pool::HeldProject;
use atm_lib::reviews::ReviewRef;
use atm_lib::workspaces::Member;
use atm_lib::workspaces::{project_id, workspace_id};
use atm_lib::{AtmRuntime, Workspace, Workspaces};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::{send, send_error};

pub use clashes::{is_settlement_path, serve_settlement};
pub use conversation::{is_conversation_path, serve_conversation_change};
pub use customization::{CUSTOMIZATION_PATH, serve_customization_change};
pub use edits::{is_task_path, serve_task_change};
use query::Query;
pub use query::QueryString;
pub use reviews::{is_reviews_path, serve_review_change};
pub use workspaces::{is_workspaces_path, serve_workspace_change};

const IMAGE_HEADERS: [(&str, &str); 3] = [
    (
        "Content-Security-Policy",
        "default-src 'none'; style-src 'unsafe-inline'; sandbox",
    ),
    ("X-Content-Type-Options", "nosniff"),
    ("Cache-Control", "no-cache"),
];

/// What the server shows: the workspaces of one running atm, through atm-lib (their summaries cached there).
pub struct Projects {
    workspaces: Workspaces,
}

impl Projects {
    /// The workspaces `workspaces` are: a real run's, or a unit test's of memory parts.
    #[must_use]
    pub fn of(workspaces: Workspaces) -> Self {
        Self { workspaces }
    }

    #[cfg(unix)]
    pub(crate) fn workspaces(&self) -> &Workspaces {
        &self.workspaces
    }

    fn runtime(&self) -> &AtmRuntime {
        self.workspaces.runtime()
    }
}

fn now_of(project: &Member) -> Instant {
    project.runtime.clock().now()
}

fn now_in(workspace: &Workspace) -> Instant {
    workspace.runtime().clock().now()
}

fn project_as_user(
    projects: &Projects,
    w: &str,
    p: &str,
) -> Result<(HeldProject, Instant), Box<Response>> {
    let Some(workspace) = workspace_id(w)
        .ok()
        .and_then(|w| projects.workspaces.get(&w))
    else {
        return Err(Box::new(send_error(
            StatusCode::NOT_FOUND,
            "unknown workspace",
        )));
    };
    let now = now_in(&workspace);
    project_id(p)
        .and_then(|p| workspace.member(&p))
        .and_then(|m| m.project_as_user())
        .map(|project| (project, now))
        .map_err(|e| Box::new(error_response(&e)))
}

fn etag<T: serde::Serialize + ?Sized>(parts: &T) -> String {
    format!("\"{}\"", &sha1_hex(to_json(parts).as_bytes())[..16])
}

#[derive(Debug, serde::Serialize)]
struct JsonAnswer<T> {
    generated_at: Instant,
    #[serde(flatten)]
    body: T,
}

fn stamped<T>(body: T, now: Instant) -> JsonAnswer<T> {
    JsonAnswer {
        generated_at: now,
        body,
    }
}

/// A change's body: JSON, checked to be when it came in, read as the request each route takes.
pub struct RequestBody(Vec<u8>);

impl RequestBody {
    /// The body `bytes` are; none when they aren't JSON.
    #[must_use]
    pub fn parse(bytes: Vec<u8>) -> Option<Self> {
        serde_json::from_slice::<serde::de::IgnoredAny>(&bytes).ok()?;
        Some(Self(bytes))
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    fn request<T: serde::de::DeserializeOwned>(&self) -> atm_common::Result<T> {
        atm_lib::review_requests::request_from(&mut serde_json::Deserializer::from_slice(&self.0))
    }

    fn object_request<T: serde::de::DeserializeOwned>(&self) -> atm_common::Result<T> {
        serde_json::from_slice::<JsonObject>(&self.0).map_err(|_| {
            atm_common::Error::Invalid("not this request: the body is an object".into())
        })?;
        self.request()
    }
}

struct JsonObject {
    fields: usize,
}

impl<'de> serde::Deserialize<'de> for JsonObject {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;
        impl<'de> serde::de::Visitor<'de> for ObjectVisitor {
            type Value = JsonObject;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<JsonObject, A::Error> {
                let mut fields = 0;
                while map
                    .next_entry::<serde::de::IgnoredAny, serde::de::IgnoredAny>()?
                    .is_some()
                {
                    fields += 1;
                }
                Ok(JsonObject { fields })
            }
        }
        deserializer.deserialize_map(ObjectVisitor)
    }
}

fn ok_json<T: serde::Serialize + ?Sized>(body: &T, tag: Option<&str>) -> Response {
    send(
        StatusCode::OK,
        serde_json::to_vec(body).expect("JSON values always serialize"),
        "application/json",
        tag,
        &[],
    )
}

fn unchanged(request: &HeaderMap, tag: &str) -> bool {
    request
        .get(axum::http::header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
        == Some(tag)
}

fn not_modified(tag: &str, headers: &[(&str, &str)]) -> Response {
    send(
        StatusCode::NOT_MODIFIED,
        Vec::new(),
        "application/json",
        Some(tag),
        headers,
    )
}

fn status_of(error: &atm_common::Error) -> StatusCode {
    match error {
        atm_common::Error::Invalid(_) => StatusCode::BAD_REQUEST,
        atm_common::Error::NotFound(_) => StatusCode::NOT_FOUND,
        atm_common::Error::TooLarge(_) => StatusCode::PAYLOAD_TOO_LARGE,
        atm_common::Error::Refused(_) => StatusCode::FORBIDDEN,
        atm_common::Error::Conflict(_) => StatusCode::CONFLICT,
        atm_common::Error::Failed { .. } => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

fn error_response(error: &atm_common::Error) -> Response {
    send_error(status_of(error), &error.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProjectRead {
    Tasks,
    Task(String),
    TaskChanges(String),
    Stats,
    Sync,
    Tally,
    Kanban,
    List,
    GraphPage,
    ProgressPage,
    Graph,
    Sprints,
    Releases,
    Work,
    Clashes,
    History,
    Documents,
    Files,
    Claims,
    Worktrees,
    Logo,
    Reviews,
    UnsavedLive,
    Review(ReviewRef),
    ReviewFiles(ReviewRef),
    Drafts(ReviewRef),
    ReviewChanges(ReviewRef),
    Asked,
    Timeline,
    Annotations,
}

impl ProjectRead {
    fn named(rest: &[&str]) -> Option<Self> {
        let review = |cr: &str| ReviewRef(cr.to_string());
        Some(match rest {
            ["tasks"] => Self::Tasks,
            ["tasks", key] if !key.is_empty() => Self::Task((*key).to_string()),
            ["tasks", key, "changes"] if !key.is_empty() => Self::TaskChanges((*key).to_string()),
            ["stats"] => Self::Stats,
            ["sync"] => Self::Sync,
            ["tally"] => Self::Tally,
            ["kanban"] => Self::Kanban,
            ["list"] => Self::List,
            ["graph-page"] => Self::GraphPage,
            ["progress-page"] => Self::ProgressPage,
            ["graph"] => Self::Graph,
            ["sprints"] => Self::Sprints,
            ["releases"] => Self::Releases,
            ["work"] => Self::Work,
            ["clashes"] => Self::Clashes,
            ["history"] => Self::History,
            ["documents"] => Self::Documents,
            ["files"] => Self::Files,
            ["claims"] => Self::Claims,
            ["worktrees"] => Self::Worktrees,
            ["logo"] => Self::Logo,
            ["reviews"] => Self::Reviews,
            ["reviews", atm_lib::review_pages::UNSAVED_LIVE] => Self::UnsavedLive,
            ["reviews", cr] if !cr.is_empty() => Self::Review(review(cr)),
            ["reviews", cr, "drafts"] if !cr.is_empty() => Self::Drafts(review(cr)),
            ["reviews", cr, "files"] if !cr.is_empty() => Self::ReviewFiles(review(cr)),
            ["reviews", cr, "changes"] if !cr.is_empty() => Self::ReviewChanges(review(cr)),
            ["inbox", "asked"] => Self::Asked,
            ["timeline"] => Self::Timeline,
            ["annotations"] => Self::Annotations,
            _ => return None,
        })
    }
}

fn serve_project_read(
    workspace: &Workspace,
    id: &str,
    read: ProjectRead,
    query: &Query,
    request: &HeaderMap,
) -> Response {
    let project = match project_id(id).and_then(|id| workspace.member(&id)) {
        Ok(project) => project,
        Err(e) => return error_response(&e),
    };
    let project = &project;
    match read {
        ProjectRead::Tasks => tasks::get_tasks(project, query, request),
        ProjectRead::Task(key) => task::get_task(project, &key, query, request),
        ProjectRead::TaskChanges(key) => task::get_task_changes(project, &key, query),
        ProjectRead::Stats => stats::get_stats(project, query),
        ProjectRead::Sync => sync::get_sync(project),
        ProjectRead::Tally => tally::get_tally(project, query),
        ProjectRead::Kanban => kanban::get_kanban(project, query),
        ProjectRead::List => list::get_list(project, query),
        ProjectRead::GraphPage => tab_pages::get_graph_page(project, query),
        ProjectRead::ProgressPage => tab_pages::get_progress_page(project, query),
        ProjectRead::Graph => graph::get_graph(project),
        ProjectRead::Sprints => plan::get_sprints(project, request),
        ProjectRead::Releases => plan::get_releases(project, request),
        ProjectRead::Work => work::get_work(project),
        ProjectRead::Clashes => clashes::get_clashes(project),
        ProjectRead::History => history::get_history(project),
        ProjectRead::Documents => documents::get_document(project, query, request),
        ProjectRead::Files => documents::get_file(project, query, request),
        ProjectRead::Logo => logo::get_logo(project, request),
        ProjectRead::Worktrees => claims::get_worktrees(project, request),
        ProjectRead::Claims => claims::get_claims(project, request),
        ProjectRead::Reviews => reviews::get_reviews(project, query),
        ProjectRead::UnsavedLive => reviews::get_unsaved_live(project, query, request),
        ProjectRead::Review(review) => reviews::get_review(project, &review, query, request),
        ProjectRead::ReviewFiles(review) => reviews::get_review_files(project, &review, query),
        ProjectRead::Drafts(review) => reviews::get_drafts(project, &review),
        ProjectRead::ReviewChanges(review) => {
            reviews::wait_for_review_change(project, &review, query)
        }
        ProjectRead::Asked => inbox::get_asked(project, request),
        ProjectRead::Timeline => timeline::get_timeline(project, query, request),
        ProjectRead::Annotations => annotations::get_annotations(project, query),
    }
}

fn serve_workspace_read(
    projects: &Projects,
    rest: &str,
    query: &Query,
    request: &HeaderMap,
) -> Response {
    let parts: Vec<&str> = rest.split('/').collect();
    let Some(workspace) = parts
        .first()
        .and_then(|w| workspace_id(w).ok())
        .and_then(|w| projects.workspaces.get(&w))
    else {
        return send_error(StatusCode::NOT_FOUND, "unknown workspace");
    };
    let workspace = workspace.as_ref();
    match parts[1..] {
        ["projects"] => {
            let _ = projects.workspaces.opened(workspace.id());
            workspaces::get_projects(workspace, request)
        }
        ["search"] => workspaces::get_search(workspace, query),
        ["changes"] => changes::wait_for_changes(workspace, query, changes::QUIET_WAIT),
        ["members"] => workspaces::get_members(workspace, request),
        ["timeline"] => timeline::get_all_timeline(workspace, query, request),
        ["projects", id, ref rest @ ..] if !id.is_empty() => match ProjectRead::named(rest) {
            Some(read) => serve_project_read(workspace, id, read, query, request),
            None => send_error(StatusCode::NOT_FOUND, "not found"),
        },
        _ => send_error(StatusCode::NOT_FOUND, "not found"),
    }
}

/// The reads past the page, its assets and whoami; everything else is 404.
#[must_use]
pub fn serve(
    projects: &Projects,
    path: &str,
    query: QueryString<'_>,
    request: &HeaderMap,
) -> Response {
    let query = &query.parse();
    if path == "/api/v2/workspaces" {
        return workspaces::get_workspaces(projects);
    }
    if path == CUSTOMIZATION_PATH {
        return customization::get_customization(projects, request);
    }
    if let Some(rest) = path.strip_prefix("/api/v2/workspaces/") {
        return serve_workspace_read(projects, rest, query, request);
    }
    let default = projects.workspaces.default_workspace();
    let default = default.as_ref();
    if path == "/api/projects" {
        let _ = projects.workspaces.opened(default.id());
        return workspaces::get_projects(default, request);
    }
    if path == "/api/search" {
        return workspaces::get_search(default, query);
    }
    if path == "/api/timeline" {
        return timeline::get_all_timeline(default, query, request);
    }
    if let Some(rest) = path.strip_prefix("/api/v1/projects/")
        && let Some((id, route)) = rest.split_once('/')
        && !id.is_empty()
        && let Some(
            read @ (ProjectRead::Tasks
            | ProjectRead::Task(_)
            | ProjectRead::Stats
            | ProjectRead::Sync
            | ProjectRead::Tally
            | ProjectRead::Kanban
            | ProjectRead::List
            | ProjectRead::GraphPage
            | ProjectRead::ProgressPage
            | ProjectRead::Graph
            | ProjectRead::Sprints
            | ProjectRead::Releases
            | ProjectRead::Work
            | ProjectRead::Clashes
            | ProjectRead::History
            | ProjectRead::Documents
            | ProjectRead::Files
            | ProjectRead::Reviews
            | ProjectRead::Review(_)
            | ProjectRead::ReviewFiles(_)
            | ProjectRead::ReviewChanges(_)
            | ProjectRead::Asked
            | ProjectRead::Timeline),
        ) = ProjectRead::named(&route.split('/').collect::<Vec<_>>())
    {
        return serve_project_read(default, id, read, query, request);
    }
    if let Some(rest) = path.strip_prefix("/p/")
        && let Some((id, name)) = rest.split_once('/')
        && !id.is_empty()
        && let Some(read) = match name {
            "claims.json" => Some(ProjectRead::Claims),
            "worktrees.json" => Some(ProjectRead::Worktrees),
            "logo" => Some(ProjectRead::Logo),
            _ => None,
        }
    {
        return serve_project_read(default, id, read, query, request);
    }
    send_error(StatusCode::NOT_FOUND, "not found")
}

#[cfg(test)]
mod tests;
