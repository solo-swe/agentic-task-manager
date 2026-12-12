//! The user's customization (docs/ui-simplification-design.md §6, ATM-903): which tabs each view shows, and which chips
//! task cards show (ATM-905), and which features are on (ATM-964), the same in the app and every browser. One resource,
//! read and replaced whole, each one atm-lib call:
//!
//! | Method | Resource | Body | Does |
//! |---|---|---|---|
//! | GET | `/api/v1/customization` | | `{customization, kept}`, its revision the `ETag` |
//! | PUT | `/api/v1/customization` | `{project_view, all_projects_view, timeline_strip, card_chips, pills, features}` | it replaced, if still at `If-Match` |
//!
//! `kept` says whether the user has kept one (ATM-961): without, `customization` is the defaults.
//!
//! A PUT is a change behind `serve_request`'s checks (the Host, the server's own Origin, the session token, JSON), its
//! body at most [`MAX_CUSTOMIZATION_BYTES`]. With `If-Match`, it is kept only if the customization is still at that
//! revision: another window's change since is a 409, never overwritten. Without one (the first write of a page that
//! couldn't read it), it is kept whatever it is at.

use atm_common::json_text::to_json;
use atm_common::{Customization, Revision};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;
use serde::Serialize;

use super::{Projects, RequestBody, error_response, stamped};
use crate::{send, send_conditional, send_error};

/// The customization's resource.
pub const CUSTOMIZATION_PATH: &str = "/api/v1/customization";

/// The most a customization's body may be: a few views of a few tabs each, for every project of every workspace, fit
/// in a few kilobytes.
pub const MAX_CUSTOMIZATION_BYTES: usize = 64 * 1024;

/// The customization's answer.
#[derive(Serialize)]
struct CustomizationAnswer<'a> {
    customization: &'a Customization,
    kept: bool,
}

/// A revision as its `ETag`.
fn tag_of(revision: &Revision) -> String {
    format!("\"{}\"", to_json(revision).trim_matches('"'))
}

/// The revision an `If-Match` names: its tag unquoted, or a weak one's; none for none, or `*` (any).
fn base_of(if_match: Option<&str>) -> Option<Revision> {
    let tag = if_match?.trim();
    if tag == "*" {
        return None;
    }
    let tag = tag.strip_prefix("W/").unwrap_or(tag);
    Some(Revision::from_client(tag.trim_matches('"')))
}

/// `GET /api/v1/customization`: the user's customization, each view whole; a 304 when the page has this revision.
pub(super) fn get_customization(projects: &Projects, request: &HeaderMap) -> Response {
    let runtime = projects.runtime();
    let snapshot = runtime.customization();
    let now = runtime.clock().now();
    send_conditional(
        request,
        &tag_of(&snapshot.revision),
        || {
            to_json(&stamped(
                CustomizationAnswer {
                    customization: &snapshot.customization,
                    kept: snapshot.kept,
                },
                now,
            ))
            .into_bytes()
        },
        "application/json",
        &[],
    )
}

/// `PUT /api/v1/customization`, checked by `serve_request` first: the customization replaced, if it is still at
/// `if_match`; the one kept and its new `ETag`, or the refusal.
#[must_use]
pub fn serve_customization_change(
    projects: &Projects,
    method: &Method,
    body: &RequestBody,
    if_match: Option<&str>,
) -> Response {
    if method != Method::PUT {
        return send_error(StatusCode::METHOD_NOT_ALLOWED, "only GET and PUT");
    }
    if body.len() > MAX_CUSTOMIZATION_BYTES {
        return send_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            "a customization is at most 64 KB",
        );
    }
    let runtime = projects.runtime();
    let outcome = body
        .object_request::<Customization>()
        .and_then(|customization| runtime.customize(&customization, base_of(if_match).as_ref()));
    match outcome {
        Ok(snapshot) => send(
            StatusCode::OK,
            to_json(&stamped(
                CustomizationAnswer {
                    customization: &snapshot.customization,
                    kept: snapshot.kept,
                },
                runtime.clock().now(),
            ))
            .into_bytes(),
            "application/json",
            Some(&tag_of(&snapshot.revision)),
            &[],
        ),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
