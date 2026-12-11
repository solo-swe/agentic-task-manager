//! A project's logo (docs/multi-project-api.md §2.3).

use atm_common::FileStamp;
use atm_lib::workspaces::Member;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::{IMAGE_HEADERS, etag, unchanged};
use crate::{send_conditional, send_error};

/// `GET …/projects/<p>/logo`: the project's logo (the store checks it is inside the project and small enough), kept
/// by the browser and asked for again each time (no-cache), a 304 while it is unchanged.
pub(super) fn get_logo(project: &Member, request: &HeaderMap) -> Response {
    // One gone since it was found is none too
    let Some((file, kind, stamp)) = project
        .logo()
        .and_then(|(file, kind)| FileStamp::of(&file).map(|stamp| (file, kind, stamp)))
    else {
        return send_error(StatusCode::NOT_FOUND, "no logo");
    };
    let tag = etag(&stamp);
    if unchanged(request, &tag) {
        return send_conditional(request, &tag, Vec::new, kind, &IMAGE_HEADERS);
    }
    // One that can't be read is none, never an empty image kept as this version (ATM-671, audit H8)
    let Ok(bytes) = std::fs::read(&file) else {
        return send_error(StatusCode::NOT_FOUND, "no logo");
    };
    send_conditional(request, &tag, move || bytes, kind, &IMAGE_HEADERS)
}

#[cfg(test)]
mod tests;
