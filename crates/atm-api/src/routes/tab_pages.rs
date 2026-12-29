use atm_lib::tab_pages::{graph_page, progress_page};
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::task_filters;
use super::{error_response, now_of, ok_json, stamped};

pub(super) fn get_graph_page(project: &Member, query: &Query) -> Response {
    match task_filters(query).and_then(|filters| graph_page(project, &filters)) {
        Ok(page) => ok_json(&stamped(page, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

pub(super) fn get_progress_page(project: &Member, query: &Query) -> Response {
    match task_filters(query).and_then(|filters| progress_page(project, &filters)) {
        Ok(page) => ok_json(&stamped(page, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
