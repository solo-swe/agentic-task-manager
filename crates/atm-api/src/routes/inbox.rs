//! A project's inbox (docs/inbox-design.md §7, ATM-761): its items, read with an `ETag`, and the page's changes. Each
//! change is one atm-lib call (`inbox`), as the user at the machine; `serve_request` has checked the request first, as
//! for a review change: the Host, the server's own Origin, the session token, a JSON body (I11).
//!
//! | Method | Resource | Does |
//! |---|---|---|
//! | GET | `inbox?state=&archived=` | the items (the open ones by default) |
//! | GET | `inbox/asked` | the questions other projects ask about what this one left there (ATM-814) |
//! | POST | `inbox` | an item added |
//! | PATCH | `inbox/<IN>` | an open item's text |
//! | POST | `inbox/<IN>/decisions` | discarded (with a reason) or restored |
//! | POST | `inbox/<IN>/replies` | a reply: a note, a question or an answer (ATM-811) |
//!
//! No route injects an item: an agent records the tasks an item became, with `atm inbox inject`. A reply is this
//! project's: answering from the project an item came from is the CLI's `--project`.

use atm_common::Instant;
use atm_common::inbox::ChangedItem;
use atm_common::json_text::to_json;
use atm_lib::Project;
use atm_lib::inbox::{self, ItemDecision, ItemEdit, ItemReply, NewItem, listing_of};
use atm_lib::review_requests::request_from;
use atm_lib::workspaces::{Member, project_id, workspace_id};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use serde::Serialize;
use serde_json::Value;

use super::query::Query;
use super::{
    Projects, error_response, etag, not_modified, now_in, now_of, ok_json, stamped, unchanged,
};
use crate::{send, send_error};

/// `GET …/inbox?state=&archived=`: the items `state` names (`created`, the open ones, by default; `discarded`,
/// `injected`, `all`), of the archive with `archived=1`, newest first, with the counts. Tagged by what it holds, so a
/// poll of an unchanged inbox is a 304.
pub(super) fn get_inbox(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let which = match listing_of(query.first("state")) {
        Ok(which) => which,
        Err(e) => return error_response(&e),
    };
    let archived = match query.parameter("archived") {
        "" | "0" | "false" => false,
        "1" | "true" => true,
        _ => return send_error(StatusCode::BAD_REQUEST, "archived is 1 or 0"),
    };
    let listed = match project
        .project()
        .and_then(|p| inbox::list(&p, which, archived))
    {
        Ok(listed) => listed,
        Err(e) => return error_response(&e),
    };
    let tag = etag(&serde_json::json!(["inbox", archived, &listed]));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(
        &stamped(serde_json::json!(listed), now_of(project)),
        Some(&tag),
    )
}

/// `GET …/inbox/asked` (ATM-814, docs/inbox-replies-design.md §4): *Asked of you*, the open items this project left in
/// the user's other registered projects with a question waiting on it, each with the project it is in. Read only;
/// tagged by what it holds, so a poll of it unchanged is a 304.
pub(super) fn get_asked(project: &Member, request: &HeaderMap) -> Response {
    let asked = match project.project().and_then(|p| inbox::asked_of(&p)) {
        Ok(asked) => asked,
        Err(e) => return error_response(&e),
    };
    let tag = etag(&serde_json::json!(["asked", &asked]));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(
        &stamped(serde_json::json!({ "asked": asked }), now_of(project)),
        Some(&tag),
    )
}

/// The answer to an inbox change at `now`: 201 with the item made, 200 with the item changed, or atm-lib's refusal.
fn answer(made: bool, result: atm_common::Result<ChangedItem>, now: Instant) -> Response {
    answer_as("item", made, result, now)
}

/// The answer to a change at `now`: 201 with what it made, 200 with what it changed, under `field`; or atm-lib's
/// refusal.
fn answer_as<T: Serialize>(
    field: &str,
    made: bool,
    result: atm_common::Result<T>,
    now: Instant,
) -> Response {
    match result {
        Ok(value) => send(
            if made {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            },
            to_json(&stamped(serde_json::json!({ field: value }), now)).into_bytes(),
            "application/json",
            None,
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

/// Whether `path` is under a project's inbox (`/api/v2/workspaces/<w>/projects/<p>/inbox…`), where a POST or PATCH may
/// change something.
#[must_use]
pub fn is_inbox_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    matches!(
        parts.as_slice(),
        ["", "api", "v2", "workspaces", w, "projects", p, "inbox", ..] if !w.is_empty() && !p.is_empty()
    )
}

/// One of the change routes of the table above.
enum Route<'a> {
    Add,
    Edit(&'a str),
    Decide(&'a str),
    Reply(&'a str),
}

/// The route for `method` on `resource` (past `inbox`): a resource no route has is 404, one the method isn't for 405.
fn route<'a>(
    method: &Method,
    resource: &[&'a str],
) -> Result<Route<'a>, (StatusCode, &'static str)> {
    Ok(match (method.as_str(), resource) {
        ("POST", []) => Route::Add,
        ("PATCH", [item]) => Route::Edit(item),
        ("POST", [item, "decisions"]) => Route::Decide(item),
        ("POST", [item, "replies"]) => Route::Reply(item),
        (_, [] | [_] | [_, "decisions" | "replies"]) => {
            return Err((StatusCode::METHOD_NOT_ALLOWED, "not with this method"));
        }
        _ => return Err((StatusCode::NOT_FOUND, "not found")),
    })
}

/// The body, when it is an object: a list would fill a request's fields in order (the workspaces' changes too)
pub(super) fn object(body: Value) -> atm_common::Result<Value> {
    if body.is_object() {
        Ok(body)
    } else {
        Err(atm_common::Error::Invalid(
            "not this request: the body is an object".into(),
        ))
    }
}

/// The page's: the user adding to the project shown, its own inbox
fn add(project: &mut Project, body: Value, now: Instant) -> Response {
    answer(
        true,
        object(body)
            .and_then(request_from::<NewItem>)
            .and_then(|item| inbox::add(project, &item.text, None)),
        now,
    )
}

fn edit(project: &mut Project, item: &str, body: Value, now: Instant) -> Response {
    answer(
        false,
        object(body)
            .and_then(request_from::<ItemEdit>)
            .and_then(|e| inbox::edit(project, &inbox::item_reference(item)?, &e.text)),
        now,
    )
}

fn decide(project: &mut Project, item: &str, body: Value, now: Instant) -> Response {
    answer(
        true,
        object(body)
            .and_then(request_from::<ItemDecision>)
            .and_then(|d| inbox::decide(project, &inbox::item_reference(item)?, &d)),
        now,
    )
}

fn reply(project: &mut Project, item: &str, body: Value, now: Instant) -> Response {
    answer_as(
        "reply",
        true,
        object(body)
            .and_then(request_from::<ItemReply>)
            .and_then(|r| inbox::reply_to(project, &inbox::item_reference(item)?, &r)),
        now,
    )
}

/// An inbox change, to its route by method and resource; the project is opened only for a route there is.
#[must_use]
pub fn serve_inbox_change(
    projects: &Projects,
    method: &Method,
    path: &str,
    body: Value,
) -> Response {
    let Some(rest) = path.strip_prefix("/api/v2/workspaces/") else {
        return send_error(StatusCode::NOT_FOUND, "not found");
    };
    let parts: Vec<&str> = rest.split('/').collect();
    let [w, "projects", p, "inbox", resource @ ..] = parts.as_slice() else {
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
    match route {
        Route::Add => add(project, body, now),
        Route::Edit(item) => edit(project, item, body, now),
        Route::Decide(item) => decide(project, item, body, now),
        Route::Reply(item) => reply(project, item, body, now),
    }
}

#[cfg(test)]
mod tests;
