use atm_lib::list_page::{ListGrouping, list_page};
use atm_lib::tab_changes::list_refresh;
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::error_response;
use super::kanban::{answered, since};
use super::query::Query;
use super::tasks::task_filters;

pub(super) fn get_list(project: &Member, query: &Query) -> Response {
    let by = query
        .first("by")
        .map_or(Ok(ListGrouping::Sprint), ListGrouping::named);
    let asked: Vec<String> = query.all("group").map(String::from).collect();
    let (by, filters) = match by.and_then(|by| Ok((by, task_filters(query)?))) {
        Ok(asked) => asked,
        Err(e) => return error_response(&e),
    };
    match since(query) {
        None => answered(project, list_page(project, &filters, by, &asked)),
        Some(since) => answered(project, list_refresh(project, &filters, by, &asked, &since)),
    }
}

#[cfg(test)]
mod tests;
