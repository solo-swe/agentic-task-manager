use atm_lib::tab_changes::{graph_refresh, progress_refresh};
use atm_lib::tab_pages::{graph_page, progress_page};
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::error_response;
use super::kanban::{answered, since};
use super::query::Query;
use super::tasks::task_filters;

pub(super) fn get_graph_page(project: &Member, query: &Query) -> Response {
    let filters = match task_filters(query) {
        Ok(filters) => filters,
        Err(e) => return error_response(&e),
    };
    match since(query) {
        None => answered(project, graph_page(project, &filters)),
        Some(since) => answered(project, graph_refresh(project, &filters, &since)),
    }
}

pub(super) fn get_progress_page(project: &Member, query: &Query) -> Response {
    let filters = match task_filters(query) {
        Ok(filters) => filters,
        Err(e) => return error_response(&e),
    };
    match since(query) {
        None => answered(project, progress_page(project, &filters)),
        Some(since) => answered(project, progress_refresh(project, &filters, &since)),
    }
}

#[cfg(test)]
mod tests;
