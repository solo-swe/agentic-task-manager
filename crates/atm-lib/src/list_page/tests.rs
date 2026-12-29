use atm_common::Collection;
use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use serde_json::json;

use super::{ListGrouping, ListPage, WHOLE_LIST, list_page};
use crate::kanban_page::{ACTIVE_SPRINT, BACKLOG, kanban_page};
use crate::query::{Filters, NO_VALUE, TaskView};
use crate::runtime::MemoryRuntime;
use crate::task_digest::fixture::store_of_every_kind_of_task;
use crate::workspaces::Member;

fn member() -> Member {
    MemoryRuntime::of(store_of_every_kind_of_task()).member("p1")
}

fn every_group(filters: &Filters, by: ListGrouping) -> ListPage {
    list_page(&member(), filters, by, &[]).unwrap()
}

fn groups(page: &ListPage) -> Vec<(String, Vec<String>, u64)> {
    page.groups
        .iter()
        .map(|g| {
            (
                g.key.clone(),
                g.tasks
                    .iter()
                    .map(|t| t.id().unwrap().to_string())
                    .collect(),
                json!(g.total).as_u64().unwrap(),
            )
        })
        .collect()
}

fn group(key: &str, ids: &[&str], total: u64) -> (String, Vec<String>, u64) {
    (
        key.to_owned(),
        ids.iter().map(ToString::to_string).collect(),
        total,
    )
}

fn keys(page: &ListPage) -> Vec<String> {
    page.groups.iter().map(|g| g.key.clone()).collect()
}

#[test]
fn by_sprint_each_sprint_in_use_and_the_backlog_is_a_group_of_its_first_page() {
    let page = every_group(&Filters::default(), ListGrouping::Sprint);
    assert_eq!(
        groups(&page),
        [
            group("S1", &["T-1", "T-2", "LEGACY-A"], 3),
            group("S2", &["T-3", "T-4", "T-5", "T-6", "T-9", "LEGACY-B"], 6),
            group("S3", &["T-7"], 1),
            group(BACKLOG, &["T-8"], 1),
        ]
    );
}

#[test]
fn a_group_is_the_tasks_routes_first_page_of_its_value_in_the_lists_order_as_rows() {
    let project = member();
    let sorted = Filters {
        page: TaskPage {
            order: Some(TaskOrder::Priority),
            ..TaskPage::default()
        },
        ..Filters::default()
    };
    let page = list_page(&project, &sorted, ListGrouping::Sprint, &[]).unwrap();
    let s1 = page.groups.iter().find(|g| g.key == "S1").unwrap();
    let route = project
        .task_page(
            Collection::Tasks,
            &Filters {
                sprint: vec!["S1".into()],
                page: TaskPage {
                    order: Some(TaskOrder::Priority),
                    start: ListCount::default(),
                    size: Some(PageSize::new(50).unwrap()),
                },
                ..Filters::default()
            },
        )
        .unwrap();
    let rows: Vec<TaskView> = route.tasks.into_iter().map(TaskView::as_row).collect();
    assert_eq!(json!(s1.tasks), json!(rows));
    assert_eq!(json!(s1.kinds), json!(route.kinds));
    assert_eq!(json!(s1.tasks[0].task).get("sprint_history"), None, "a row");
    let s2 = page.groups.iter().find(|g| g.key == "S2").unwrap();
    assert_eq!(
        s2.tasks[0].id().unwrap().as_str(),
        "T-6",
        "the most urgent first"
    );
    assert_eq!(
        json!(page.heading),
        json!(kanban_page(&project, &sorted).unwrap().heading),
        "the heading is the Kanban page's"
    );
}

#[test]
fn only_the_groups_asked_for_are_answered_when_some_are() {
    let asked = ["S3".to_owned(), BACKLOG.to_owned(), "Nope".to_owned()];
    let page = list_page(&member(), &Filters::default(), ListGrouping::Sprint, &asked).unwrap();
    assert_eq!(keys(&page), ["S3", BACKLOG]);
}

#[test]
fn the_groupings_own_filter_keeps_its_groups_only_the_active_sprint_by_its_id() {
    let filters = Filters {
        sprint: vec![ACTIVE_SPRINT.into()],
        backlog: true,
        ..Filters::default()
    };
    assert_eq!(
        keys(&every_group(&filters, ListGrouping::Sprint)),
        ["S2", BACKLOG]
    );
    let one_label = Filters {
        label: vec!["api".into()],
        ..Filters::default()
    };
    assert_eq!(
        groups(&every_group(&one_label, ListGrouping::Label)),
        [group("api", &["T-8"], 1)]
    );
}

#[test]
fn by_label_or_component_the_tasks_with_none_are_the_last_group() {
    let by_label = every_group(&Filters::default(), ListGrouping::Label);
    assert_eq!(keys(&by_label), ["api", "ui", NO_VALUE]);
    assert_eq!(json!(by_label.groups[2].total), 9);
    let by_component = every_group(&Filters::default(), ListGrouping::Component);
    assert_eq!(groups(&by_component)[0], group("app", &["T-1"], 1));
    assert_eq!(keys(&by_component), ["app", NO_VALUE]);
}

#[test]
fn ungrouped_the_list_is_one_group_of_every_task_the_filters_keep() {
    let page = every_group(&Filters::default(), ListGrouping::None);
    assert_eq!(keys(&page), [WHOLE_LIST]);
    assert_eq!(json!(page.groups[0].total), 11);
}

#[test]
fn a_grouping_is_named_as_the_address_names_it() {
    assert_eq!(ListGrouping::named("sprint").unwrap(), ListGrouping::Sprint);
    assert_eq!(ListGrouping::named("label").unwrap(), ListGrouping::Label);
    assert_eq!(
        ListGrouping::named("component").unwrap(),
        ListGrouping::Component
    );
    assert_eq!(ListGrouping::named("none").unwrap(), ListGrouping::None);
    assert_eq!(ListGrouping::named("status").unwrap_err().code(), 2);
}

#[test]
fn a_sprint_the_project_doesnt_have_is_refused() {
    let unknown = Filters {
        sprint: vec!["Nope".into()],
        ..Filters::default()
    };
    assert_eq!(
        list_page(&member(), &unknown, ListGrouping::Sprint, &[])
            .map(|_| ())
            .unwrap_err()
            .code(),
        2
    );
}
