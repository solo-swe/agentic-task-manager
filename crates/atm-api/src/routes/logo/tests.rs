use axum::http::StatusCode;
use serde_json::json;

use super::*;
use atm_lib::runtime::MemoryRuntime;

use crate::routes::test_support::{answer, folder_project, having, plain, project};
use atm_common::test_dir::TestDir;

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";

fn with_logo(dir: &TestDir, content: &str) -> MemoryRuntime {
    let folder = folder_project(dir, "app", &json!({"project": "App", "logo": "logo.svg"}));
    dir.with_file("app/logo.svg", content);
    MemoryRuntime::default().listing_folder("default", "p1", &folder)
}

#[test]
fn a_logo_is_its_bytes_as_its_type_sandboxed_and_asked_for_each_time() {
    let dir = TestDir::new();
    let got = answer(get_logo(&with_logo(&dir, SVG).member("p1"), &plain()));
    assert_eq!(got.status, StatusCode::OK);
    assert_eq!(got.body, SVG.as_bytes());
    assert_eq!(got.header("content-type"), "image/svg+xml");
    assert_eq!(
        got.header("content-security-policy"),
        "default-src 'none'; style-src 'unsafe-inline'; sandbox"
    );
    assert_eq!(got.header("x-content-type-options"), "nosniff");
    assert_eq!(got.header("cache-control"), "no-cache");
    assert_ne!(got.tag(), "");
}

#[test]
fn a_logo_is_a_304_until_its_file_changes() {
    let dir = TestDir::new();
    let fixture = with_logo(&dir, SVG);
    let tag = answer(get_logo(&fixture.member("p1"), &plain())).tag();
    let again = answer(get_logo(&fixture.member("p1"), &having(&tag)));
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.body, b"");
    assert!(again.header("content-security-policy").ends_with("sandbox"));
    dir.with_file(
        "app/logo.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"><g/></svg>",
    );
    assert_eq!(
        answer(get_logo(&fixture.member("p1"), &having(&tag))).status,
        StatusCode::OK
    );
}

#[test]
fn no_logo_named_or_found_or_its_file_gone_is_not_found_untagged() {
    let dir = TestDir::new();
    let gone = with_logo(&dir, SVG);
    std::fs::remove_file(dir.path().join("app/logo.svg")).unwrap();
    let in_memory = MemoryRuntime::of(project(&json!([{"id": "T-1", "name": "One"}])));
    for fixture in [gone, in_memory] {
        let got = answer(get_logo(&fixture.member("p1"), &plain()));
        assert_eq!(got.status, StatusCode::NOT_FOUND);
        assert_eq!(got.json(), json!({"error": "no logo"}));
        assert_eq!(got.tag(), "");
    }
}

#[cfg(unix)]
#[test]
fn a_logo_that_cant_be_read_is_not_found_untagged() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TestDir::new();
    let fixture = with_logo(&dir, SVG);
    let file = dir.path().join("app/logo.svg");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&file).is_ok() {
        return;
    }
    let got = answer(get_logo(&fixture.member("p1"), &plain()));
    assert_eq!(got.status, StatusCode::NOT_FOUND);
    assert_eq!(got.json(), json!({"error": "no logo"}));
    assert_eq!(got.tag(), "");
}
