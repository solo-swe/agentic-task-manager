use atm_common::ChangeCursor;
use atm_lib::kanban_page::kanban_page;
use atm_lib::tab_changes::kanban_refresh;
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::task_filters;
use super::{error_response, now_of, ok_json, stamped};

pub(super) fn get_kanban(project: &Member, query: &Query) -> Response {
    let filters = match task_filters(query) {
        Ok(filters) => filters,
        Err(e) => return error_response(&e),
    };
    match since(query) {
        None => answered(project, kanban_page(project, &filters)),
        Some(since) => answered(project, kanban_refresh(project, &filters, &since)),
    }
}

pub(super) fn since(query: &Query) -> Option<ChangeCursor> {
    query.first("since").map(ChangeCursor::of_text)
}

pub(super) fn answered<T: serde::Serialize>(
    project: &Member,
    answer: atm_common::Result<T>,
) -> Response {
    match answer {
        Ok(body) => ok_json(&stamped(body, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
