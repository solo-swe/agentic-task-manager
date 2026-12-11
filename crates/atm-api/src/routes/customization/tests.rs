//! What a view may be is atm-common's, its revision atm-db's, reading and changing it atm-lib's. Here, on a runtime of
//! memory parts: what each answer is, its `ETag` and how `If-Match` names a revision, and each class of refusal.

use atm_common::Customization;
use atm_lib::runtime::MemoryRuntime;
use serde_json::{Value, json};

use super::super::test_support::{Answer, answer, having, plain};
use super::super::{QueryString, serve};
use super::*;

fn get(projects: &Projects, request: &HeaderMap) -> Answer {
    answer(serve(
        projects,
        CUSTOMIZATION_PATH,
        QueryString(""),
        request,
    ))
}

fn put(projects: &Projects, body: Value, if_match: Option<&str>) -> Answer {
    answer(serve_customization_change(
        projects,
        &Method::PUT,
        &super::super::tests::body(body),
        if_match,
    ))
}

/// The defaults, the Task List shown as well.
fn with_list() -> Value {
    let mut customization = Customization::default();
    customization.project_view[1].shown = true;
    serde_json::to_value(customization).unwrap()
}

#[test]
fn a_user_with_none_gets_the_defaults_and_a_tag_that_answers_304() {
    let atm = MemoryRuntime::default();
    let projects = Projects::of(atm.workspaces());
    let got = get(&projects, &plain());

    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(
        got.unstamped(),
        json!({"customization": Customization::default(), "kept": false})
    );
    assert_eq!(got.tag(), "\"da39a3ee5e6b4b0d\"");
    assert_eq!(
        get(&projects, &having(&got.tag())).status,
        StatusCode::NOT_MODIFIED
    );
}

#[test]
fn a_put_from_what_was_read_is_kept_and_answered_with_its_new_tag() {
    let atm = MemoryRuntime::default();
    let projects = Projects::of(atm.workspaces());
    let read = get(&projects, &plain());
    let kept = put(&projects, with_list(), Some(&read.tag()));

    assert_eq!(kept.status, StatusCode::OK);
    assert_eq!(
        kept.unstamped(),
        json!({"customization": with_list(), "kept": true})
    );
    assert_ne!(kept.tag(), read.tag());
    // The next read is the same, at that tag; the old one no longer answers 304
    let again = get(&projects, &plain());
    assert_eq!(again.unstamped(), kept.unstamped());
    assert_eq!(again.tag(), kept.tag());
    assert_eq!(get(&projects, &having(&read.tag())).status, StatusCode::OK);
}

#[test]
fn a_put_from_a_tag_another_window_changed_is_a_409_and_nothing_is_kept() {
    let atm = MemoryRuntime::default();
    let projects = Projects::of(atm.workspaces());
    let read = get(&projects, &plain()).tag();
    let first = put(&projects, with_list(), Some(&read));
    assert_eq!(first.status, StatusCode::OK);

    let second = put(
        &projects,
        serde_json::to_value(Customization::default()).unwrap(),
        Some(&read),
    );
    assert_eq!(second.status, StatusCode::CONFLICT);
    assert!(
        second.error().contains("changed since it was read"),
        "{}",
        second.error()
    );
    assert_eq!(get(&projects, &plain()).tag(), first.tag());
}

#[test]
fn if_match_names_a_tag_quoted_or_weak_and_any_or_none_keeps_it_whatever_it_is_at() {
    for (if_match, kept) in [
        (Some("\"da39a3ee5e6b4b0d\""), true),
        (Some("W/\"da39a3ee5e6b4b0d\""), true),
        (Some("da39a3ee5e6b4b0d"), true),
        (Some("*"), true),
        (None, true),
        (Some("\"0123456789abcdef\""), false),
    ] {
        let atm = MemoryRuntime::default();
        let projects = Projects::of(atm.workspaces());
        let answer = put(&projects, with_list(), if_match);
        let expected = if kept {
            StatusCode::OK
        } else {
            StatusCode::CONFLICT
        };
        assert_eq!(answer.status, expected, "{if_match:?}");
    }
}

#[test]
fn a_body_that_isnt_a_customization_is_a_400_and_nothing_is_kept() {
    let mut unknown_tab = with_list();
    unknown_tab["project_view"][0]["tab"] = json!("roadmap");
    let mut none_shown = with_list();
    none_shown["all_projects_view"][0]["shown"] = json!(false);
    let mut unknown_field = with_list();
    unknown_field["layout"] = json!("compact");
    let mut missing = with_list();
    missing.as_object_mut().unwrap().remove("project_view");
    let mut project_views = with_list();
    project_views["project_views"] = json!({"default": {"atm": []}});
    for (case, body) in [
        ("a tab this atm hasn't", unknown_tab),
        ("none shown", none_shown),
        ("a field it doesn't have", unknown_field),
        ("a view missing", missing),
        ("a project's own view (not yet)", project_views),
        ("a list", json!([1, 2])),
        ("a text", json!("kanban")),
    ] {
        let atm = MemoryRuntime::default();
        let projects = Projects::of(atm.workspaces());
        let refused = put(&projects, body, None);
        assert_eq!(refused.status, StatusCode::BAD_REQUEST, "{case}");
        assert!(!refused.error().is_empty(), "{case}");
        assert_eq!(atm.customization().text(), "", "{case}");
    }
}

#[test]
fn a_body_over_64_kb_is_a_413_and_nothing_is_kept() {
    let atm = MemoryRuntime::default();
    let projects = Projects::of(atm.workspaces());
    let mut large = with_list();
    large["padding"] = json!("x".repeat(MAX_CUSTOMIZATION_BYTES));
    let refused = put(&projects, large, None);
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(atm.customization().text(), "");
}

#[test]
fn only_a_put_changes_it() {
    let atm = MemoryRuntime::default();
    let projects = Projects::of(atm.workspaces());
    for method in [Method::POST, Method::PATCH, Method::DELETE] {
        let refused = answer(serve_customization_change(
            &projects,
            &method,
            &super::super::tests::body(with_list()),
            None,
        ));
        assert_eq!(refused.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
    }
    assert_eq!(atm.customization().text(), "");
}
