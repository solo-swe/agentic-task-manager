//! The releases as the sprints and tasks see them: a sprint's release must be the project's, and a planned release
//! whose tasks are all merged is warned about with the PR that releases it.

use serde_json::{Value, json};

use super::super::test_support::{task, vocabulary};
use super::{check_merged_releases, check_sprint_releases};

fn sprint_errors(meta: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    check_sprint_releases(&vocabulary(meta), &mut errors);
    errors
}

fn merge_warnings(meta: &Value, tasks: &Value) -> Vec<String> {
    let mut warnings = Vec::new();
    check_merged_releases(&vocabulary(meta), tasks.as_array().unwrap(), &mut warnings);
    warnings
}

fn merged(at: &str, pr: i64) -> Value {
    json!({"release": "1.0", "status": "done", "merged_at": at, "pr": {"number": pr}})
}

#[test]
fn a_sprints_release_must_be_the_projects() {
    let meta = json!({
        "releases": [{"id": "1.0"}],
        "sprints": [{"id": "S1", "release": "2.0"}, {"id": "S2", "release": ""}, {"id": "S3", "release": "1.0"}, {"id": "S4"}]
    });
    assert_eq!(
        sprint_errors(&meta),
        ["the sprint 'S1': the release '2.0' is not one of meta.releases"]
    );
}

/// A release that is no release ID reads as none, and is kept: named as it is kept
#[test]
fn a_sprints_release_that_is_no_release_id_isnt_the_projects_either() {
    let meta = json!({
        "releases": [{"id": "1.0"}],
        "sprints": [{"id": "S1", "release": "x y"}, {"id": "S2", "release": "-1"}]
    });
    assert_eq!(
        sprint_errors(&meta),
        [
            "the sprint 'S1': the release 'x y' is not one of meta.releases",
            "the sprint 'S2': the release '-1' is not one of meta.releases",
        ]
    );
}

#[test]
fn a_planned_release_whose_tasks_are_all_merged_is_warned_about_with_its_last_pr() {
    let tasks = json!([
        task("T-1", &merged("2026-05-01T00:00:00Z", 7)),
        task("T-2", &merged("2026-05-02T00:00:00Z", 8)),
        // A skipped task doesn't keep it planned
        task("T-3", &json!({"release": "1.0", "status": "skipped"}))
    ]);
    let releases = json!({"releases": [{"id": "1.0"}, {"id": "2.0"}]});
    assert_eq!(
        merge_warnings(&releases, &tasks),
        [
            "the release '1.0': all its tasks are merged, but it is still planned: atm vcs pushed --pr 8 releases it"
        ]
    );
}

#[test]
fn a_merge_without_a_pr_names_none() {
    let tasks = json!([task(
        "T-1",
        &json!({"release": "1.0", "status": "done", "merged_at": "2026-05-01T00:00:00Z"})
    )]);
    assert_eq!(
        merge_warnings(&json!({"releases": [{"id": "1.0"}]}), &tasks),
        [
            "the release '1.0': all its tasks are merged, but it is still planned: atm vcs pushed --pr <n> releases it"
        ]
    );
}

#[test]
fn a_release_released_with_a_task_not_merged_or_with_no_tasks_is_left_alone() {
    let all_merged = json!([task("T-1", &merged("2026-05-01T00:00:00Z", 7))]);
    let released = json!({"releases": [{"id": "1.0", "state": "released"}]});
    assert_eq!(merge_warnings(&released, &all_merged), Vec::<String>::new());
    let planned = json!({"releases": [{"id": "1.0"}]});
    let one_open = json!([
        task("T-1", &merged("2026-05-01T00:00:00Z", 7)),
        task("T-2", &json!({"release": "1.0"}))
    ]);
    assert_eq!(merge_warnings(&planned, &one_open), Vec::<String>::new());
    assert_eq!(merge_warnings(&planned, &json!([])), Vec::<String>::new());
    // Only skipped tasks: none to merge
    let skipped = json!([task("T-1", &json!({"release": "1.0", "status": "skipped"}))]);
    assert_eq!(merge_warnings(&planned, &skipped), Vec::<String>::new());
}

#[test]
fn a_release_by_its_sprint_counts_the_sprints_tasks() {
    let meta = json!({"releases": [{"id": "1.0"}], "sprints": [{"id": "S1", "release": "1.0"}]});
    let tasks = json!([task(
        "T-1",
        &json!({"sprint": "S1", "status": "done", "merged_at": "2026-05-01T00:00:00Z", "pr": {"number": 7}})
    )]);
    assert_eq!(
        merge_warnings(&meta, &tasks),
        [
            "the release '1.0': all its tasks are merged, but it is still planned: atm vcs pushed --pr 7 releases it"
        ]
    );
}
