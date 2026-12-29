use atm_common::{ChangeCursor, TaskId};
use atm_db::Dao;
use serde_json::{Value, json};

use super::{
    GraphRefresh, KanbanRefresh, ListRefresh, ProgressRefresh, graph_refresh, kanban_refresh,
    keys_of, list_refresh, nodes_of, progress_refresh,
};
use crate::kanban_page::{BACKLOG, kanban_page};
use crate::list_page::{ListGrouping, WHOLE_LIST, list_page};
use crate::query::{Filters, NO_VALUE};
use crate::runtime::MemoryRuntime;
use crate::tab_pages::{graph_page, progress_page};
use crate::task_digest::fixture::store_of_every_kind_of_task;
use crate::workspaces::Member;

fn member() -> Member {
    MemoryRuntime::of(store_of_every_kind_of_task()).member("p1")
}

fn cursor_now(project: &Member) -> ChangeCursor {
    project.project().unwrap().store().cursor().unwrap()
}

fn a_task_removed(project: &Member) {
    let held = project.project().unwrap();
    held.view()
        .task_dao()
        .unwrap()
        .delete(&TaskId::parse("T-5").unwrap())
        .unwrap();
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

#[test]
fn each_tabs_page_says_where_the_store_stood_before_it_was_read() {
    let project = member();
    let now = cursor_now(&project);
    let filters = Filters::default();
    assert_eq!(kanban_page(&project, &filters).unwrap().cursor, now);
    let list = list_page(&project, &filters, ListGrouping::Sprint, &[]).unwrap();
    assert_eq!(list.cursor, now);
    assert_eq!(graph_page(&project, &filters).unwrap().cursor, now);
    assert_eq!(progress_page(&project, &filters).unwrap().cursor, now);
}

fn heading_of(answer: &Value) -> &Value {
    &answer["heading"]
}

fn unchanged(answer: &Value, cursor: &ChangeCursor) {
    assert_eq!(answer["answer"], "changes", "{answer}");
    assert_eq!(answer["cursor"], json!(cursor));
    let heading = heading_of(answer);
    for part in ["tally", "facets", "stats", "sprints", "releases"] {
        assert_eq!(heading[part], Value::Null, "{part} isn't read again");
    }
    assert_eq!(heading["changed"], json!([]));
    assert!(heading["sync"].is_object(), "the sync line always");
    assert!(heading["claims"]["claims"].is_array(), "the claims always");
}

#[test]
fn nothing_changed_since_a_page_answers_the_claims_the_sync_line_and_the_cursor_only() {
    let project = member();
    let since = cursor_now(&project);
    let filters = Filters::default();
    let kanban = json!(kanban_refresh(&project, &filters, &since).unwrap());
    unchanged(&kanban, &since);
    assert_eq!(kanban["columns"], json!([]));
    let list = json!(list_refresh(&project, &filters, ListGrouping::Label, &[], &since).unwrap());
    unchanged(&list, &since);
    assert_eq!(list["groups"], json!([]));
    for answer in [
        json!(graph_refresh(&project, &filters, &since).unwrap()),
        json!(progress_refresh(&project, &filters, &since).unwrap()),
    ] {
        unchanged(&answer, &since);
        assert_eq!(
            [&answer["working"], &answer["archived"], &answer["removed"]],
            [&json!([]), &json!([]), &json!([])]
        );
    }
}

#[test]
fn a_store_that_cant_say_what_changed_answers_the_whole_page() {
    let project = member();
    let since = cursor_now(&project);
    a_task_removed(&project);
    let filters = Filters::default();
    let KanbanRefresh::Page(kanban) = kanban_refresh(&project, &filters, &since).unwrap() else {
        panic!("the memory store says Reset: the whole page");
    };
    assert_eq!(kanban.cursor, cursor_now(&project));
    assert!(matches!(
        list_refresh(&project, &filters, ListGrouping::Sprint, &[], &since).unwrap(),
        ListRefresh::Page(_)
    ));
    assert!(matches!(
        graph_refresh(&project, &filters, &since).unwrap(),
        GraphRefresh::Page(_)
    ));
    assert!(matches!(
        progress_refresh(&project, &filters, &since).unwrap(),
        ProgressRefresh::Page(_)
    ));
}

#[test]
fn a_cursor_of_another_store_answers_the_whole_page() {
    let project = member();
    let other = ChangeCursor::of_text("not this store's");
    let answer = json!(kanban_refresh(&project, &Filters::default(), &other).unwrap());
    assert_eq!(answer["answer"], "page");
    assert_eq!(answer["cursor"], json!(cursor_now(&project)));
    assert!(answer["columns"][0]["tasks"].is_array());
}

#[test]
fn a_changed_task_is_in_the_list_groups_of_its_values_or_the_none_group() {
    let task = |value: Value| serde_json::from_value::<atm_common::Task>(value).unwrap();
    let full =
        task(json!({"id": "T-1", "sprint": "S1", "labels": ["ux", "api"], "components": ["web"]}));
    let bare = task(json!({"id": "T-2"}));
    let cases = [
        (&full, ListGrouping::Sprint, vec!["S1"]),
        (&bare, ListGrouping::Sprint, vec![BACKLOG]),
        (&full, ListGrouping::Label, vec!["ux", "api"]),
        (&bare, ListGrouping::Label, vec![NO_VALUE]),
        (&full, ListGrouping::Component, vec!["web"]),
        (&bare, ListGrouping::Component, vec![NO_VALUE]),
        (&full, ListGrouping::None, vec![WHOLE_LIST]),
    ];
    for (task, by, keys) in cases {
        assert_eq!(keys_of(task, by), keys, "{by:?}");
    }
}

#[test]
fn the_changed_tasks_nodes_are_kept_in_their_place_and_the_others_said_removed() {
    let (working, archived, removed) = nodes_of(
        &[tid("T-2"), tid("T-4"), tid("T-9")],
        vec![tid("T-1"), tid("T-2")],
        vec![tid("T-3"), tid("T-4")],
        |id| id,
    );
    assert_eq!(working, [tid("T-2")]);
    assert_eq!(archived, [tid("T-4")]);
    assert_eq!(removed, [tid("T-9")]);
}
