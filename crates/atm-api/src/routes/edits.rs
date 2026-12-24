//! A project's tasks changed from the page, for every collection, as the user at the machine, so the collection's
//! policy decides who changes what and when; `serve_request` has checked the request first, as for a review change:
//! the Host, the server's own Origin, the session token, a JSON body of at most 1 MB (I11). Each route is one atm-lib
//! call. The tasks are read through the task routes.
//!
//! | Method | Resource | Does |
//! |---|---|---|
//! | POST | `tasks` | an inbox item added (`{collection: "inbox", text}`, ATM-1182; atm-lib's [`NewTask`]) |
//! | PATCH | `tasks/<key>` | its definition, from the details' Edit mode, with what `atm task edit` takes (ATM-1171; [`TaskEditRequest`]), never its status |
//! | PUT | `tasks/<key>/status` | an inbox item discarded, with why, or restored (ATM-1182; [`StatusMove`]) |
//! | POST | `tasks/<key>/undo` | its last change taken back, from the user's undo list, through atm's rules (ATM-1246; an empty object) |
//! | POST | `tasks/<key>/redo` | its last undone change made again, the same way |

use atm_common::inbox::ChangedItem;
use atm_common::json_text::to_json;
use atm_common::{Collection, Instant, TaskId};
use atm_lib::Project;
use atm_lib::edit::{TaskEditAnswer, TaskEditRequest, edit_by_request};
use atm_lib::inbox::{ItemAnswer, NewTask, StatusMove, add_from_page, move_status};
use axum::http::{Method, StatusCode};
use axum::response::Response;

use super::{Projects, RequestBody, error_response, project_as_user, stamped};
use crate::{send, send_error};

/// One of the change routes of the table above.
#[derive(Debug, PartialEq, Eq)]
enum Route<'a> {
    Add,
    Edit(&'a str),
    MoveStatus(&'a str),
    Undo(&'a str),
    Redo(&'a str),
}

/// An undo's and a redo's body: nothing to say, as the undo list says what to do.
#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct UndoBody {}

/// The workspace, the project and the resource past them a path names (`/api/v2/workspaces/<w>/projects/<p>/tasks…`),
/// each part not empty.
fn tasks_of(path: &str) -> Option<(&str, &str, Vec<&str>)> {
    let parts: Vec<&str> = path.split('/').collect();
    match parts.as_slice() {
        [
            "",
            "api",
            "v2",
            "workspaces",
            w,
            "projects",
            p,
            "tasks",
            rest @ ..,
        ] if !w.is_empty() && !p.is_empty() && rest.iter().all(|part| !part.is_empty()) => {
            Some((w, p, rest.to_vec()))
        }
        _ => None,
    }
}

/// Whether `path` is a project's tasks (`…/tasks`), one task's (`…/tasks/<key>`) or its status (`…/tasks/<key>/status`),
/// where a change may be made.
#[must_use]
pub fn is_task_path(path: &str) -> bool {
    tasks_of(path).is_some_and(|(_, _, rest)| {
        matches!(rest.as_slice(), [] | [_] | [_, "status" | "undo" | "redo"])
    })
}

/// The route for `method` on `resource` (past `tasks`): a resource no route has is 404, one the method isn't for 405.
fn route<'a>(
    method: &Method,
    resource: &[&'a str],
) -> Result<Route<'a>, (StatusCode, &'static str)> {
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::Add,
        ("PATCH", [key]) => Route::Edit(key),
        ("PUT", [key, "status"]) => Route::MoveStatus(key),
        ("POST", [key, "undo"]) => Route::Undo(key),
        ("POST", [key, "redo"]) => Route::Redo(key),
        (_, [] | [_] | [_, "status" | "undo" | "redo"]) => {
            return Err((StatusCode::METHOD_NOT_ALLOWED, "not with this method"));
        }
        _ => return Err((StatusCode::NOT_FOUND, "not found")),
    })
}

/// A change of a project's tasks, to its route by method and resource; the project is opened only for a route there is.
#[must_use]
pub fn serve_task_change(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: &RequestBody,
) -> Response {
    let Some((w, p, resource)) = tasks_of(path) else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    let route = match route(method, &resource) {
        Ok(route) => route,
        Err((status, why)) => return send_error(status, why),
    };
    let (project, now) = match project_as_user(projects, w, p) {
        Ok(opened) => opened,
        Err(refused) => return *refused,
    };
    match route {
        Route::Add => item_answer(
            StatusCode::CREATED,
            body.object_request::<NewTask>().and_then(|new| {
                let mut project = project;
                add_from_page(&mut project, &new)
            }),
            now,
        ),
        Route::Edit(key) => edit(project, key, body, now),
        Route::MoveStatus(key) => item_answer(
            StatusCode::OK,
            body.object_request::<StatusMove>().and_then(|move_to| {
                let mut project = project;
                move_status(&mut project, key, &move_to)
            }),
            now,
        ),
        Route::Undo(key) => undo(project, key, body, now, atm_lib::undo::undo_task),
        Route::Redo(key) => undo(project, key, body, now, atm_lib::undo::redo_task),
    }
}

/// Task `key`'s last change taken back or made again (`run`: atm-lib's undo or redo), in the collection holding it.
fn undo(
    project: Project,
    key: &str,
    body: &RequestBody,
    now: Instant,
    run: fn(&mut Project, &TaskId) -> atm_common::Result<atm_lib::undo::UndoReport>,
) -> Response {
    let done = body.object_request::<UndoBody>().and_then(|_| {
        let (mut project, task) = holding(project, key)?;
        run(&mut project, &task)
    });
    match done {
        Ok(report) => send(
            StatusCode::OK,
            to_json(&stamped(
                atm_lib::undo::UndoAnswer {
                    task: report.task,
                    change: report.kind,
                },
                now,
            ))
            .into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// The answer to an inbox item's change at `now`: `status` with the item, or atm-lib's refusal.
fn item_answer(
    status: StatusCode,
    changed: atm_common::Result<ChangedItem>,
    now: Instant,
) -> Response {
    match changed {
        Ok(item) => send(
            status,
            to_json(&stamped(ItemAnswer { item }, now)).into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// Task `key`'s definition edited as the body asks, in the collection holding it.
fn edit(project: Project, key: &str, body: &RequestBody, now: Instant) -> Response {
    let edited = body
        .object_request::<TaskEditRequest>()
        .and_then(|request| {
            let (mut project, task) = holding(project, key)?;
            edit_by_request(&mut project, &task, &request)
        });
    match edited {
        Ok(report) => send(
            StatusCode::OK,
            to_json(&stamped(
                TaskEditAnswer {
                    task: report.task,
                    changed: report.changed,
                },
                now,
            ))
            .into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// The project working on the collection holding the working task `key` names (ADR-020: the tasks', else the inbox's),
/// and its stored ID.
///
/// # Errors
/// No working task of either, as the tasks' lookup says it.
fn holding(project: Project, key: &str) -> atm_common::Result<(Project, TaskId)> {
    let refusal = match project.working_task(key) {
        Ok(task) => return Ok((project, task)),
        Err(refusal) => refusal,
    };
    let inbox = project.on_collection(Collection::Inbox)?;
    let task = inbox.working_task(key).map_err(|_| refusal)?;
    Ok((inbox, task))
}

#[cfg(test)]
mod tests;
