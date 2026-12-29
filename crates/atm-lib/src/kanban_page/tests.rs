use atm_common::Collection;
use serde_json::json;

use super::{ACTIVE_SPRINT, BACKLOG, KanbanPage, kanban_page, with_sprints_named};
use crate::query::Filters;
use crate::releases::{ReleaseView, ReleaseViews};
use crate::runtime::MemoryRuntime;
use crate::stats::StatsQuery;
use crate::task_digest::fixture::store_of_every_kind_of_task;
use crate::workspaces::Member;

fn member() -> Member {
    MemoryRuntime::of(store_of_every_kind_of_task()).member("p1")
}

fn sprints(names: &[&str]) -> Filters {
    Filters {
        sprint: names.iter().map(ToString::to_string).collect(),
        ..Filters::default()
    }
}

fn columns(page: &KanbanPage) -> Vec<(Vec<String>, Vec<String>, u64)> {
    page.columns
        .iter()
        .map(|c| {
            (
                c.statuses.iter().map(ToString::to_string).collect(),
                c.tasks
                    .iter()
                    .map(|t| t.id().unwrap().to_string())
                    .collect(),
                json!(c.total).as_u64().unwrap(),
            )
        })
        .collect()
}

fn column(statuses: &[&str], ids: &[&str], total: u64) -> (Vec<String>, Vec<String>, u64) {
    (
        statuses.iter().map(ToString::to_string).collect(),
        ids.iter().map(ToString::to_string).collect(),
        total,
    )
}

#[test]
fn each_status_is_a_column_of_the_active_sprints_tasks_in_its_order_then_the_others_in_use() {
    let page = kanban_page(&member(), &sprints(&[ACTIVE_SPRINT])).unwrap();
    assert_eq!(
        columns(&page),
        [
            column(&["todo"], &["T-6", "LEGACY-B"], 2),
            column(&["in_progress"], &["T-3"], 1),
            column(&["in_review"], &["T-4"], 1),
            column(&["blocked"], &["T-5"], 1),
            column(&["done"], &[], 0),
            column(&["skipped"], &[], 0),
            column(&["nonsense"], &["T-9"], 1),
        ]
    );
}

#[test]
fn a_column_is_the_tasks_routes_page_of_its_status_and_order_as_cards() {
    let project = member();
    let page = kanban_page(&project, &sprints(&["S1"])).unwrap();
    let done = page
        .columns
        .iter()
        .find(|c| c.statuses.iter().any(|s| s.as_str() == "done"))
        .unwrap();
    let route = project
        .tasks(
            Collection::Tasks,
            &Filters {
                status: vec!["done".into()],
                page: atm_common::task_page::TaskPage {
                    order: Some(atm_common::task_page::TaskOrder::RecentlyCompleted),
                    start: atm_common::task_page::ListCount::default(),
                    size: Some(atm_common::task_page::PageSize::new(50).unwrap()),
                },
                ..sprints(&["S1"])
            },
        )
        .unwrap()
        .as_cards();
    assert_eq!(json!(done.tasks), json!(route.tasks));
    assert_eq!(json!(done.tasks[1].task).get("description"), None);
    assert_eq!(json!(done.kinds), json!(route.kinds));
    assert_eq!(
        done.tasks
            .iter()
            .map(|t| t.id().unwrap().to_string())
            .collect::<Vec<String>>(),
        ["LEGACY-A", "T-1"],
        "the last completed first"
    );
}

#[test]
fn the_heading_is_what_each_of_its_routes_answers_without_what_only_other_tabs_show() {
    let project = member();
    let filters = sprints(&["S2"]);
    let heading = kanban_page(&project, &filters).unwrap().heading;
    assert_eq!(json!(heading.sprints), json!(project.sprints().unwrap()));
    let releases = project.releases().unwrap();
    assert!(releases.releases.iter().all(|r| r.notes.is_some()));
    assert_eq!(
        json!(heading.releases),
        json!(ReleaseViews {
            releases: releases
                .releases
                .into_iter()
                .map(ReleaseView::figures)
                .collect()
        }),
        "the releases' figures, their notes left to the Progress tab"
    );
    assert!(heading.releases.releases.iter().all(|r| r.notes.is_none()));
    assert_eq!(
        json!(heading.tally),
        json!(
            project
                .tallies(Collection::Tasks, &Filters::default())
                .unwrap()
        )
    );
    assert_eq!(
        json!(heading.facets),
        json!(project.tallies(Collection::Tasks, &filters).unwrap())
    );
    let stats = project.stats(&StatsQuery::default()).unwrap();
    assert!(stats.histogram.is_some());
    assert_eq!(
        json!(heading.stats),
        json!(stats.without_histogram()),
        "the stats, their histogram left to the Project tab"
    );
    assert!(json!(heading.stats).get("histogram").is_none());
    assert_eq!(json!(heading.sync), json!(project.sync().unwrap()));
    assert_eq!(json!(heading.claims.claims), json!(project.claims()));
    assert!(heading.facts.tasks.is_empty(), "the facts without tasks");
    assert_eq!(json!(heading.facts.meta)["key"], "ATM");
}

#[test]
fn the_status_filter_keeps_its_columns_only() {
    let page = kanban_page(
        &member(),
        &Filters {
            status: vec!["blocked".into(), "nonsense".into()],
            ..Filters::default()
        },
    )
    .unwrap();
    assert_eq!(
        columns(&page),
        [
            column(&["blocked"], &["T-5"], 1),
            column(&["nonsense"], &["T-9"], 1)
        ]
    );
}

#[test]
fn the_backlog_and_the_active_sprint_are_named_by_the_addresss_values() {
    let vocab = member().project().unwrap().data().vocabulary().unwrap();
    let named = with_sprints_named(&sprints(&[ACTIVE_SPRINT, BACKLOG, "S3"]), &vocab);
    assert_eq!(named.sprint, ["S2", "S3"]);
    assert!(named.backlog);
    let without_active = atm_common::Vocabulary::default();
    assert!(
        with_sprints_named(&sprints(&[ACTIVE_SPRINT]), &without_active)
            .sprint
            .is_empty(),
        "no sprint filter while none is active"
    );
    let backlog = kanban_page(&member(), &sprints(&[BACKLOG])).unwrap();
    assert_eq!(columns(&backlog)[0], column(&["todo"], &["T-8"], 1));
}

#[test]
fn a_sprint_the_project_doesnt_have_is_refused() {
    assert_eq!(
        kanban_page(&member(), &sprints(&["Nope"]))
            .map(|_| ())
            .unwrap_err()
            .code(),
        2
    );
}
