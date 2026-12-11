//! The inbox's rules (who may add, from which state) are atm-lib's and its tests'; the checks before a change reaches
//! a route (Host, Origin, session token, JSON) are `serve_request`'s, as for reviews. Here, on fixtures: which route
//! each method and resource reach, what each change writes and the status it answers, and the read's `ETag`.

use atm_common::inbox::InboxState;
use atm_lib::MemoryStore;
use atm_lib::inbox::{InboxPage, Listing};
use serde_json::{Value, json};

use atm_lib::runtime::MemoryRuntime;

use super::super::test_support::{Answer, answer, having, plain, project_with, query};
use super::*;

const INBOX: &str = "/api/v2/workspaces/default/projects/p1/inbox";

/// The task data of a project keyed `APP`, its inbox empty.
fn app() -> MemoryStore {
    project_with(&json!([]), &json!({"project": "App", "key": "APP"}))
}

/// An atm listing `app()` as `p1`, with the open item 1 (`Open one`) and item 2 (`Old one`) discarded, as the user
/// left them.
fn with_items() -> MemoryRuntime {
    let fixture = MemoryRuntime::of(app());
    let mut user = fixture.member("p1").project_as_user().unwrap();
    inbox::add(&mut user, "Open one", None).unwrap();
    let old = inbox::add(&mut user, "Old one", None).unwrap();
    let old = inbox::item_reference(old.item.id().unwrap().as_str()).unwrap();
    inbox::discard(&mut user, &old, "Done already").unwrap();
    fixture
}

/// What atm-lib lists of the project `p1`.
fn listed(fixture: &MemoryRuntime, which: Listing, archived: bool) -> InboxPage {
    inbox::list(&fixture.member("p1").project().unwrap(), which, archived).unwrap()
}

/// The items of `p1`'s inbox: their IDs, texts and states.
fn items(fixture: &MemoryRuntime) -> Value {
    let page = listed(fixture, Listing::All, false);
    let page = serde_json::to_value(&page).unwrap();
    json!(
        page["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| json!([i["id"], i["text"], i["state"]]))
            .collect::<Vec<_>>()
    )
}

/// The ID of the item in `state` among `items`.
fn item_in(items: &Value, state: &str) -> String {
    items
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i[2] == state)
        .and_then(|i| i[0].as_str())
        .expect("an item in that state")
        .to_owned()
}

fn list(fixture: &MemoryRuntime, text: &str, request: &HeaderMap) -> Answer {
    answer(get_inbox(&fixture.member("p1"), &query(text), request))
}

fn send(fixture: &MemoryRuntime, method: &Method, resource: &str, body: Value) -> Answer {
    answer(serve_inbox_change(
        &Projects::of(fixture.workspaces()),
        method,
        &format!("{INBOX}{resource}"),
        &super::super::tests::body(body),
    ))
}

#[test]
fn only_a_projects_inbox_takes_changes() {
    for (path, ok) in [
        ("/api/v2/workspaces/work/projects/p1/inbox", true),
        (
            "/api/v2/workspaces/work/projects/p1/inbox/IN-3/decisions",
            true,
        ),
        (
            "/api/v2/workspaces/work/projects/p1/inbox/IN-3/replies",
            true,
        ),
        ("/api/v2/workspaces/work/projects/p1/inboxes", false),
        ("/api/v2/workspaces//projects/p1/inbox", false),
        ("/api/v2/workspaces/work/projects//inbox", false),
        ("/api/v1/projects/p1/inbox", false),
        ("/api/v2/workspaces/work/projects/p1/tasks", false),
    ] {
        assert_eq!(is_inbox_path(path), ok, "{path}");
    }
}

#[test]
fn the_list_is_the_state_and_the_archive_the_query_names() {
    let fixture = with_items();
    for (text, which, archived) in [
        ("", Listing::Open, false),
        ("state=created", Listing::Open, false),
        ("state=discarded", Listing::In(InboxState::Discarded), false),
        (
            "state=injected&archived=1",
            Listing::In(InboxState::Injected),
            true,
        ),
        ("state=all&archived=true", Listing::All, true),
        ("state=all", Listing::All, false),
        ("archived=0", Listing::Open, false),
        ("archived=false", Listing::Open, false),
    ] {
        let got = list(&fixture, text, &plain());
        assert_eq!(got.status, StatusCode::OK, "{text}");
        assert_eq!(
            got.unstamped(),
            json!(listed(&fixture, which, archived)),
            "{text}"
        );
    }
    let open = list(&fixture, "", &plain()).unstamped();
    assert_eq!(open["items"].as_array().unwrap().len(), 1);
    assert_eq!(open["items"][0]["text"], "Open one");
}

#[test]
fn a_state_or_an_archive_that_isnt_one_is_a_bad_request() {
    let fixture = with_items();
    for (text, error) in [
        ("state=open", "no inbox state \"open\""),
        ("archived=yes", "archived is 1 or 0"),
    ] {
        let got = list(&fixture, text, &plain());
        assert_eq!(got.status, StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(got.error(), error, "{text}");
        assert_eq!(got.tag(), "", "{text}");
    }
}

/// Tagged by what it holds: a poll of it unchanged is a 304, until the inbox changes; the archive's listing is another
/// version, even with the same items
#[test]
fn the_list_is_a_304_until_the_inbox_changes() {
    let fixture = with_items();
    let tag = list(&fixture, "", &plain()).tag();
    assert!(tag.starts_with('"'), "{tag}");
    let again = list(&fixture, "", &having(&tag));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    let archived = list(&fixture, "archived=1", &having(&tag));
    assert_eq!(archived.status, StatusCode::OK);
    assert_ne!(archived.tag(), tag);
    let added = send(&fixture, &Method::POST, "", json!({"text": "Another"}));
    assert_eq!(added.status, StatusCode::CREATED);
    let changed = list(&fixture, "", &having(&tag));
    assert_eq!(changed.status, StatusCode::OK);
    assert_ne!(changed.tag(), tag);
}

/// The other projects an item was left in are found through the user's registry, not the runtime's workspaces
/// (ATM-918 R4): here, none, so none asked
#[test]
fn asked_of_you_with_none_asked_is_an_empty_list_a_poll_of_it_a_304() {
    let fixture = with_items();
    let got = answer(get_asked(&fixture.member("p1"), &plain()));
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.unstamped(), json!({ "asked": [] }));
    let tag = got.tag();
    assert_eq!(tag, etag(&json!(["asked", []])));
    assert_eq!(
        answer(get_asked(&fixture.member("p1"), &having(&tag))).status,
        StatusCode::NOT_MODIFIED
    );
}

#[test]
fn asked_of_a_project_with_no_name_is_refused() {
    let fixture = MemoryRuntime::of(project_with(&json!([]), &json!({})));
    let got = answer(get_asked(&fixture.member("p1"), &plain()));
    assert_eq!(got.status, StatusCode::BAD_REQUEST);
    assert_eq!(got.error(), "this project has no key or ID to name it by");
}

/// Each change, as the user at the machine (only a person adds to a project's own inbox): what it wrote, and its
/// answer, the item it made or changed, 201 or 200, never kept
#[test]
fn each_change_writes_as_the_user_and_answers_the_item() {
    let fixture = MemoryRuntime::of(app());
    let added = send(&fixture, &Method::POST, "", json!({"text": "Note"}));
    assert_eq!(added.status, StatusCode::CREATED);
    assert_eq!(added.header("cache-control"), "no-store");
    let item = added.unstamped()["item"].clone();
    let id = item["id"].as_str().unwrap().to_owned();
    assert_eq!(item["text"], "Note");
    assert_eq!(items(&fixture), json!([[id, "Note", "created"]]));
    for (method, resource, body, status, text, state) in [
        (
            Method::PATCH,
            format!("/{id}"),
            json!({"text": "Better"}),
            StatusCode::OK,
            "Better",
            "created",
        ),
        (
            Method::POST,
            format!("/{id}/decisions"),
            json!({"decision": "discarded", "reason": "Done already"}),
            StatusCode::CREATED,
            "Better",
            "discarded",
        ),
        (
            Method::POST,
            format!("/{id}/decisions"),
            json!({"decision": "restored"}),
            StatusCode::CREATED,
            "Better",
            "created",
        ),
    ] {
        let got = send(&fixture, &method, &resource, body);
        assert_eq!(got.status, status, "{method} {resource}");
        assert_eq!(got.header("cache-control"), "no-store");
        assert_eq!(got.unstamped()["item"]["id"], id.as_str());
        assert_eq!(got.unstamped()["item"]["text"], text);
        assert_eq!(
            items(&fixture),
            json!([[id, text, state]]),
            "{method} {resource}"
        );
    }
}

#[test]
fn a_reply_is_written_and_answered_201_with_the_reply() {
    let fixture = MemoryRuntime::of(app());
    let id = send(&fixture, &Method::POST, "", json!({"text": "Note"})).unstamped()["item"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let question = send(
        &fixture,
        &Method::POST,
        &format!("/{id}/replies"),
        json!({"kind": "question", "body": "Which one?"}),
    );
    assert_eq!(question.status, StatusCode::CREATED);
    assert_eq!(question.header("cache-control"), "no-store");
    let asked = question.unstamped()["reply"].clone();
    assert_eq!(asked["kind"], "question");
    assert_eq!(asked["body"], "Which one?");
    let answered = send(
        &fixture,
        &Method::POST,
        &format!("/{id}/replies"),
        json!({"kind": "answer", "body": "The first.", "answers": asked["id"]}),
    );
    assert_eq!(answered.status, StatusCode::CREATED);
    assert_eq!(answered.unstamped()["reply"]["answers"], asked["id"]);
    let reference = inbox::item_reference(&id).unwrap();
    let shown = json!(inbox::show(&fixture.member("p1").project().unwrap(), &reference).unwrap())
        .to_string();
    assert!(
        shown.contains("Which one?") && shown.contains("The first."),
        "{shown}"
    );
}

/// What atm-lib refuses: its status and message, and nothing written
#[test]
fn a_change_atm_lib_refuses_is_its_status_and_writes_nothing() {
    let fixture = with_items();
    let before = items(&fixture);
    let open = item_in(&before, "created");
    let discarded = item_in(&before, "discarded");
    for (method, resource, body, status) in [
        (
            Method::POST,
            String::new(),
            json!({"text": "  "}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::PATCH,
            "/APP-IN-99".into(),
            json!({"text": "x"}),
            StatusCode::NOT_FOUND,
        ),
        (
            Method::PATCH,
            format!("/{discarded}"),
            json!({"text": "x"}),
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            format!("/{open}/decisions"),
            json!({"decision": "discarded"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            format!("/{open}/decisions"),
            json!({"decision": "restored"}),
            StatusCode::FORBIDDEN,
        ),
        (
            Method::POST,
            format!("/{open}/replies"),
            json!({"kind": "shout", "body": "x"}),
            StatusCode::BAD_REQUEST,
        ),
        (
            Method::POST,
            format!("/{open}/replies"),
            json!({"kind": "answer", "body": "x", "answers": "r9"}),
            StatusCode::NOT_FOUND,
        ),
    ] {
        let got = send(&fixture, &method, &resource, body.clone());
        assert_eq!(got.status, status, "{method} {resource} {body}");
        assert_ne!(got.error(), "", "{method} {resource} {body}");
        assert_eq!(items(&fixture), before, "{method} {resource} {body}");
    }
}

#[test]
fn a_body_that_isnt_the_request_is_a_bad_request_and_writes_nothing() {
    let fixture = with_items();
    let before = items(&fixture);
    let open = item_in(&before, "created");
    for (method, resource, body) in [
        // An unknown field: deny_unknown_fields
        (
            Method::POST,
            String::new(),
            json!({"text": "x", "by": "claude:a"}),
        ),
        (Method::POST, String::new(), json!({})),
        (Method::POST, String::new(), json!(["x"])),
        (Method::PATCH, format!("/{open}"), json!({"text": 3})),
        // An injection isn't the page's: no such decision
        (
            Method::POST,
            format!("/{open}/decisions"),
            json!({"decision": "injected", "tasks": ["ATM-1"]}),
        ),
        (
            Method::POST,
            format!("/{open}/decisions"),
            json!({"decision": "discarded", "why": "x"}),
        ),
        // A reply is this project's: no origin, no author from the body
        (
            Method::POST,
            format!("/{open}/replies"),
            json!({"kind": "answer", "body": "x", "answers": "r1", "from_project": "LFB"}),
        ),
        (
            Method::POST,
            format!("/{open}/replies"),
            json!({"kind": "note", "body": "x", "by": "claude:a"}),
        ),
        (
            Method::POST,
            format!("/{open}/replies"),
            json!({"kind": "note"}),
        ),
        (
            Method::POST,
            format!("/{open}/replies"),
            json!(["note", "x"]),
        ),
    ] {
        let got = send(&fixture, &method, &resource, body.clone());
        assert_eq!(got.status, StatusCode::BAD_REQUEST, "{body}");
        assert_eq!(items(&fixture), before, "{body}");
    }
}

#[test]
fn a_resource_no_route_has_is_404_and_a_method_it_isnt_for_405() {
    let fixture = with_items();
    for (method, resource, status) in [
        (Method::GET, "", StatusCode::METHOD_NOT_ALLOWED),
        (Method::PUT, "", StatusCode::METHOD_NOT_ALLOWED),
        (Method::DELETE, "/IN-3", StatusCode::METHOD_NOT_ALLOWED),
        (
            Method::PATCH,
            "/IN-3/decisions",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (Method::GET, "/IN-3/replies", StatusCode::METHOD_NOT_ALLOWED),
        (
            Method::PATCH,
            "/IN-3/replies",
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (Method::POST, "/IN-3/replies/r1", StatusCode::NOT_FOUND),
        (Method::POST, "/IN-3/injections", StatusCode::NOT_FOUND),
        (Method::POST, "/IN-3/decisions/x", StatusCode::NOT_FOUND),
        (Method::PATCH, "//", StatusCode::NOT_FOUND),
    ] {
        let got = send(&fixture, &method, resource, json!({"text": "x"}));
        assert_eq!(got.status, status, "{method} {resource}");
    }
}

#[test]
fn an_unknown_workspace_or_project_or_a_path_outside_is_404() {
    let fixture = MemoryRuntime::of(app());
    for path in [
        "/api/v2/workspaces/nope/projects/p1/inbox",
        "/api/v2/workspaces/default/projects/nope/inbox",
        "/api/v2/workspaces/default/projects/p1/tasks",
        "/api/v1/projects/p1/inbox",
    ] {
        let got = answer(serve_inbox_change(
            &Projects::of(fixture.workspaces()),
            &Method::POST,
            path,
            &super::super::tests::body(json!({"text": "x"})),
        ));
        assert_eq!(got.status, StatusCode::NOT_FOUND, "{path}");
    }
    assert_eq!(items(&fixture), json!([]));
}

#[test]
fn the_inbox_of_a_project_that_cant_be_opened_is_its_error_untagged() {
    let dir = atm_common::test_dir::TestDir::new();
    let broken = super::super::test_support::unopenable(&dir);
    let got = answer(get_inbox(&broken, &query(""), &plain()));
    assert_eq!(got.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(got.tag(), "");
}
