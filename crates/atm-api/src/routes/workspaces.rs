use atm_common::Instant;
use atm_common::json_text::to_json;
use atm_common::workspace_record::Registration;
use atm_lib::Workspace;
use atm_lib::workspaces::{
    KnownProject, NewWorkspace, ProjectPlace, WorkspaceChange, WorkspaceDeletion, WorkspaceMembers,
    WorkspaceProjects, project_id, workspace_id,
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

enum Route<'a> {
    Create,
    Change(&'a str),
    Delete(&'a str),
    AddProject(&'a str),
    MoveProject(&'a str, &'a str),
    RemoveProject(&'a str, &'a str),
}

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
                    Some(_) => workspaces.delete(&w).map(|()| WorkspaceDeletion {
                        workspace: w,
                        deleted: true,
                    }),
                    None => Err(atm_common::Error::NotFound("unknown workspace".into())),
                }),
            now,
        ),
        Route::AddProject(w) => {
            let added = body.object_request::<KnownProject>().and_then(|known| {
                workspaces.add_known_project(&workspace_id(w)?, &known.workspace, &known.project)
            });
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

pub(super) fn get_workspaces(projects: &Projects) -> Response {
    ok_json(
        &stamped(
            projects.workspaces.summary(),
            projects.runtime().clock().now(),
        ),
        None,
    )
}

pub(super) fn get_projects(workspace: &Workspace, request: &HeaderMap) -> Response {
    let now = now_in(workspace);
    let listing = workspace.listing();
    let tag = etag(&listing.stamp);
    let body = move || {
        let (projects, remote) = (listing.projects(), listing.remote());
        to_json(&stamped(WorkspaceProjects { projects, remote }, now)).into_bytes()
    };
    send_conditional(request, &tag, body, "application/json", &[])
}

pub(super) fn get_members(workspace: &Workspace, request: &HeaderMap) -> Response {
    let members = workspace.members();
    let remote = workspace.remote_members();
    let body = WorkspaceMembers { members, remote };
    let tag = etag(&("members", &body));
    send_conditional(
        request,
        &tag,
        || to_json(&stamped(body, now_in(workspace))).into_bytes(),
        "application/json",
        &[],
    )
}

pub(super) fn get_search(workspace: &Workspace, query: &Query) -> Response {
    ok_json(
        &stamped(workspace.search(query.parameter("q")), now_in(workspace)),
        None,
    )
}

#[cfg(test)]
mod tests;
