//! The workspaces, a workspace's projects with their summaries, and search across them (docs/multi-project-api.md
//! §2.4, §2.8, §3); and the workspaces' changes, for the webapp (ATM-841, docs/workspaces-sidebar-design.md §8), each
//! one atm-lib call as the user at the machine, the one the app's command and `atm workspace` make. `serve_request` has
//! checked a change first, as a review or inbox change: the Host, the server's own Origin, the session token, a JSON
//! body of at most 1 MB (I11).
//!
//! | Method | Resource | Body | Does |
//! |---|---|---|---|
//! | POST | `/api/v2/workspaces` | `{id, name?, icon?, color?}` | a workspace made |
//! | PATCH | `…/<w>` | `{name?, icon?, color?, order?: {before?}}` | its look, its place, or both |
//! | DELETE | `…/<w>` | `{}` | it deleted; its projects stay |
//! | POST | `…/<w>/projects` | `{workspace, project}` | a project atm knows joins it, by its ID in that workspace |
//! | PATCH | `…/<w>/projects/<p>` | `{before}` | a project moves in its order: before `before`, or last for null |
//! | DELETE | `…/<w>/projects/<p>` | `{}` | a project leaves it; its folder and tasks stay |
//!
//! A project joins by its ID only, never by a path: a folder is the app's alone (its picker).

use atm_common::Instant;
use atm_common::json_text::to_json;
use atm_common::workspace_record::Registration;
use atm_lib::Workspace;
use atm_lib::workspaces::{
    KnownProject, NewWorkspace, ProjectPlace, WorkspaceChange, project_id, workspace_id,
};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use serde::Serialize;

use super::query::Query;
use super::{JsonObject, Projects, RequestBody, error_response, etag, now_in, ok_json, stamped};
use crate::{send, send_conditional, send_error};

/// Whether `path` is one of the workspaces' change routes' resources (the table above), where a POST, PATCH or DELETE
/// may change something.
#[must_use]
pub fn is_workspaces_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        ["", "api", "v2", "workspaces"]
            | ["", "api", "v2", "workspaces", _]
            | ["", "api", "v2", "workspaces", _, "projects"]
            | ["", "api", "v2", "workspaces", _, "projects", _]
    )
}

/// One of the change routes of the table above.
enum Route<'a> {
    Create,
    Change(&'a str),
    Delete(&'a str),
    AddProject(&'a str),
    MoveProject(&'a str, &'a str),
    RemoveProject(&'a str, &'a str),
}

/// The route for `method` on `resource` (past `workspaces`): a resource no route has is 404, one the method isn't for
/// 405.
fn route<'a>(
    method: &Method,
    resource: &[&'a str],
) -> Result<Route<'a>, (StatusCode, &'static str)> {
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::Create,
        ("PATCH", [w]) => Route::Change(w),
        ("DELETE", [w]) => Route::Delete(w),
        ("POST", [w, "projects"]) => Route::AddProject(w),
        ("PATCH", [w, "projects", p]) => Route::MoveProject(w, p),
        ("DELETE", [w, "projects", p]) => Route::RemoveProject(w, p),
        (_, [] | [_] | [_, "projects"] | [_, "projects", _]) => {
            return Err((StatusCode::METHOD_NOT_ALLOWED, "not with this method"));
        }
        _ => return Err((StatusCode::NOT_FOUND, "not found")),
    })
}

/// A workspace deleted: which, and that it is.
#[derive(Serialize)]
struct WorkspaceDeletion<'a> {
    workspace: &'a str,
    deleted: bool,
}

/// `GET …/<w>/projects`'s body: its projects, and its remote ones (ATM-1043), which this server only lists.
#[derive(Serialize)]
struct ProjectsAnswer<T, R> {
    projects: T,
    remote: R,
}

/// `GET …/<w>/members`'s body: its projects, and its remote ones as its file lists them (ATM-1053).
#[derive(Serialize)]
struct MembersAnswer<T, R> {
    members: T,
    remote: R,
}

/// The answer to a change: `status` with what atm-lib answered, stamped `now`; or its refusal.
fn answer<T: Serialize>(
    status: StatusCode,
    result: atm_common::Result<T>,
    now: Instant,
) -> Response {
    match result {
        Ok(value) => send(
            status,
            to_json(&stamped(value, now)).into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// A workspaces' change, to its route by method and resource.
#[must_use]
pub fn serve_workspace_change(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: &RequestBody,
) -> Response {
    let resource: Vec<&str> = match path.strip_prefix("/api/v2/workspaces") {
        Some("") => Vec::new(),
        Some(rest) => match rest.strip_prefix('/') {
            Some(rest) => rest.split('/').collect(),
            None => return send_error(StatusCode::NOT_FOUND, "not found"),
        },
        None => return send_error(StatusCode::NOT_FOUND, "not found"),
    };
    if resource.iter().any(|part| part.is_empty()) {
        return send_error(StatusCode::NOT_FOUND, "not found");
    }
    let route = match route(method, &resource) {
        Ok(route) => route,
        Err((status, why)) => return send_error(status, why),
    };
    let workspaces = &projects.workspaces;
    let now = projects.runtime().clock().now();
    match route {
        Route::Create => answer(
            StatusCode::CREATED,
            body.object_request::<NewWorkspace>()
                .and_then(|new| workspaces.create_with(&new)),
            now,
        ),
        Route::Change(w) => answer(
            StatusCode::OK,
            body.object_request::<WorkspaceChange>()
                .and_then(|change| workspaces.change(&workspace_id(w)?, &change)),
            now,
        ),
        Route::Delete(w) => answer(
            StatusCode::OK,
            body.object_request::<JsonObject>()
                .and_then(|_| workspace_id(w))
                .and_then(|w| match workspaces.get(&w) {
                    Some(_) => workspaces.delete(&w),
                    None => Err(atm_common::Error::NotFound("unknown workspace".into())),
                })
                .map(|()| WorkspaceDeletion {
                    workspace: w,
                    deleted: true,
                }),
            now,
        ),
        Route::AddProject(w) => {
            let added = body.object_request::<KnownProject>().and_then(|known| {
                workspaces.add_known_project(&workspace_id(w)?, &known.workspace, &known.project)
            });
            // Made when it joined; already there, as it was
            let status = match &added {
                Ok(added) if added.result == Registration::Added => StatusCode::CREATED,
                _ => StatusCode::OK,
            };
            answer(status, added, now)
        }
        Route::MoveProject(w, p) => answer(
            StatusCode::OK,
            body.object_request::<ProjectPlace>().and_then(|place| {
                workspaces.move_listed_project(&workspace_id(w)?, &project_id(p)?, &place)
            }),
            now,
        ),
        Route::RemoveProject(w, p) => answer(
            StatusCode::OK,
            body.object_request::<JsonObject>()
                .and_then(|_| workspaces.remove_listed_project(&workspace_id(w)?, &project_id(p)?)),
            now,
        ),
    }
}

/// `GET /api/v2/workspaces`: the workspaces, with how many projects each lists, and the one opened last.
pub(super) fn get_workspaces(projects: &Projects) -> Response {
    ok_json(
        &stamped(
            projects.workspaces.summary(),
            projects.runtime().clock().now(),
        ),
        None,
    )
}

/// `GET …/<w>/projects` (`/api/projects` for `default`): a workspace's projects, with their summaries. The `ETag`
/// changes with its file, and with each project's task data, claims, worktrees, logo and the day; the list is made
/// only when it changed.
pub(super) fn get_projects(workspace: &Workspace, request: &HeaderMap) -> Response {
    let now = now_in(workspace);
    let listing = workspace.listing();
    let tag = etag(&listing.stamp);
    let body = move || {
        let (projects, remote) = (listing.projects(), listing.remote());
        to_json(&stamped(ProjectsAnswer { projects, remote }, now)).into_bytes()
    };
    send_conditional(request, &tag, body, "application/json", &[])
}

/// `GET …/<w>/members` (ATM-844): a workspace's projects as its file lists them, `{members: [{id, name, path,
/// missing, …}], remote: [{machine, machine_name, workspace, all, id, name}]}`, for the Workspaces screen, which lists
/// any workspace's projects, its remote ones too (ATM-1053). Unlike `…/<w>/projects` it doesn't open the workspace,
/// reads no project's tasks and reaches no machine; tagged by the list, so a poll of it unchanged is a 304.
pub(super) fn get_members(workspace: &Workspace, request: &HeaderMap) -> Response {
    let members = workspace.members();
    let remote = workspace.remote_members();
    let body = MembersAnswer { members, remote };
    let tag = etag(&("members", &body));
    send_conditional(
        request,
        &tag,
        || to_json(&stamped(body, now_in(workspace))).into_bytes(),
        "application/json",
        &[],
    )
}

/// `GET …/<w>/search?q=` (`/api/search`): per project, the IDs of the working tasks (not the archive) in which every
/// word of the query appears, case-insensitively, as the dashboard's own search finds them; the project's name counts
/// as part of every task's text. `{}` for an empty query.
pub(super) fn get_search(workspace: &Workspace, query: &Query) -> Response {
    // Stamped as every JSON answer is (ATM-672, audit H13); a reader takes the project entries, lists, beside it
    ok_json(
        &stamped(workspace.search(query.parameter("q")), now_in(workspace)),
        None,
    )
}

#[cfg(test)]
mod tests;
