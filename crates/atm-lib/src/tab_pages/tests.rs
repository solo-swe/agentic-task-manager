use serde_json::json;

use super::{graph_page, progress_page};
use crate::kanban_page::{ACTIVE_SPRINT, kanban_page};
use crate::query::Filters;
use crate::runtime::MemoryRuntime;
use crate::task_digest::fixture::store_of_every_kind_of_task;
use crate::workspaces::Member;

fn member() -> Member {
    MemoryRuntime::of(store_of_every_kind_of_task()).member("p1")
}

fn active_sprint() -> Filters {
    Filters {
        sprint: vec![ACTIVE_SPRINT.into()],
        ..Filters::default()
    }
}

#[test]
fn the_graph_page_is_the_kanban_pages_heading_and_the_graph_route_s_graph() {
    let project = member();
    let page = graph_page(&project, &active_sprint()).unwrap();
    assert_eq!(
        json!(page.heading),
        json!(kanban_page(&project, &active_sprint()).unwrap().heading)
    );
    assert_eq!(json!(page.graph), json!(project.graph().unwrap()));
}

#[test]
fn the_progress_page_is_the_heading_with_the_release_notes_and_the_history_route_s_history() {
    let project = member();
    let page = progress_page(&project, &active_sprint()).unwrap();
    let mut heading = kanban_page(&project, &active_sprint()).unwrap().heading;
    heading.releases = project.releases().unwrap();
    assert!(heading.releases.releases.iter().all(|r| r.notes.is_some()));
    assert_eq!(json!(page.heading), json!(heading));
    assert_eq!(json!(page.history), json!(project.history().unwrap()));
}

#[test]
fn a_sprint_the_project_doesnt_have_is_refused_by_both() {
    let unknown = Filters {
        sprint: vec!["Nope".into()],
        ..Filters::default()
    };
    assert_eq!(
        graph_page(&member(), &unknown)
            .map(|_| ())
            .unwrap_err()
            .code(),
        2
    );
    assert_eq!(
        progress_page(&member(), &unknown)
            .map(|_| ())
            .unwrap_err()
            .code(),
        2
    );
}
