use atm_common::FileStamp;
use atm_lib::workspaces::Member;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;

use super::{IMAGE_HEADERS, etag, unchanged};
use crate::{send_conditional, send_error};

pub(super) fn get_logo(project: &Member, request: &HeaderMap) -> Response {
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
    let Ok(bytes) = std::fs::read(&file) else {
        return send_error(StatusCode::NOT_FOUND, "no logo");
    };
    send_conditional(request, &tag, move || bytes, kind, &IMAGE_HEADERS)
}

#[cfg(test)]
mod tests;
