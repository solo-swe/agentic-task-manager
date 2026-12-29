use atm_common::json_text::to_json;
use atm_lib::workspaces::{ClaimList, Member, WorktreeList};
use axum::http::HeaderMap;
use axum::response::Response;

use super::{etag, now_of, stamped};
use crate::send_conditional;

pub(super) fn get_claims(project: &Member, request: &HeaderMap) -> Response {
    let list = ClaimList {
        claims: project.claims(),
    };
    let held: Vec<_> = list.claims.iter().map(|c| (c.task(), c.agent())).collect();
    let tag = etag(&("claims", &project.stamp.claims, held));
    let body = || to_json(&stamped(&list, now_of(project))).into_bytes();
    send_conditional(request, &tag, body, "application/json", &[])
}

pub(super) fn get_worktrees(project: &Member, request: &HeaderMap) -> Response {
    let stamp = &project.stamp;
    let tag = etag(&("worktrees", &stamp.copies, &stamp.claims));
    let body = || {
        to_json(&stamped(
            WorktreeList {
                worktrees: project.worktrees(),
            },
            now_of(project),
        ))
        .into_bytes()
    };
    send_conditional(request, &tag, body, "application/json", &[])
}

#[cfg(test)]
mod tests;
