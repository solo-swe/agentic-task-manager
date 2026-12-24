//! The REST API (docs/multi-project-api.md; ADR-003 §5), one module per area, as atm-cli's commands are:
//!
//! - [`workspaces`]: the workspaces (`/api/v2/workspaces`), a workspace's projects with their summaries
//!   (`…/<w>/projects`) and search across them (`…/<w>/search`); [`changes`]: its changes and a project's, waited
//!   for (`…/<w>/changes`);
//! - [`tasks`]: a project's tasks with what atm derives for them (`…/<w>/projects/<p>/tasks`);
//! - [`claims`]: its claims and worktrees; [`logo`]: its logo;
//! - [`documents`]: its files for the document viewer (`documents?path=`, `files?path=`);
//! - [`inbox`]: *Asked of you*, the questions other projects' inboxes ask about what it left there (ATM-814);
//! - [`reviews`]: its code reviews (POST, PATCH, PUT; ATM-572), its tasks' [`edits`] (an inbox item added, a task's
//!   definition, an inbox item's status; ATM-1171, ATM-1182) and a task's [`conversation`] (ATM-1169), the workspaces'
//!   changes in [`workspaces`] (ATM-841), and the user's [`customization`] (ATM-903), the only routes that change
//!   anything, behind the same checks.
//!
//! The v1 routes (`/api/projects`, `/api/search`, `/api/v1/projects/<p>/…`, `/p/<p>/…`) are the same for the `default`
//! workspace. Each through atm-lib, on a snapshot of the project opened for the request; each read with an `ETag`, so
//! a poll of something unchanged gets a 304. One project's broken files never break the list of all projects
//! (docs/security-review.md F18). This module has what they share, and the dispatch by path.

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
mod logo;
mod plan;
mod query;
mod reviews;
mod stats;
mod sync;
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

/// A project's own image (a logo, an image the document viewer shows), which could be an SVG with a script: shown as
/// an image, never run.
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

    /// The workspaces it shows: what corridor's subscriptions check (Linux and macOS only, as the socket).
    #[cfg(unix)]
    pub(crate) fn workspaces(&self) -> &Workspaces {
        &self.workspaces
    }

    /// The runtime they are kept and opened with.
    fn runtime(&self) -> &AtmRuntime {
        self.workspaces.runtime()
    }
}

/// The time an answer about `project` is given at, by the clock it was opened with.
fn now_of(project: &Member) -> Instant {
    project.runtime.clock().now()
}

/// The time an answer about `workspace` is given at, by its clock.
fn now_in(workspace: &Workspace) -> Instant {
    workspace.runtime().clock().now()
}

/// The project `p` of the workspace `w`, opened as the user at the machine (never an agent's identity), and the time
/// its answer is given at; or the answer refusing it (an unknown workspace or project), boxed as the rare case.
fn project_as_user(
    projects: &Projects,
    w: &str,
    p: &str,
) -> Result<(atm_lib::Project, Instant), Box<Response>> {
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

/// A strong `ETag` from what a response depends on (several parts a tuple, written as a list).
fn etag<T: serde::Serialize + ?Sized>(parts: &T) -> String {
    format!("\"{}\"", &sha1_hex(to_json(parts).as_bytes())[..16])
}

/// A JSON answer: `generated_at` first, as every one has it, then its body's fields.
#[derive(Debug, serde::Serialize)]
struct JsonAnswer<T> {
    generated_at: Instant,
    #[serde(flatten)]
    body: T,
}

/// `body` stamped with `now` ([`JsonAnswer`]).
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

    /// How many bytes it is.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// The body read as the request `T`.
    ///
    /// # Errors
    /// `Invalid` naming what doesn't fit (an unknown field, a missing one).
    fn request<T: serde::de::DeserializeOwned>(&self) -> atm_common::Result<T> {
        atm_lib::review_requests::request_from(&mut serde_json::Deserializer::from_slice(&self.0))
    }

    /// The body read as the request `T`, when it is an object: a list would fill a request's fields in order.
    ///
    /// # Errors
    /// `Invalid` when it isn't an object, or as [`RequestBody::request`].
    fn object_request<T: serde::de::DeserializeOwned>(&self) -> atm_common::Result<T> {
        serde_json::from_slice::<JsonObject>(&self.0).map_err(|_| {
            atm_common::Error::Invalid("not this request: the body is an object".into())
        })?;
        self.request()
    }
}

/// A JSON object, whatever it holds: what an object request's body is checked to be, and how many fields it has (a
/// removal's body is an empty one).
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
        to_json(body).into_bytes(),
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

/// atm-lib's errors as HTTP statuses, the one mapping every route uses (ATM-664): a malformed request, no such
/// thing, one too large, one atm doesn't show, one another holds; anything else is the server's.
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

/// An error's answer: its status ([`status_of`]) and its message.
fn error_response(error: &atm_common::Error) -> Response {
    send_error(status_of(error), &error.to_string())
}

/// A read about one project.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ProjectRead {
    Tasks,
    /// One task by any reference, with the tasks it links (ATM-1222)
    Task(String),
    /// One working task's revisions and what an undo and a redo of it would do (ATM-1246)
    TaskChanges(String),
    /// Its stats, progress and forecast (ATM-722)
    Stats,
    /// How its syncing has gone (ATM-1215)
    Sync,
    /// Its tasks counted and the values its filters offer (ATM-1221)
    Tally,
    /// Its tasks as the dependency graph draws them (ATM-1224)
    Graph,
    /// Its sprints with their figures (ATM-1256)
    Sprints,
    /// Its releases with their figures and notes (ATM-1256)
    Releases,
    /// Its agent work as the Agents tab draws it (ATM-1231)
    Work,
    /// Its tasks' clashes for a person to settle (ATM-1219)
    Clashes,
    /// Its tasks as the progress tab and the activity chart read them (ATM-1232)
    History,
    Documents,
    Files,
    Claims,
    Worktrees,
    Logo,
    Reviews,
    /// The working copy as an unsaved live view (ATM-628), nothing stored
    UnsavedLive,
    Review(ReviewRef),
    /// The user's drafts on a review (ATM-612)
    Drafts(ReviewRef),
    /// The questions other projects' inboxes ask about what it left there (ATM-814)
    Asked,
    /// Its timeline (ATM-816)
    Timeline,
    /// What is behind its lines (ATM-1133)
    Annotations,
}

impl ProjectRead {
    /// The read a project's route names past `projects/<p>/` (v2's, which v1's `api/v1/projects/<p>/` and `p/<p>/`
    /// have a part of each).
    fn named(rest: &[&str]) -> Option<Self> {
        let review = |cr: &str| ReviewRef(cr.to_string());
        Some(match rest {
            ["tasks"] => Self::Tasks,
            ["tasks", key] if !key.is_empty() => Self::Task((*key).to_string()),
            ["tasks", key, "changes"] if !key.is_empty() => Self::TaskChanges((*key).to_string()),
            ["stats"] => Self::Stats,
            ["sync"] => Self::Sync,
            ["tally"] => Self::Tally,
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
            // An unsaved live view (ATM-628): `live` is never a review's reference
            ["reviews", atm_lib::review_pages::UNSAVED_LIVE] => Self::UnsavedLive,
            ["reviews", cr] if !cr.is_empty() => Self::Review(review(cr)),
            ["reviews", cr, "drafts"] if !cr.is_empty() => Self::Drafts(review(cr)),
            ["inbox", "asked"] => Self::Asked,
            ["timeline"] => Self::Timeline,
            ["annotations"] => Self::Annotations,
            _ => return None,
        })
    }
}

/// A read about project `id` of `workspace`.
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
        ProjectRead::Task(key) => task::get_task(project, &key, query),
        ProjectRead::TaskChanges(key) => task::get_task_changes(project, &key, query),
        ProjectRead::Stats => stats::get_stats(project, query),
        ProjectRead::Sync => sync::get_sync(project),
        ProjectRead::Tally => tally::get_tally(project, query),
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
        ProjectRead::Drafts(review) => reviews::get_drafts(project, &review),
        ProjectRead::Asked => inbox::get_asked(project, request),
        ProjectRead::Timeline => timeline::get_timeline(project, query, request),
        ProjectRead::Annotations => annotations::get_annotations(project, query),
    }
}

/// The v2 reads, past `/api/v2/workspaces/`: `<w>/projects`, `<w>/search`, `<w>/projects/<p>/<route>`.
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
            // Opening a workspace's list is opening the workspace: the last opened is the one `/` goes to. A choice
            // of view, the one thing a read records (ADR-003 §5); written only when it changes, and one that can't be
            // written isn't the read's failure
            let _ = projects.workspaces.opened(workspace.id());
            workspaces::get_projects(workspace, request)
        }
        ["search"] => workspaces::get_search(workspace, query),
        // Its changes, and a project's, waited for: the page's long poll (ATM-1213)
        ["changes"] => changes::wait_for_changes(workspace, query, changes::QUIET_WAIT),
        // Its projects as its file lists them (ATM-844): read without opening it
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
    // The v1 routes: the default workspace's
    let default = projects.workspaces.default_workspace();
    let default = default.as_ref();
    if path == "/api/projects" {
        // The dashboard reads `default`'s list here: opening it, as `…/default/projects` would
        let _ = projects.workspaces.opened(default.id());
        return workspaces::get_projects(default, request);
    }
    if path == "/api/search" {
        return workspaces::get_search(default, query);
    }
    if path == "/api/timeline" {
        return timeline::get_all_timeline(default, query, request);
    }
    // `api/v1/projects/<p>/…`: its tasks, files and reviews; `p/<p>/…`: its claims, worktrees and logo
    if let Some(rest) = path.strip_prefix("/api/v1/projects/")
        && let Some((id, route)) = rest.split_once('/')
        && !id.is_empty()
        && let Some(
            read @ (ProjectRead::Tasks
            | ProjectRead::Task(_)
            | ProjectRead::Stats
            | ProjectRead::Sync
            | ProjectRead::Tally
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
