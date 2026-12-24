//! A workspace's changes, waited for (ATM-1213, ADR-017 §6): `…/<w>/changes`, and `?project=<p>` for that project's
//! too. The page's long poll in place of a timer: the request is answered as soon as atm-lib tells of a change (a
//! project on sidedb by its change feed, one on files by its watcher), or after a while with none, and the page reads
//! again with what it has as validators, then asks again. The same subscriptions as the app's and corridor's.
//!
//! The answer has no body: 204 either way, so a change missed while the page was reading is read at the latest on the
//! next answer. It runs on a blocking thread, as every read does, for as long as it waits.

use std::sync::mpsc;
use std::time::Duration;

use atm_lib::workspaces::project_id;
use atm_lib::{OnChange, Workspace};
use axum::http::StatusCode;
use axum::response::Response;

use super::query::Query;
use super::{error_response, send};

/// How long a request waits with no change before it is answered all the same: under what a browser or a proxy
/// waits for an answer.
pub(super) const QUIET_WAIT: Duration = Duration::from_secs(25);

/// Wait for a change to `workspace` (its list of projects) or, with `?project=`, to that project's data, up to `wait`:
/// 204 when one came or the wait ended. An unknown project, or one that can't be followed, is atm-lib's refusal.
pub(super) fn wait_for_changes(workspace: &Workspace, query: &Query, wait: Duration) -> Response {
    let (tell, told) = mpsc::sync_channel(1);
    let on_change: OnChange = std::sync::Arc::new(move || {
        let _ = tell.try_send(());
    });
    let project = match query.first("project") {
        Some(id) => match project_id(id).and_then(|id| workspace.member(&id)) {
            Ok(member) => Some(member),
            Err(e) => return error_response(&e),
        },
        None => None,
    };
    let mut watching = Vec::new();
    for subscribed in [
        Some(workspace.subscribe(on_change.clone())),
        project.map(|p| p.subscribe(on_change)),
    ]
    .into_iter()
    .flatten()
    {
        match subscribed {
            Ok(subscription) => watching.push(subscription),
            Err(e) => return error_response(&e),
        }
    }
    // A change, or the wait over: either way the page reads again
    let _ = told.recv_timeout(wait);
    drop(watching);
    send(StatusCode::NO_CONTENT, Vec::new(), "text/plain", None, &[])
}

#[cfg(test)]
mod tests;
