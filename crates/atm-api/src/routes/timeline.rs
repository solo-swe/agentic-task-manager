use atm_common::Instant;
use atm_lib::Workspace;
use atm_lib::timeline::{self, Bucket, Window, window_of};
use atm_lib::workspaces::Member;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde::Serialize;

use super::query::Query;
use super::{error_response, etag, not_modified, now_in, now_of, ok_json, stamped, unchanged};
use crate::send_error;

fn to_the_minute(now: Instant) -> Instant {
    let seconds = now.unix_seconds();
    Instant::from_unix_seconds(seconds - seconds.rem_euclid(60))
}

fn window_and_bucket(query: &Query, now: Instant) -> atm_common::Result<(Window, Option<Bucket>)> {
    let window = window_of(
        Some(query.parameter("from")),
        Some(query.parameter("to")),
        now,
    )?;
    let bucket = query.first("bucket").map(Bucket::parse).transpose()?;
    Ok((window, bucket))
}

fn tagged<T: Serialize>(answer: &T, request: &HeaderMap, now: Instant) -> Response {
    let tag = etag(answer);
    if unchanged(request, &tag) {
        return not_modified(&tag, &[]);
    }
    ok_json(&stamped(answer, now), Some(&tag))
}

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
        Ok(timeline) => tagged(&timeline, request, now_of(project)),
        Err(e) => error_response(&e),
    }
}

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
    tagged(
        &timeline::of_workspace(workspace, window, now),
        request,
        now_in(workspace),
    )
}

#[cfg(test)]
mod tests;
