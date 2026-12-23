//! A project's *Asked of you* (ATM-814, docs/inbox-replies-design.md §4): `GET …/inbox/asked`, the questions other
//! projects' inboxes ask about what this one left there, read with an `ETag`. The inbox's items are the inbox
//! collection's tasks, read and changed through the task routes (ATM-1172, ATM-1182).

use atm_lib::inbox;
use atm_lib::workspaces::Member;
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Serialize;

use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

/// `GET …/inbox/asked`: *Asked of you*, the open items this project left in the user's other registered projects with
/// a question waiting on it, each with the project it is in. Read only; tagged by what it holds, so a poll of it
/// unchanged is a 304.
pub(super) fn get_asked(project: &Member, request: &HeaderMap) -> Response {
    let asked = match project.project().and_then(|p| inbox::asked_of(&p)) {
        Ok(asked) => asked,
        Err(e) => return error_response(&e),
    };
    let tag = etag(&("asked", &asked));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(
        &stamped(AskedAnswer { asked: &asked }, now_of(project)),
        Some(&tag),
    )
}

/// `GET …/inbox/asked`'s body.
#[derive(Serialize)]
struct AskedAnswer<'a, T> {
    asked: &'a T,
}

#[cfg(test)]
mod tests;
