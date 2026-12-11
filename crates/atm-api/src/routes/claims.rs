//! Who works where: a project's claims and its worktrees (docs/multi-project-api.md §2.1, §2.2).

use atm_common::json_text::to_json;
use atm_lib::workspaces::Member;
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Serialize;

use super::{etag, now_of, stamped};
use crate::send_conditional;

/// `GET …/projects/<p>/claims`'s body.
#[derive(Serialize)]
struct ClaimsAnswer<T> {
    claims: T,
}

/// `GET …/projects/<p>/worktrees`'s body.
#[derive(Serialize)]
struct WorktreesAnswer<T> {
    worktrees: T,
}

/// `GET …/projects/<p>/claims` (`/p/<p>/claims.json`): the claims of all its worktrees held now, from the shared
/// claims store (an expired lease left out by atm-lib, ATM-724). The `ETag` changes with the claims store and with
/// which claims are held, so a lease running out is a new version though nothing was written.
pub(super) fn get_claims(project: &Member, request: &HeaderMap) -> Response {
    let claims = project.claims();
    let held: Vec<_> = claims.iter().map(|c| (c.task(), c.agent())).collect();
    let tag = etag(&("claims", &project.stamp.claims, held));
    let body = || to_json(&stamped(ClaimsAnswer { claims: &claims }, now_of(project))).into_bytes();
    send_conditional(request, &tag, body, "application/json", &[])
}

/// `GET …/projects/<p>/worktrees` (`/p/<p>/worktrees.json`): the working copies, main first, and the tasks that
/// differ in the others; the claims decide which copy of a task is stale, so the `ETag` changes with both.
pub(super) fn get_worktrees(project: &Member, request: &HeaderMap) -> Response {
    let stamp = &project.stamp;
    let tag = etag(&("worktrees", &stamp.copies, &stamp.claims));
    let body = || {
        to_json(&stamped(
            WorktreesAnswer {
                worktrees: project.worktrees(),
            },
            now_of(project),
        ))
        .into_bytes()
    };
    send_conditional(request, &tag, body, "application/json", &[])
}

/// The claiming rules (who may claim a task, from which worktree, for how long) are atm-lib's, and its tests'
/// (ATM-580): here, what the routes make of the claims and worktrees atm-lib gives them.
#[cfg(test)]
mod tests;
