use atm_lib::inbox::{self, AskedList};
use atm_lib::workspaces::Member;
use axum::http::HeaderMap;
use axum::response::Response;

use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

pub(super) fn get_asked(project: &Member, request: &HeaderMap) -> Response {
    let asked = match project.project().and_then(|p| inbox::asked_of(&p)) {
        Ok(asked) => asked,
        Err(e) => return error_response(&e),
    };
    let tag = etag(&("asked", &asked));
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(&stamped(AskedList { asked }, now_of(project)), Some(&tag))
}

#[cfg(test)]
mod tests;
