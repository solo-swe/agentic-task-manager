use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::{error_response, ok_json};

pub(super) fn get_annotations(project: &Member, query: &Query) -> Response {
    match project.annotations(
        query.parameter("path"),
        query.first("at"),
        query.first("lines"),
    ) {
        Ok(annotations) => ok_json(&annotations, None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
