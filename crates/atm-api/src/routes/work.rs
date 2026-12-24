use atm_lib::workspaces::Member;
use axum::response::Response;

use super::{error_response, ok_json};

pub(super) fn get_work(project: &Member) -> Response {
    match project.work() {
        Ok(answer) => ok_json(&answer, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
