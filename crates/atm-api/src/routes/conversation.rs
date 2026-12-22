//! A task's conversation (docs/inbox-as-tasks-design.md §4.1, §6; ATM-1169): a comment written, an issue resolved. Each
//! change is one atm-lib call (`changes::comment_on_task`, `changes::resolve_task_thread`), as the user at the machine;
//! `serve_request` has checked the request first, as for a review change: the Host, the server's own Origin, the
//! session token, a JSON body of at most 1 MB (I11). A body's fields are only those below.
//!
//! | Method | Resource | Does |
//! |---|---|---|
//! | POST | `tasks/<key>/comments` | a comment: a thread started, or a reply (`reply_to`), ticking `issue` or not |
//! | POST | `tasks/<key>/comments/<thread>/resolution` | an open issue resolved |
//!
//! The conversation is read with the task (its `comments`).

use atm_common::Instant;
use atm_common::json_text::to_json;
use atm_common::task::{CommentId, Thread};
use atm_lib::Project;
use atm_lib::changes::{CommentRequest, comment_on_task, resolve_task_thread, thread_of};
use atm_lib::workspaces::{project_id, workspace_id};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::{Deserialize, Serialize};

use super::{Projects, RequestBody, error_response, now_in, stamped};
use crate::{send, send_error};

/// `POST …/resolution`'s body: nothing to say, as a person resolves.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ResolutionBody {}

/// What a change answers: the thread as it is now.
#[derive(Serialize)]
struct ThreadAnswer {
    thread: Option<Thread>,
}

/// Whether `path` is under a project's task's conversation (`/api/v2/workspaces/<w>/projects/<p>/tasks/<key>/comments…`),
/// where a POST may change something.
#[must_use]
pub fn is_conversation_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        ["", "api", "v2", "workspaces", w, "projects", p, "tasks", key, "comments", ..]
            if !w.is_empty() && !p.is_empty() && !key.is_empty()
    )
}

/// One of the change routes of the table above.
enum Route<'a> {
    Comment,
    Resolve(&'a str),
}

/// The route for `method` on `resource` (past `comments`): a resource no route has is 404, one the method isn't for 405.
fn route<'a>(
    method: &Method,
    resource: &[&'a str],
) -> Result<Route<'a>, (StatusCode, &'static str)> {
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::Comment,
        ("POST", [thread, "resolution"]) => Route::Resolve(thread),
        (_, [] | [_, "resolution"]) => {
            return Err((StatusCode::METHOD_NOT_ALLOWED, "not with this method"));
        }
        _ => return Err((StatusCode::NOT_FOUND, "not found")),
    })
}

/// 201 with the thread as it is now, or atm-lib's refusal.
fn answer(result: atm_common::Result<Option<Thread>>, now: Instant) -> Response {
    match result {
        Ok(thread) => send(
            StatusCode::CREATED,
            to_json(&stamped(ThreadAnswer { thread }, now)).into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

fn comment(
    project: &mut Project,
    key: &str,
    body: &RequestBody,
) -> atm_common::Result<Option<Thread>> {
    let request = body.object_request::<CommentRequest>()?;
    let task = project.working_task(key)?;
    Ok(comment_on_task(project, &task, &request)?.thread())
}

fn resolve(
    project: &mut Project,
    key: &str,
    thread: &str,
    body: &RequestBody,
) -> atm_common::Result<Option<Thread>> {
    body.object_request::<ResolutionBody>()?;
    let task = project.working_task(key)?;
    let resolved = resolve_task_thread(project, &task, thread)?;
    Ok(thread_of(&resolved, &CommentId::parse(thread)?))
}

/// A conversation's change, to its route by method and resource; the project is opened only for a route there is.
#[must_use]
pub fn serve_conversation_change(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: &RequestBody,
) -> Response {
    let Some(rest) = path.strip_prefix("/api/v2/workspaces/") else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let [w, "projects", p, "tasks", key, "comments", resource @ ..] = parts.as_slice() else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    if resource.iter().any(|part| part.is_empty()) {
        return send_error(StatusCode::NOT_FOUND, "not found");
    }
    let route = match route(method, resource) {
        Ok(route) => route,
        Err((status, why)) => return send_error(status, why),
    };
    let Some(workspace) = workspace_id(w)
        .ok()
        .and_then(|w| projects.workspaces.get(&w))
    else {
        return send_error(StatusCode::NOT_FOUND, "unknown workspace");
    };
    let now = now_in(&workspace);
    // As the user at the machine, never an agent's identity
    let member = project_id(p).and_then(|p| workspace.member(&p));
    let mut project = match member.and_then(|m| m.project_as_user()) {
        Ok(project) => project,
        Err(e) => return error_response(&e),
    };
    let project = &mut project;
    answer(
        match route {
            Route::Comment => comment(project, key, body),
            Route::Resolve(thread) => resolve(project, key, thread, body),
        },
        now,
    )
}

#[cfg(test)]
mod tests;
