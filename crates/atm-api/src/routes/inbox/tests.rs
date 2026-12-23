//! *Asked of you*'s answer and `ETag`, on fixtures; what it reads across projects is atm-lib's and its tests'.

use serde_json::json;

use atm_lib::runtime::MemoryRuntime;

use super::super::test_support::{answer, having, plain, project_with};
use super::*;

/// The other projects an item was left in are found through the user's registry, not the runtime's workspaces
/// (ATM-918 R4): here, none, so none asked
#[test]
fn asked_of_you_with_none_asked_is_an_empty_list_a_poll_of_it_a_304() {
    let fixture = MemoryRuntime::of(project_with(
        &json!([]),
        &json!({"project": "App", "key": "APP"}),
    ));
    let got = answer(get_asked(&fixture.member("p1"), &plain()));
    assert_eq!(got.status, axum::http::StatusCode::OK);
    assert_eq!(got.unstamped(), json!({ "asked": [] }));
    let tag = got.tag();
    assert_eq!(tag, etag(&json!(["asked", []])));
    assert_eq!(
        answer(get_asked(&fixture.member("p1"), &having(&tag))).status,
        axum::http::StatusCode::NOT_MODIFIED
    );
}

#[test]
fn asked_of_a_project_with_no_name_is_refused() {
    let fixture = MemoryRuntime::of(project_with(&json!([]), &json!({})));
    let got = answer(get_asked(&fixture.member("p1"), &plain()));
    assert_eq!(got.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(got.error(), "this project has no key or ID to name it by");
}

#[test]
fn asked_of_a_project_that_cant_be_opened_is_its_error_untagged() {
    let dir = atm_common::test_dir::TestDir::new();
    let broken = super::super::test_support::unopenable(&dir);
    let got = answer(get_asked(&broken, &plain()));
    assert_eq!(got.status, axum::http::StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(got.tag(), "");
}
