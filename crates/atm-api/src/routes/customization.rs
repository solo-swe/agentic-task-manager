use atm_common::json_text::to_json;
use atm_common::{Customization, Revision};
use atm_lib::customization::CustomizationAnswer;
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;

use super::{Projects, RequestBody, error_response, stamped};
use crate::{send, send_conditional, send_error};

/// The customization's resource.
pub const CUSTOMIZATION_PATH: &str = "/api/v1/customization";

/// The most a customization's body may be: a few views of a few tabs each, for every project of every workspace, fit
/// in a few kilobytes.
pub const MAX_CUSTOMIZATION_BYTES: usize = 64 * 1024;

fn tag_of(revision: &Revision) -> String {
    format!("\"{}\"", to_json(revision).trim_matches('"'))
}

fn base_of(if_match: Option<&str>) -> Option<Revision> {
    let tag = if_match?.trim();
    if tag == "*" {
        return None;
    }
    let tag = tag.strip_prefix("W/").unwrap_or(tag);
    Some(Revision::from_client(tag.trim_matches('"')))
}

pub(super) fn get_customization(projects: &Projects, request: &HeaderMap) -> Response {
    let runtime = projects.runtime();
    let snapshot = runtime.customization();
    let now = runtime.clock().now();
    let tag = tag_of(&snapshot.revision);
    send_conditional(
        request,
        &tag,
        || to_json(&stamped(CustomizationAnswer::from(snapshot), now)).into_bytes(),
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
        Ok(snapshot) => {
            let tag = tag_of(&snapshot.revision);
            send(
                StatusCode::OK,
                to_json(&stamped(
                    CustomizationAnswer::from(snapshot),
                    runtime.clock().now(),
                ))
                .into_bytes(),
                "application/json",
                Some(&tag),
                &[],
            )
        }
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
