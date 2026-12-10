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

use atm_lib::timeline::{Bucket, Window, across, window_of};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::{Value, json};

use super::query::parameter;
use super::source::{ProjectSource, WorkspaceSource};
use super::{error_response, etag, not_modified, ok_json, stamped, unchanged};
use crate::send_error;

/// `now`, to the minute
fn to_the_minute(now: i64) -> i64 {
    now - now.rem_euclid(60)
}

/// The window and the bucket a query names, or why not
fn window_and_bucket(query: &str, now: i64) -> atm_common::Result<(Window, Option<Bucket>)> {
    let window = window_of(
        Some(&parameter(query, "from")),
        Some(&parameter(query, "to")),
        now,
    )?;
    let bucket = parameter(query, "bucket");
    let bucket = if bucket.is_empty() {
        None
    } else {
        Some(Bucket::parse(&bucket)?)
    };
    Ok((window, bucket))
}

/// The answer, tagged by what it holds (a poll of it unchanged is a 304), stamped `now`
fn tagged(answer: &Value, request: &HeaderMap, now: i64) -> Response {
    let tag = etag(answer);
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(&stamped(answer.clone(), now), Some(&tag))
}

/// `GET …/projects/<p>/timeline?from=&to=&bucket=`: the project's timeline in the window
pub(super) fn get_timeline(
    project: &dyn ProjectSource,
    query: &str,
    request: &HeaderMap,
) -> Response {
    get_timeline_at(project, query, request, to_the_minute(project.now()))
}

fn get_timeline_at(
    project: &dyn ProjectSource,
    query: &str,
    request: &HeaderMap,
    now: i64,
) -> Response {
    let (window, bucket) = match window_and_bucket(query, now) {
        Ok(asked) => asked,
        Err(e) => return error_response(&e),
    };
    match project.timeline(window, bucket, now) {
        Ok(timeline) => tagged(&json!(timeline), request, project.now()),
        Err(e) => error_response(&e),
    }
}

/// `GET <w>/timeline?from=&to=`: each of the workspace's projects there with its sprints and releases in the window;
/// one that can't be read, or is missing, is left out
pub(super) fn get_all_timeline(
    workspace: &dyn WorkspaceSource,
    query: &str,
    request: &HeaderMap,
) -> Response {
    get_all_timeline_at(workspace, query, request, to_the_minute(workspace.now()))
}

fn get_all_timeline_at(
    workspace: &dyn WorkspaceSource,
    query: &str,
    request: &HeaderMap,
    now: i64,
) -> Response {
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
    let listed = (workspace.projects().projects)();
    let projects = listed
        .iter()
        .filter(|p| !p.get("missing").and_then(Value::as_bool).unwrap_or(false))
        .filter_map(|p| {
            let id = p.get("id").and_then(Value::as_str)?;
            let name = p
                .get("summary")
                .and_then(|s| s.get("key"))
                .and_then(Value::as_str)
                .filter(|k| !k.is_empty())
                .or_else(|| p.get("name").and_then(Value::as_str))
                .unwrap_or(id);
            let timeline = workspace
                .project(id)
                .ok()?
                .timeline(window, None, now)
                .ok()?;
            Some((id.to_owned(), name.to_owned(), timeline))
        })
        .collect();
    tagged(&json!(across(window, projects)), request, workspace.now())
}

#[cfg(test)]
mod tests;
