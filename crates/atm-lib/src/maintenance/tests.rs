use atm_common::pathtext::PathText;
use serde_json::{Value, json};
use std::cell::Cell;
use std::fs;

use super::merge_versions_on;
use atm_common::test_dir::TestDir;

fn versions(dir: &TestDir, base: &str, ours: &str, theirs: &str) -> [std::path::PathBuf; 3] {
    let paths = ["base", "ours", "theirs"].map(|n| dir.path().join(n));
    for (path, text) in paths.iter().zip([base, ours, theirs]) {
        fs::write(path, text).unwrap();
    }
    paths
}

fn never_asked() -> Vec<String> {
    panic!("the base branch is asked only for a task file")
}

#[test]
fn a_task_file_goes_to_the_stores_merge_asking_the_base_branch_once() {
    let doc = |tasks: Value| json!({"meta": {}, "tasks": tasks}).to_string();
    let one = json!({"id": "T-1", "name": "One", "status": "todo"});
    let two = json!({"id": "T-2", "name": "Two", "status": "todo"});
    for path in [None, Some(".agentic-task-manager/tasks.json")] {
        let dir = TestDir::new();
        let [base, ours, theirs] = versions(
            &dir,
            &doc(json!([one])),
            &doc(json!([one, two])),
            &doc(json!([one])),
        );
        let asked = Cell::new(0);
        let conflicts = merge_versions_on(&base, &ours, &theirs, path, || {
            asked.set(asked.get() + 1);
            Vec::new()
        })
        .unwrap();
        assert_eq!(
            (conflicts, asked.get()),
            (Vec::<String>::new(), 1),
            "{path:?}"
        );
        let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
        assert_eq!(merged["tasks"].as_array().unwrap().len(), 2, "{path:?}");
    }
}

#[test]
fn the_inbox_is_merged_as_the_task_file_it_is() {
    let dir = TestDir::new();
    let doc = |tasks: Value| json!({"meta": {"collection": "inbox"}, "tasks": tasks}).to_string();
    let one =
        json!({"id": "01a29606-e8d7-74f6-b361-01bd5144f871", "number": 1, "status": "created"});
    let two =
        json!({"id": "01a29606-e8d7-74f6-b361-01bd5144f872", "number": 2, "status": "created"});
    let [base, ours, theirs] = versions(
        &dir,
        &doc(json!([])),
        &doc(json!([one])),
        &doc(json!([two])),
    );
    let path = Some(".agentic-task-manager/inbox.json");
    let conflicts = merge_versions_on(&base, &ours, &theirs, path, Vec::new).unwrap();
    assert_eq!(conflicts, Vec::<String>::new());
    let merged: Value = serde_json::from_str(&fs::read_to_string(&ours).unwrap()).unwrap();
    assert_eq!(merged["meta"]["collection"], "inbox");
    assert_eq!(merged["tasks"].as_array().unwrap().len(), 2);
}

#[test]
fn a_reviews_files_are_merged_by_the_review_merge() {
    let dir = TestDir::new();
    let [base, ours, theirs] = versions(&dir, "", "", "");
    fs::remove_file(&base).unwrap();
    let conflicts = merge_versions_on(
        &base,
        &ours,
        &theirs,
        Some("reviews/CR-1-ab12/comments.md"),
        never_asked,
    )
    .unwrap();
    assert_eq!(conflicts, Vec::<String>::new());
    fs::write(&ours, "no header").unwrap();
    assert!(merge_versions_on(&base, &ours, &theirs, Some("review.md"), never_asked).is_err());
    assert_eq!(fs::read_to_string(&ours).unwrap(), "no header");
    fs::remove_file(&theirs).unwrap();
    let refused =
        merge_versions_on(&base, &ours, &theirs, Some("comments.md"), never_asked).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with(&format!("{}: ", theirs.shown())),
        "named as atm shows a path (ATM-995): {refused}"
    );
}
