//! A project's clashes for a person to settle (ATM-1219, docs/multi-project-api.md §2.5h): atm-lib's list of them, and
//! one settled from the page as the user at the machine, behind `serve_request`'s checks (I11), as a task's edit.
//!
//! | Method | Resource | Does |
//! |---|---|---|
//! | GET | `…/projects/<p>/clashes` | the clashes on its tasks and its inbox's items ([`ProjectClashes`]) |
//! | POST | `/api/v2/workspaces/<w>/projects/<p>/settlements` | a clash settled with the person's value ([`ClashSettlement`]), answered with the clashes left |

use atm_common::json_text::to_json;
use atm_lib::clashes::{ClashSettlement, ProjectClashes, project_clashes, settle};
use atm_lib::workspaces::Member;
use axum::http::{Method, StatusCode};
use axum::response::Response;

use super::{Projects, RequestBody, error_response, ok_json, project_as_user};
use crate::{send, send_error};

/// `GET …/projects/<p>/clashes`: no query. Not cached: the page asks again with each change.
pub(super) fn get_clashes(project: &Member) -> Response {
    match project.clashes() {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

/// The workspace and project of a settlements path (`/api/v2/workspaces/<w>/projects/<p>/settlements`), neither empty.
fn settlements_of(path: &str) -> Option<(&str, &str)> {
    match path.split('/').collect::<Vec<_>>().as_slice() {
        [
            "",
            "api",
            "v2",
            "workspaces",
            w,
            "projects",
            p,
            "settlements",
        ] if !w.is_empty() && !p.is_empty() => Some((w, p)),
        _ => None,
    }
}

/// Whether `path` is a project's settlements, where a clash is settled.
#[must_use]
pub fn is_settlement_path(path: &str) -> bool {
    settlements_of(path).is_some()
}

/// A clash settled as the body says, as the user: a POST only; answered with the project's clashes left.
#[must_use]
pub fn serve_settlement(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: &RequestBody,
) -> Response {
    let Some((w, p)) = settlements_of(path) else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    if method != Method::POST {
        return send_error(StatusCode::METHOD_NOT_ALLOWED, "not with this method");
    }
    let (mut project, _) = match project_as_user(projects, w, p) {
        Ok(opened) => opened,
        Err(refused) => return *refused,
    };
    let settled = body
        .object_request::<ClashSettlement>()
        .and_then(|settlement| settle(&mut project, &settlement))
        .and_then(|()| project_clashes(&project));
    match settled {
        Ok(left) => answer(&left),
        Err(e) => error_response(&e),
    }
}

fn answer(left: &ProjectClashes) -> Response {
    send(
        StatusCode::OK,
        to_json(left).into_bytes(),
        "application/json",
        None,
        &[],
    )
}

#[cfg(test)]
mod tests;
