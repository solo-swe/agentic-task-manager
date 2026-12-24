use atm_lib::workspaces::Member;
use axum::http::HeaderMap;
use axum::response::Response;

use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

fn plan_tag(project: &Member, route: &str) -> String {
    etag(&(route, &project.stamp.tasks, &project.stamp.archive))
}

pub(super) fn get_sprints(project: &Member, request: &HeaderMap) -> Response {
    let tag = plan_tag(project, "sprints");
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match project.sprints() {
        Ok(answer) => ok_json(&stamped(answer, now_of(project)), Some(&tag)),
        Err(e) => error_response(&e),
    }
}

pub(super) fn get_releases(project: &Member, request: &HeaderMap) -> Response {
    let tag = plan_tag(project, "releases");
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    match project.releases() {
        Ok(answer) => ok_json(&stamped(answer, now_of(project)), Some(&tag)),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
