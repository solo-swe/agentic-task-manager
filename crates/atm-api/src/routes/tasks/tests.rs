//! The tasks route on a project in memory: the query read as atm-lib's filters, the snapshot it answers with, its
//! `ETag` moving with the task data and the query only, and its refusals.

use atm_common::Revision;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::{CopyStamp, MAX_SERVED_BYTES, Member, StoreStamp};
use atm_lib::worktrees::WorkingCopy;
use axum::http::StatusCode;
use serde_json::{Value, json};

use super::*;
use crate::routes::test_support::{
    add_task, answer, claim, having, plain, project, project_with, query,
};

/// The filters of a query that has no search, or a search that is one
fn task_filters(query: &Query) -> Filters {
    super::task_filters(query).unwrap()
}

#[test]
fn no_query_keeps_every_task() {
    for text in ["", "unknown=x", "&&", "=x", "search=", "search=+++"] {
        assert_eq!(
            format!("{:?}", task_filters(&query(text))),
            format!("{:?}", Filters::default()),
            "{text}"
        );
    }
}

#[test]
fn every_filter_repeats() {
    let filters = task_filters(&query(
        "sprint=S1&sprint=S+2&status=todo&status=blocked&label=a&label=b\
         &release=1.0&release=2.0&component=api&type=bugfix&type=docs&priority=P1\
         &stage=merged&stage=in_pr&agent=claude%3Aa",
    ));
    assert_eq!(filters.sprint, ["S1", "S 2"]);
    assert_eq!(filters.status, ["todo", "blocked"]);
    assert_eq!(filters.label, ["a", "b"]);
    assert_eq!(filters.release, ["1.0", "2.0"]);
    assert_eq!(filters.component, ["api"]);
    assert_eq!(filters.type_, ["bugfix", "docs"]);
    assert_eq!(filters.priority, ["P1"]);
    assert_eq!(filters.stage, ["merged", "in_pr"]);
    assert_eq!(filters.agent, ["claude:a"]);
    // The tasks a key typed whole names (ATM-1235), by their IDs
    let only = task_filters(&query("only=T-1&only=&only=T-2")).only;
    assert_eq!(
        only.iter()
            .map(atm_common::TaskId::as_str)
            .collect::<Vec<_>>(),
        ["T-1", "T-2"]
    );
    // A blank value is no value
    assert_eq!(
        task_filters(&query("sprint=&status=")).sprint,
        Vec::<String>::new()
    );
}

#[test]
fn a_flag_is_on_only_for_true_or_1() {
    type Flag = fn(&Filters) -> bool;
    let flags: [(&str, Flag); 7] = [
        ("backlog", |f| f.backlog),
        ("ready", |f| f.ready),
        ("blocked", |f| f.blocked),
        ("in_pr", |f| f.in_pr),
        ("with_user", |f| f.with_user),
        ("question_for_you", |f| f.question_for_you),
        ("archived", |f| f.archived),
    ];
    for (name, on) in flags {
        for (value, expected) in [
            ("true", true),
            ("TRUE", true),
            ("True", true),
            ("1", true),
            ("0", false),
            ("false", false),
            ("yes", false),
            ("", false),
        ] {
            let filters = task_filters(&query(&format!("{name}={value}")));
            assert_eq!(on(&filters), expected, "{name}={value}");
            // Only its own flag
            let others_on = flags
                .iter()
                .filter(|(n, f)| *n != name && f(&filters))
                .count();
            assert_eq!(others_on, 0, "{name}={value}");
        }
    }
    // The first value counts
    assert!(task_filters(&query("ready=1&ready=0")).ready);
    assert!(!task_filters(&query("ready=0&ready=1")).ready);
}

/// An atm listing as `p1` a project with T-1 to do and T-2 done
fn two_tasks() -> MemoryRuntime {
    MemoryRuntime::of(project(&json!([
        {"id": "T-1", "name": "One", "status": "todo"},
        {"id": "T-2", "name": "Two", "status": "done"}
    ])))
}

fn ids(body: &Value) -> Vec<&str> {
    body["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .filter_map(|t| t["task"]["id"].as_str())
        .collect()
}

#[test]
fn the_tasks_are_those_the_querys_filters_keep_with_the_projects_meta() {
    let member = two_tasks().member("p1");
    let all = answer(get_tasks(&member, &query(""), &plain()));
    assert_eq!(all.status, StatusCode::OK);
    assert_eq!(all.header("content-type"), "application/json");
    let body = all.unstamped();
    assert_eq!(ids(&body), ["T-1", "T-2"], "{body}");
    assert_eq!(body["meta"]["project"], "App");
    assert_ne!(all.tag(), "");
    let todo = answer(get_tasks(&member, &query("status=todo"), &plain()));
    assert_eq!(ids(&todo.unstamped()), ["T-1"]);
    // None kept: an empty list, still the project's
    let none = answer(get_tasks(&member, &query("status=blocked"), &plain()));
    assert_eq!(ids(&none.unstamped()), Vec::<&str>::new());
}

#[test]
fn the_tasks_are_a_304_until_the_task_data_or_the_query_changes() {
    let fixture = two_tasks();
    let tag = answer(get_tasks(
        &fixture.member("p1"),
        &query("status=todo"),
        &plain(),
    ))
    .tag();
    let again = answer(get_tasks(
        &fixture.member("p1"),
        &query("status=todo"),
        &having(&tag),
    ));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    assert_eq!(again.tag(), tag);
    // Another query is another version; the same one written another way is the same
    for (text, changed) in [("status=done", true), ("status=todo&unknown=", false)] {
        let status = answer(get_tasks(
            &fixture.member("p1"),
            &query(text),
            &having(&tag),
        ))
        .status;
        assert_eq!(status == StatusCode::OK, changed, "{text}");
    }
    // A claim isn't the task data: still unchanged
    claim(&fixture, "T-1", "claude:a", "/main", "2026-05-01T10:00:00Z");
    let claimed = answer(get_tasks(
        &fixture.member("p1"),
        &query("status=todo"),
        &having(&tag),
    ));
    assert_eq!(claimed.status, StatusCode::NOT_MODIFIED);
    // A task written is
    add_task(
        &fixture,
        &json!({"id": "T-3", "name": "Three", "status": "todo"}),
    );
    let changed = answer(get_tasks(
        &fixture.member("p1"),
        &query("status=todo"),
        &having(&tag),
    ));
    assert_eq!(changed.status, StatusCode::OK);
    assert_eq!(ids(&changed.unstamped()), ["T-1", "T-3"]);
}

/// `?collection=inbox` lists the inbox's items as the tasks are listed (ADR-019), under a tag of its own; a collection
/// atm doesn't know is the request's fault
#[test]
fn the_collection_query_lists_the_inbox_and_an_unknown_one_is_400() {
    let fixture = MemoryRuntime::of(project_with(
        &json!([{"id": "T-1", "name": "One", "status": "todo"}]),
        &json!({"project": "App", "key": "APP"}),
    ));
    let mut user = fixture.member("p1").project_as_user().unwrap();
    atm_lib::inbox::add(&mut user, "Noted", None).unwrap();
    let member = fixture.member("p1");
    let tasks = answer(get_tasks(&member, &query("collection=tasks"), &plain()));
    assert_eq!(ids(&tasks.unstamped()), ["T-1"]);
    let inbox = answer(get_tasks(&member, &query("collection=inbox"), &plain()));
    assert_eq!(inbox.status, StatusCode::OK);
    let body = inbox.unstamped();
    let names: Vec<&str> = body["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .filter_map(|t| t["task"]["name"].as_str())
        .collect();
    assert_eq!(names, ["Noted"], "{body}");
    assert_ne!(inbox.tag(), tasks.tag());
    let refused = answer(get_tasks(&member, &query("collection=nope"), &plain()));
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
    assert_eq!(refused.tag(), "");
}

/// `?search=` keeps the tasks the store finds for it (ATM-1214), with the other filters, the archive's too; a text that
/// isn't a search is the request's fault, said in the search's words, and untagged
#[test]
fn a_search_keeps_the_tasks_it_finds_and_one_that_isnt_a_search_is_400() {
    let fixture = MemoryRuntime::of(project(&json!([
        {"id": "T-1", "name": "Parse the config", "status": "todo"},
        {"id": "T-2", "name": "Docs", "description": "Explain the config file", "status": "done"},
        {"id": "T-3", "name": "Configure CI", "status": "todo"}
    ])));
    let member = fixture.member("p1");
    let found =
        |text: &str| ids(&answer(get_tasks(&member, &query(text), &plain())).unstamped()).join(" ");
    assert_eq!(found("search=config"), "T-1 T-2");
    assert_eq!(found("search=config%2A"), "T-1 T-2 T-3");
    assert_eq!(found("search=config+NOT+file"), "T-1");
    assert_eq!(found("search=config&status=done"), "T-2");
    assert_eq!(found("search=missing"), "");
    // Each search is a version of its own
    let tag = |text: &str| answer(get_tasks(&member, &query(text), &plain())).tag();
    assert_ne!(tag("search=config"), tag("search=docs"));
    for text in ["search=ATM-1166", "search=name%3Aconfig", "search=%22open"] {
        let refused = answer(get_tasks(&member, &query(text), &plain()));
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{text}");
        assert_ne!(refused.error(), "", "{text}");
        assert_eq!(refused.tag(), "", "{text}");
    }
}

/// The page (ATM-1220): `sort`, `offset` and `limit` cut what the filters keep, and `total` counts it before the cut;
/// each page is a version of its own; an order atm doesn't know, an offset that isn't a count or a limit out of 0 to
/// 1,000 is the request's fault, untagged
#[test]
fn a_page_of_what_the_filters_keep_comes_with_its_total_and_a_bad_page_is_400() {
    let fixture = MemoryRuntime::of(project(&json!([
        {"id": "T-3", "number": 3, "name": "Three", "status": "todo", "created_at": "2026-01-03T00:00:00Z"},
        {"id": "T-1", "number": 1, "name": "One", "status": "todo", "created_at": "2026-01-01T00:00:00Z"},
        {"id": "T-2", "number": 2, "name": "Two", "status": "done", "created_at": "2026-01-02T00:00:00Z"}
    ])));
    let member = fixture.member("p1");
    let page = |text: &str| {
        let body = answer(get_tasks(&member, &query(text), &plain())).unstamped();
        (ids(&body).join(" "), body["total"].clone())
    };
    assert_eq!(page(""), ("T-3 T-1 T-2".into(), json!(3)));
    assert_eq!(page("sort=key&limit=2"), ("T-1 T-2".into(), json!(3)));
    assert_eq!(page("sort=key&offset=2&limit=2"), ("T-3".into(), json!(3)));
    assert_eq!(
        page("sort=recently_created&limit=1"),
        ("T-3".into(), json!(3))
    );
    assert_eq!(
        page("status=todo&sort=key&offset=1"),
        ("T-3".into(), json!(2))
    );
    assert_eq!(page("sort=key&offset=9"), (String::new(), json!(3)));
    // A page of none (ATM-1218): what comes with the tasks, and their total, without any
    let none = answer(get_tasks(&member, &query("limit=0"), &plain())).unstamped();
    assert_eq!((ids(&none).len(), &none["total"]), (0, &json!(3)));
    assert!(!none["meta"].is_null() && !none["vocabulary"].is_null());
    // The sprints and releases are routes of their own (ATM-1256)
    assert!(none.get("sprints").is_none() && none.get("releases").is_none());
    // The List's and the board's orders (ATM-1237): T-1 and T-3 to do and ready (no dependencies), by number
    assert_eq!(page("sort=priority"), ("T-1 T-2 T-3".into(), json!(3)));
    assert_eq!(page("sort=ready_first"), ("T-1 T-3 T-2".into(), json!(3)));
    // What the filters keep by kind, before the cut
    let body = answer(get_tasks(&member, &query("sort=key&limit=1"), &plain())).unstamped();
    assert_eq!(
        (&body["kinds"]["todo"], &body["kinds"]["done"]),
        (&json!(2), &json!(1))
    );
    let tag = |text: &str| answer(get_tasks(&member, &query(text), &plain())).tag();
    assert_ne!(tag("sort=key&limit=2"), tag("sort=key&offset=2&limit=2"));
    for text in [
        "sort=name",
        "offset=-1",
        "offset=x",
        "limit=1001",
        "limit=x",
    ] {
        let refused = answer(get_tasks(&member, &query(text), &plain()));
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{text}");
        assert_ne!(refused.error(), "", "{text}");
        assert_eq!(refused.tag(), "", "{text}");
    }
}

/// A filter naming no such sprint or release is the request's fault (400, ATM-664), and a refusal isn't tagged
#[test]
fn a_filter_naming_no_such_sprint_or_release_is_400_untagged() {
    let member = two_tasks().member("p1");
    for text in ["sprint=Nope", "release=9.9"] {
        let refused = answer(get_tasks(&member, &query(text), &plain()));
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{text}");
        assert_ne!(refused.error(), "", "{text}");
        assert_eq!(refused.tag(), "", "{text}");
    }
}

/// A working copy at folder `path`, the main one or a linked one, its task data at `revision`
fn copy(path: &str, main: bool, revision: u64) -> CopyStamp {
    CopyStamp(
        WorkingCopy {
            path: path.to_string(),
            branch: None,
            main,
        },
        Some(Revision::counted(revision)),
    )
}

/// A task a linked working copy got further with is shown from it (ATM-1242): its copies' task data is part of the
/// answer, and with linked ones the claims too (a task decided elsewhere isn't shown from its copy); a claim alone
/// changes nothing for a project with no linked copy
#[test]
fn the_tasks_are_tagged_by_the_working_copies_and_with_linked_ones_by_the_claims() {
    let found = two_tasks().member("p1");
    let stamped = |copies: Vec<CopyStamp>, claims: u64| Member {
        entry: found.entry.clone(),
        stamp: StoreStamp {
            copies,
            claims: Some(Revision::counted(claims)),
            ..found.stamp.clone()
        },
        runtime: found.runtime.clone(),
    };
    let status =
        |member: &Member, tag: &str| answer(get_tasks(member, &query(""), &having(tag))).status;
    let main = stamped(vec![copy("/main", true, 1)], 1);
    let tag = answer(get_tasks(&main, &query(""), &plain())).tag();
    assert_eq!(
        status(&stamped(vec![copy("/main", true, 1)], 2), &tag),
        StatusCode::NOT_MODIFIED
    );
    let linked = vec![copy("/main", true, 1), copy("/wt", false, 1)];
    assert_eq!(status(&stamped(linked.clone(), 1), &tag), StatusCode::OK);
    let tag = answer(get_tasks(&stamped(linked.clone(), 1), &query(""), &plain())).tag();
    assert_eq!(
        status(&stamped(linked.clone(), 1), &tag),
        StatusCode::NOT_MODIFIED
    );
    for changed in [
        stamped(vec![copy("/main", true, 1), copy("/wt", false, 2)], 1),
        stamped(linked, 2),
    ] {
        assert_eq!(status(&changed, &tag), StatusCode::OK);
    }
}

/// Task data over the limit is refused before anything is worked out for it, whatever version the client has
#[test]
fn task_data_too_large_is_413_and_at_the_limit_it_is_read() {
    let found = two_tasks().member("p1");
    let sized = |size: atm_common::ByteCount| Member {
        entry: found.entry.clone(),
        stamp: StoreStamp {
            size,
            ..found.stamp.clone()
        },
        runtime: found.runtime.clone(),
    };
    for size in [
        MAX_SERVED_BYTES.next(),
        atm_common::ByteCount::new(u64::MAX),
    ] {
        let refused = answer(get_tasks(&sized(size), &query(""), &having("\"any\"")));
        assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
        assert_eq!(refused.json(), json!({"error": "larger than 100 MB"}));
    }
    let at_limit = answer(get_tasks(&sized(MAX_SERVED_BYTES), &query(""), &plain()));
    assert_eq!(at_limit.status, StatusCode::OK);
}
