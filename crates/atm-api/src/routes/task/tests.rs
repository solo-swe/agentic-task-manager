use atm_common::test_dir::TestDir;
use atm_lib::runtime::MemoryRuntime;
use atm_lib::workspaces::{MAX_SERVED_BYTES, StoreStamp};
use axum::http::StatusCode;
use serde_json::json;

use super::*;
use crate::routes::test_support::{
    add_task, answer, having, plain, project_with, query, unopenable,
};

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(project_with(
        &json!([
            {"id": "T-1", "name": "One", "status": "todo", "dependencies": ["T-2"]},
            {"id": "T-2", "name": "Two", "status": "done"},
            {"id": "I-1", "name": "An idea", "status": "open", "collection": "inbox"}
        ]),
        &json!({"project": "App"}),
    ))
}

#[test]
fn the_task_is_atm_libs_with_the_tasks_it_links() {
    let member = fixture().member("p1");
    let one = answer(get_task(&member, "T-1", &query(""), &plain()));
    assert_eq!(one.status, StatusCode::OK);
    let body = one.json();
    assert_eq!(body["task"]["name"], "One");
    assert_eq!(body["derived"]["linked"][0]["id"], "T-2");
    assert_eq!(body["derived"]["linked"][0]["status"], "done");
    let idea = answer(get_task(
        &member,
        "I-1",
        &query("collection=inbox"),
        &plain(),
    ))
    .json();
    assert_eq!(idea["task"]["name"], "An idea");
}

#[test]
fn an_unchanged_answer_should_be_not_modified_whatever_else_changed_until_its_own_does() {
    let fixture = fixture();
    let first = answer(get_task(&fixture.member("p1"), "T-1", &query(""), &plain()));
    let tag = first.tag();
    assert_ne!(tag, "");
    let again = answer(get_task(
        &fixture.member("p1"),
        "T-1",
        &query(""),
        &having(&tag),
    ));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    assert_eq!(again.tag(), tag);
    let other = answer(get_task(
        &fixture.member("p1"),
        "T-2",
        &query(""),
        &having(&tag),
    ));
    assert_eq!(other.status, StatusCode::OK);
    add_task(
        &fixture,
        &json!({"id": "T-3", "name": "Three", "status": "todo"}),
    );
    let unrelated = answer(get_task(
        &fixture.member("p1"),
        "T-1",
        &query(""),
        &having(&tag),
    ));
    assert_eq!(unrelated.status, StatusCode::NOT_MODIFIED);
    add_task(
        &fixture,
        &json!({"id": "T-4", "name": "Four", "status": "todo", "dependencies": ["T-1"]}),
    );
    let changed = answer(get_task(
        &fixture.member("p1"),
        "T-1",
        &query(""),
        &having(&tag),
    ));
    assert_eq!(changed.status, StatusCode::OK);
    assert_ne!(changed.tag(), tag);
}

#[test]
fn the_tag_should_follow_the_answer_so_a_merge_into_the_base_moves_it_with_the_tasks_unchanged() {
    use atm_lib::FakeRepository;
    let on = |merged: bool| {
        let mut repo = FakeRepository::with_files(&[]);
        let base = repo.commit_on_head("base", "base", &[("a", Some(b"1"))]);
        let work = repo.commit_on_head("work", "work", &[("a", Some(b"2"))]);
        repo.names
            .insert("main".into(), if merged { work.clone() } else { base });
        repo.names.insert("feature".into(), work.clone());
        repo.branches = vec!["main".into(), "feature".into()];
        let tasks =
            json!([{"id": "T-1", "name": "One", "status": "done", "commit": work.as_str()}]);
        MemoryRuntime::of(project_with(&tasks, &json!({"project": "App"})))
            .with_vcs("p1", repo.handle())
    };
    let before = on(false);
    let tag = answer(get_task(&before.member("p1"), "T-1", &query(""), &plain())).tag();
    let again = answer(get_task(
        &before.member("p1"),
        "T-1",
        &query(""),
        &having(&tag),
    ));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    let merged = answer(get_task(
        &on(true).member("p1"),
        "T-1",
        &query(""),
        &having(&tag),
    ));
    assert_eq!(merged.status, StatusCode::OK);
    assert_eq!(merged.json()["derived"]["commit_location"]["in_base"], true);
    assert_ne!(merged.tag(), tag);
}

#[test]
fn a_key_of_no_task_of_the_collection_is_404_and_an_unknown_collection_400() {
    let member = fixture().member("p1");
    for (key, q) in [("T-9", ""), ("I-1", ""), ("T-1", "collection=inbox")] {
        let refused = answer(get_task(&member, key, &query(q), &plain()));
        assert_eq!(refused.status, StatusCode::NOT_FOUND, "{key} {q}");
        assert_ne!(refused.error(), "");
    }
    let refused = answer(get_task(
        &member,
        "T-1",
        &query("collection=nope"),
        &plain(),
    ));
    assert_eq!(refused.status, StatusCode::BAD_REQUEST);
}

#[test]
fn a_tasks_changes_are_its_revisions_and_its_undo_lists() {
    use atm_common::revision_history::{RevisionName, TaskRevision};
    let revision = |name: &str| TaskRevision {
        name: RevisionName::of(name),
        author: Some(atm_common::Actor::named("Ada")),
        at: None,
        changed: None,
    };
    let store = project_with(
        &json!([{"id": "T-1", "name": "One", "status": "todo"}]),
        &json!({}),
    )
    .with_history([(
        atm_common::TaskId::parse("T-1").unwrap(),
        vec![revision("3"), revision("2"), revision("1")],
    )]);
    let fixture = MemoryRuntime::of(store);
    let member = fixture.member("p1");
    let two = answer(get_task_changes(&member, "T-1", &query("limit=2")));
    assert_eq!(two.status, StatusCode::OK);
    assert_eq!(two.tag(), "", "never cached");
    let body = two.json();
    assert_eq!(
        body["history"]["revisions"].as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(body["history"]["more"], json!(true));
    assert_eq!(
        (body["undo"].clone(), body["redo"].clone()),
        (json!(null), json!(null))
    );
    let edit = atm_lib::edit::TaskEdit {
        name: Some("Renamed".into()),
        ..atm_lib::edit::TaskEdit::default()
    };
    let mut project = fixture.member("p1").project().unwrap();
    atm_lib::edit::edit_existing_task(
        &mut project,
        &atm_common::TaskId::parse("T-1").unwrap(),
        &edit,
    )
    .unwrap();
    let after = answer(get_task_changes(&member, "T-1", &query(""))).json();
    assert_eq!(after["undo"], json!({"kind": "edit"}));
    let plain = self::fixture();
    assert_eq!(
        answer(get_task_changes(&plain.member("p1"), "T-1", &query(""))).json()["history"],
        json!(null)
    );
    for limit in ["0", "101", "x", "-1"] {
        let refused = answer(get_task_changes(
            &member,
            "T-1",
            &query(&format!("limit={limit}")),
        ));
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{limit}");
    }
    assert_eq!(
        answer(get_task_changes(&member, "T-9", &query(""))).status,
        StatusCode::NOT_FOUND
    );
}

#[test]
fn task_data_too_large_or_a_project_that_cant_be_opened_is_its_error() {
    let found = fixture().member("p1");
    let over = Member {
        entry: found.entry.clone(),
        stamp: StoreStamp {
            size: MAX_SERVED_BYTES.next(),
            ..found.stamp.clone()
        },
        runtime: found.runtime.clone(),
    };
    assert_eq!(
        answer(get_task(&over, "T-1", &query(""), &having("\"any\""))).status,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    let dir = TestDir::new();
    let broken = answer(get_task(&unopenable(&dir), "T-1", &query(""), &plain()));
    assert_ne!(broken.status, StatusCode::OK);
    assert_ne!(broken.error(), "");
}
