//! A task's definition edited from the details' Edit mode (docs/inbox-as-tasks-design.md §5, ATM-1171), for every
//! collection: `PATCH …/projects/<p>/tasks/<key>` with what `atm task edit` takes (atm-lib's
//! [`TaskEditRequest`](atm_lib::edit::TaskEditRequest)), never its status. One atm-lib call (`edit::edit_by_request`),
//! as the user at the machine, so the collection's policy decides who edits and when; `serve_request` has checked the request first,
//! as for a review change: the Host, the server's own Origin, the session token, a JSON body of at most 1 MB (I11).
//! It answers the task as edited and the fields that changed. The task is read through the task routes.

use atm_common::json_text::to_json;
use atm_common::{Collection, Task, TaskId};
use atm_lib::Project;
use atm_lib::edit::{TaskEditRequest, edit_by_request};
use axum::http::{Method, StatusCode};
use axum::response::Response;
use serde::Serialize;

use super::{Projects, RequestBody, error_response, project_as_user, stamped};
use crate::{send, send_error};

/// What an edit answers.
#[derive(Serialize)]
struct EditAnswer {
    task: Task,
    /// The fields that changed, as the task file names them; none when nothing did
    changed: Vec<&'static str>,
}

/// The project and the task a path names: `/api/v2/workspaces/<w>/projects/<p>/tasks/<key>`, each part not empty.
fn task_of(path: &str) -> Option<(&str, &str, &str)> {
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
            key,
        ] if !w.is_empty() && !p.is_empty() && !key.is_empty() => Some((w, p, key)),
        _ => None,
    }
}

/// Whether `path` is one task's (`/api/v2/workspaces/<w>/projects/<p>/tasks/<key>`), where a PATCH edits it.
#[must_use]
pub fn is_task_path(path: &str) -> bool {
    task_of(path).is_some()
}

/// A task's edit: PATCH only; the project is opened only for it.
#[must_use]
pub fn serve_task_edit(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: &RequestBody,
) -> Response {
    let Some((w, p, key)) = task_of(path) else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    if method != Method::PATCH {
        return send_error(StatusCode::METHOD_NOT_ALLOWED, "not with this method");
    }
    let (project, now) = match project_as_user(projects, w, p) {
        Ok(opened) => opened,
        Err(refused) => return *refused,
    };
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
                EditAnswer {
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
