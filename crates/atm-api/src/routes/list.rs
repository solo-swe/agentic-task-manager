use atm_lib::list_page::{ListGrouping, list_page};
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::task_filters;
use super::{error_response, now_of, ok_json, stamped};

pub(super) fn get_list(project: &Member, query: &Query) -> Response {
    let by = query
        .first("by")
        .map_or(Ok(ListGrouping::Sprint), ListGrouping::named);
    let asked: Vec<String> = query.all("group").map(String::from).collect();
    match by.and_then(|by| {
        task_filters(query).and_then(|filters| list_page(project, &filters, by, &asked))
    }) {
        Ok(page) => ok_json(&stamped(page, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
