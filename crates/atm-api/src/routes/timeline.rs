//! A project's timeline and All projects' (docs/timeline-design.md §4, ATM-816): what happened in a window of time, and
//! what is planned in it, one atm-lib read each (`timeline`). Read only, under the read routes' checks.
//!
//! | Method | Resource | Does |
//! |---|---|---|
//! | GET | `projects/<p>/timeline?from=&to=&bucket=` | the project's events in the window, task events per `day` or `week` with a bucket |
//! | GET | `<w>/timeline?from=&to=` | each project's sprints and releases in the window (All projects') |
//!
//! `from` and `to` are dates (`2026-11-30`) or times; without them, the last 30 days. *Now* is to the minute, so a
//! sprint or review still going changes the answer (and its `ETag`) once a minute, not on every poll.

use atm_common::Instant;
use atm_lib::Workspace;
use atm_lib::timeline::{self, Bucket, Window, across, window_of};
use atm_lib::workspaces::{Member, project_id};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::{Value, json};

use super::query::Query;
use super::{error_response, etag, not_modified, now_in, now_of, ok_json, stamped, unchanged};
use crate::send_error;

/// `now`, to the minute
fn to_the_minute(now: Instant) -> Instant {
    let seconds = now.unix_seconds();
    Instant::from_unix_seconds(seconds - seconds.rem_euclid(60))
}

/// The window and the bucket a query names, or why not
fn window_and_bucket(query: &Query, now: Instant) -> atm_common::Result<(Window, Option<Bucket>)> {
    let window = window_of(
        Some(query.parameter("from")),
        Some(query.parameter("to")),
        now,
    )?;
    let bucket = query.first("bucket").map(Bucket::parse).transpose()?;
    Ok((window, bucket))
}

/// The answer, tagged by what it holds (a poll of it unchanged is a 304), stamped `now`
fn tagged(answer: &Value, request: &HeaderMap, now: Instant) -> Response {
    let tag = etag(answer);
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(&stamped(answer.clone(), now), Some(&tag))
}

/// `GET …/projects/<p>/timeline?from=&to=&bucket=`: the project's timeline in the window
pub(super) fn get_timeline(project: &Member, query: &Query, request: &HeaderMap) -> Response {
    let now = to_the_minute(now_of(project));
    let (window, bucket) = match window_and_bucket(query, now) {
        Ok(asked) => asked,
        Err(e) => return error_response(&e),
    };
    match project
        .project()
        .and_then(|p| timeline::timeline(&p, window, bucket, now))
    {
        Ok(timeline) => tagged(&json!(timeline), request, now_of(project)),
        Err(e) => error_response(&e),
    }
}

/// `GET <w>/timeline?from=&to=`: each of the workspace's projects there with its sprints and releases in the window;
/// one that can't be read, or is missing, is left out
pub(super) fn get_all_timeline(
    workspace: &Workspace,
    query: &Query,
    request: &HeaderMap,
) -> Response {
    let now = to_the_minute(now_in(workspace));
    let window = match window_and_bucket(query, now) {
        Ok((window, None)) => window,
        Ok((_, Some(_))) => {
            return send_error(
                StatusCode::BAD_REQUEST,
                "All projects' timeline has no tasks to bucket",
            );
        }
        Err(e) => return error_response(&e),
    };
    let listed = workspace.listing().projects();
    let projects = listed
        .iter()
        .filter(|p| !p.missing)
        .filter_map(|p| {
            let id = p.id.as_deref()?;
            let name = p.shown_name();
            let project = project_id(id)
                .and_then(|id| workspace.member(&id))
                .ok()?
                .project()
                .ok()?;
            let timeline = timeline::timeline(&project, window, None, now).ok()?;
            Some((id.to_owned(), name.to_owned(), timeline))
        })
        .collect();
    tagged(&json!(across(window, projects)), request, now_in(workspace))
}

#[cfg(test)]
mod tests;
