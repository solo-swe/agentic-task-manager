use std::sync::mpsc;
use std::time::Duration;

use atm_lib::workspaces::project_id;
use atm_lib::{OnChange, Workspace};
use axum::http::StatusCode;
use axum::response::Response;

use super::query::Query;
use super::{error_response, send};

pub(super) const QUIET_WAIT: Duration = Duration::from_secs(25);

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
    let _ = told.recv_timeout(wait);
    drop(watching);
    send(StatusCode::NO_CONTENT, Vec::new(), "text/plain", None, &[])
}

#[cfg(test)]
mod tests;
