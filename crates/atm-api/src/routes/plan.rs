//! A project's plan, its sprints and releases with their figures (ATM-1256, docs/multi-project-api.md §2.5g): routes of
//! their own, so a page of tasks is served without them.

use atm_lib::workspaces::Member;
use axum::http::HeaderMap;
use axum::response::Response;

use super::{error_response, etag, not_modified, now_of, ok_json, stamped, unchanged};

/// The `ETag` of an answer made from the project's working tasks and its archive, which the sprints' and releases'
/// figures count: the page asks again with it, and gets a 304 until the task data changes.
fn plan_tag(project: &Member, route: &str) -> String {
    etag(&(route, &project.stamp.tasks, &project.stamp.archive))
}

/// `GET …/projects/<p>/sprints`: each sprint in its order with its figures, how many unfinished tasks are in no sprint,
/// and whether the sprints are an unmigrated project's phases. No query.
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

/// `GET …/projects/<p>/releases`: each release in its order with its figures and its notes as `atm release notes`
/// drafts them. No query.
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
