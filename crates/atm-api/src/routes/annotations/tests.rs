use atm_lib::FakeRepository;
use atm_lib::runtime::MemoryRuntime;
use axum::http::StatusCode;
use serde::Serialize;
use serde_json::{Value, json};

use super::super::test_support::{Answer, answer, project, query};
use super::*;

fn repository() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n"))]);
    repo.commit_on_head("c1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n"))]);
    repo
}

fn member(repo: &FakeRepository) -> Member {
    MemoryRuntime::of(project(&json!([])))
        .with_vcs("p1", repo.handle())
        .member("p1")
}

fn annotations(project: &Member, text: &str) -> Answer {
    answer(get_annotations(project, &query(text)))
}

fn as_json<T: Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap()
}

#[test]
fn a_file_or_its_lines_are_answered_as_atm_lib_annotates_them() {
    let repo = repository();
    let project = member(&repo);
    let c1 = repo.names["c1"].to_string();
    let whole = annotations(&project, &format!("path=a.md&at={c1}"));
    assert_eq!(whole.status, StatusCode::OK);
    let expected = project.annotations("a.md", Some(&c1), None).unwrap();
    assert_eq!(whole.json(), as_json(&expected));
    assert!(whole.json()["file_chains"].is_array());
    assert_eq!(whole.json()["lines"].as_array().map(Vec::len), Some(2));
    assert_eq!(whole.tag(), "");

    let two = annotations(&project, &format!("path=a.md&at={c1}&lines=2"));
    assert_eq!(two.status, StatusCode::OK);
    let lines = project.annotations("a.md", Some(&c1), Some("2")).unwrap();
    assert_eq!(two.json(), as_json(&lines));
    assert_eq!(two.json()["tasks"][0]["key"], "ATM-1");
    let base = repo.names["base"].to_string();
    let older = annotations(&project, &format!("path=a.md&at={base}&lines=1-2"));
    assert_eq!(older.json()["lines"].as_array().map(Vec::len), Some(2));
}

#[test]
fn with_no_commit_the_working_copys_file_is_annotated() {
    let mut repo = repository();
    repo.file("a.md").data = b"1\ntwo\nnew\n".to_vec();
    repo.file("a.md").tracked = true;
    let project = member(&repo);
    let working = annotations(&project, "path=a.md");
    assert_eq!(working.status, StatusCode::OK);
    assert_eq!(
        working.json(),
        as_json(&project.annotations("a.md", None, None).unwrap())
    );
    assert_eq!(working.json()["lines"][2]["origin"], Value::Null);
}

#[test]
fn what_cant_be_annotated_is_refused_with_its_status() {
    let repo = repository();
    let project = member(&repo);
    let c1 = repo.names["c1"].to_string();
    let without_git =
        MemoryRuntime::of(super::super::test_support::project(&json!([]))).member("p1");
    for (text, on, status) in [
        ("", &project, StatusCode::BAD_REQUEST),
        ("path=..%2Fx", &project, StatusCode::BAD_REQUEST),
        ("path=a.md&at=HEAD", &project, StatusCode::BAD_REQUEST),
        (
            &*format!("path=a.md&at={c1}&lines=2-1"),
            &project,
            StatusCode::BAD_REQUEST,
        ),
        (
            &*format!("path=a.md&at={c1}&lines=1-201"),
            &project,
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
        ("path=a.md", &without_git, StatusCode::FORBIDDEN),
    ] {
        let refused = annotations(on, text);
        assert_eq!(refused.status, status, "{text}");
        assert!(refused.json()["error"].is_string(), "{text}");
    }
}
