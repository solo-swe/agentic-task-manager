//! The logo route on a project in a folder of the test's own (a logo is found in the working copy): its bytes,
//! sandboxed, a 304 until its file changes, and not found when there is none.

use axum::http::StatusCode;
use serde_json::json;

use super::*;
use atm_lib::runtime::MemoryRuntime;

use crate::routes::test_support::{answer, folder_project, having, plain, project};
use atm_common::test_dir::TestDir;

const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\"/>";

/// `app` in `dir`, its logo `logo.svg` with `content`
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
    // An SVG could carry a script: shown, never run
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
    // Another size is another version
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
    // A project in memory has no working copy to find one in
    let in_memory = MemoryRuntime::of(project(&json!([{"id": "T-1", "name": "One"}])));
    for fixture in [gone, in_memory] {
        let got = answer(get_logo(&fixture.member("p1"), &plain()));
        assert_eq!(got.status, StatusCode::NOT_FOUND);
        assert_eq!(got.json(), json!({"error": "no logo"}));
        assert_eq!(got.tag(), "");
    }
}

/// ATM-671 (audit H8): a logo that is there but can't be read is none, never an empty image tagged as its version
#[cfg(unix)]
#[test]
fn a_logo_that_cant_be_read_is_not_found_untagged() {
    use std::os::unix::fs::PermissionsExt;
    let dir = TestDir::new();
    let fixture = with_logo(&dir, SVG);
    let file = dir.path().join("app/logo.svg");
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&file).is_ok() {
        // Run as root: every file can be read
        return;
    }
    let got = answer(get_logo(&fixture.member("p1"), &plain()));
    assert_eq!(got.status, StatusCode::NOT_FOUND);
    assert_eq!(got.json(), json!({"error": "no logo"}));
    assert_eq!(got.tag(), "");
}
