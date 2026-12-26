use atm_lib::kanban_page::kanban_page;
use atm_lib::workspaces::Member;
use axum::response::Response;

use super::query::Query;
use super::tasks::task_filters;
use super::{error_response, now_of, ok_json, stamped};

pub(super) fn get_kanban(project: &Member, query: &Query) -> Response {
    match task_filters(query).and_then(|filters| kanban_page(project, &filters)) {
        Ok(page) => ok_json(&stamped(page, now_of(project)), None),
        Err(e) => error_response(&e),
    }
}

#[cfg(test)]
mod tests;
