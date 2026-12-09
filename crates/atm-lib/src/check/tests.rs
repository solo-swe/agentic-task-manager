//! `atm doctor`'s checks, on documents: each problem the task data can have, as the error or warning it is named by,
//! and the data that has none.

use serde_json::json;

use super::*;

/// The errors and warnings for a document with these tasks (and `meta`), nothing archived
fn checked(meta: &Value, tasks: &Value) -> (Vec<String>, Vec<String>) {
    check_data(&json!({"meta": meta, "tasks": tasks}), None, false, &[])
}

/// A well-formed task, with `fields` over it
fn task(id: &str, fields: &Value) -> Value {
    let mut out = json!({"id": id, "name": "n", "type": "feature", "status": "todo"});
    for (key, value) in fields.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out
}

#[test]
fn a_good_file_has_nothing_to_say() {
    let document = json!({"tasks": [
        {"id": "T-1", "name": "a", "type": "feature", "status": "done"},
        {"id": "T-2", "name": "b", "type": "feature", "status": "todo", "dependencies": ["T-1", "T-0"]}
    ]});
    let archived = [json!({"id": "T-0"}).as_object().unwrap().clone()];
    assert_eq!(
        check_data(&document, None, false, &archived),
        (Vec::new(), Vec::new())
    );
}

#[test]
fn errors_and_warnings_are_named() {
    let document = json!({"tasks": [
        {"id": "T-1", "name": "a", "type": "odd", "status": "nope", "priority": "P9", "labels": ["Bad"]},
        {"id": "T-1", "name": "b", "type": "feature", "status": "todo", "dependencies": ["T-2"]},
        {"id": "T-2", "name": "c", "type": "feature", "status": "todo", "dependencies": ["T-1"], "resolution": "done"},
        {"name": "no id"}
    ]});
    let (errors, warnings) = check_data(&document, None, false, &[]);
    assert_eq!(
        errors,
        [
            "T-1: the ID is used by 2 tasks",
            "T-1: the status 'nope' is not one of the project's statuses",
            "T-1: the label 'Bad' isn't lowercase letters, digits, - and _",
            "T-2: has a resolution (done) but isn't done or skipped",
            "task #4: needs an \"id\" (a non-empty string)",
            "dependency cycle: T-1 -> T-2 -> T-1",
        ]
    );
    assert_eq!(
        warnings,
        [
            "T-1: the type 'odd' is not one of the project's types",
            "T-1: the priority 'P9' is not one of the project's priorities",
        ]
    );
}

#[test]
fn an_unusable_vocabulary_is_an_error_and_the_defaults_check_the_rest() {
    let document = json!({"meta": {"types": []}, "tasks": [{"id": "T-1", "name": "a", "type": "feature", "status": "todo"}]});
    let (errors, _) = check_data(&document, None, false, &[]);
    assert_eq!(errors, ["meta.types must be a non-empty list"]);
}

#[test]
fn a_task_needs_a_usable_id_and_its_name_type_and_status_as_strings() {
    let (errors, _) = checked(
        &json!({}),
        &json!([
            {"id": "-x", "name": "n", "type": "feature", "status": "todo"},
            {"id": "T-2", "name": 3, "status": null},
            {"id": ""},
            "not a task"
        ]),
    );
    assert_eq!(
        errors,
        [
            "'-x': an ID is letters, digits, '.', '_' and '-', at most 64, not starting with '-'",
            "T-2: needs a 'name' (a string)",
            "T-2: needs a 'type' (a string)",
            "T-2: needs a 'status' (a string)",
            "task #3: needs an \"id\" (a non-empty string)",
            "task #4: needs an \"id\" (a non-empty string)",
        ]
    );
}

#[test]
fn the_list_fields_must_be_lists_of_strings() {
    for key in [
        "dependencies",
        "files",
        "labels",
        "requirements",
        "use_cases",
    ] {
        for bad in [json!("a"), json!([1]), json!({"a": 1})] {
            let (errors, _) = checked(&json!({}), &json!([task("T-1", &json!({key: bad}))]));
            assert_eq!(
                errors,
                [format!("T-1: '{key}' must be a list of strings")],
                "{key}: {bad}"
            );
        }
    }
}

#[test]
fn a_sprint_a_release_or_a_sprint_history_must_be_the_projects() {
    let meta = json!({"sprints": [{"id": "S1"}], "releases": [{"id": "1.0"}]});
    let (errors, _) = checked(
        &meta,
        &json!([
            task(
                "T-1",
                &json!({"sprint": "s1", "release": "1.0", "sprint_history": [{"sprint": "S1", "from": "x"}]})
            ),
            task("T-2", &json!({"sprint": "S9", "release": "2.0"})),
            task("T-3", &json!({"sprint_history": [{"from": "x"}]})),
            task("T-4", &json!({"sprint_history": "S1"}))
        ]),
    );
    assert_eq!(
        errors,
        [
            "T-2: the sprint 'S9' is not one of meta.sprints",
            "T-2: the release '2.0' is not one of meta.releases",
            "T-3: \"sprint_history\" must be a list of {\"sprint\", \"from\", \"to\"}",
            "T-4: \"sprint_history\" must be a list of {\"sprint\", \"from\", \"to\"}",
        ]
    );
}

#[test]
fn a_resolution_is_one_of_four_on_a_finished_task() {
    let (errors, _) = checked(
        &json!({}),
        &json!([
            task("T-1", &json!({"status": "done", "resolution": "fixed"})),
            task(
                "T-2",
                &json!({"status": "skipped", "resolution": "wont_do"})
            ),
            task("T-3", &json!({"status": "done", "resolution": 1})),
            task("T-4", &json!({"resolution": "obsolete"}))
        ]),
    );
    assert_eq!(
        errors,
        [
            "T-1: the resolution 'fixed' is not one of done, wont_do, duplicate, obsolete",
            "T-3: the resolution 1 is not one of done, wont_do, duplicate, obsolete",
            "T-4: has a resolution (obsolete) but isn't done or skipped",
        ]
    );
}

#[test]
fn a_duplicate_names_another_task_with_the_duplicate_resolution() {
    let archived = [json!({"id": "T-0"}).as_object().unwrap().clone()];
    let skipped_as =
        |of: &str| json!({"status": "skipped", "resolution": "duplicate", "duplicate_of": of});
    let document = json!({"tasks": [
        task("T-1", &skipped_as("T-0")),
        task("T-2", &skipped_as("T-2")),
        task("T-3", &skipped_as("T-9")),
        task("T-4", &json!({"duplicate_of": "T-1"}))
    ]});
    let (errors, _) = check_data(&document, None, false, &archived);
    assert_eq!(
        errors,
        [
            "T-2: duplicate_of 'T-2' isn't another task",
            "T-3: duplicate_of 'T-9' isn't another task",
            "T-4: duplicate_of needs the resolution duplicate",
        ]
    );
}

#[test]
fn related_tasks_are_a_list_of_other_tasks() {
    let (errors, _) = checked(
        &json!({}),
        &json!([
            task("T-1", &json!({"related": ["T-2"]})),
            task("T-2", &json!({"related": ["T-2", "T-9"]})),
            task("T-3", &json!({"related": "T-1"}))
        ]),
    );
    assert_eq!(
        errors,
        [
            "T-2: related to T-2, which isn't another task",
            "T-2: related to T-9, which isn't another task",
            "T-3: 'related' must be a list of task IDs",
        ]
    );
}

#[test]
fn a_dependency_must_exist_here_or_is_warned_about_in_another_project() {
    let (errors, warnings) = checked(
        &json!({}),
        &json!([task(
            "T-1",
            &json!({"dependencies": ["T-9", "other:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"]})
        )]),
    );
    assert_eq!(errors, ["T-1: depends on T-9, which doesn't exist"]);
    // Another project's task the registry can't find (no registry here): it counts as not done
    assert_eq!(
        warnings,
        [
            "T-1: depends on other:0190a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b, another project's task that can't be found \
          (its project not registered, or the task gone); it counts as not done"
        ]
    );
}

#[test]
fn files_matching_no_component_are_warned_about_only_in_a_project_with_components() {
    let components = json!({"components": [{"id": "cli", "paths": ["cli/**"]}]});
    let tasks = json!([
        task("T-1", &json!({"files": ["cli/a.rs"]})),
        task("T-2", &json!({"files": ["docs/x.md"]})),
        task("T-3", &json!({}))
    ]);
    let (_, warnings) = checked(&components, &tasks);
    assert_eq!(
        warnings,
        ["T-2: its files match no component (meta.components' paths)"]
    );
    assert_eq!(checked(&json!({}), &tasks), (Vec::new(), Vec::new()));
}

#[test]
fn an_id_in_both_the_task_file_and_the_archive_is_an_error() {
    let archived = [json!({"id": "T-1"}).as_object().unwrap().clone()];
    let document = json!({"tasks": [task("T-1", &json!({}))]});
    let (errors, _) = check_data(&document, None, false, &archived);
    assert_eq!(
        errors,
        ["T-1: in both tasks.json and the archive (atm db archive keeps the tasks.json copy)"]
    );
}

#[test]
fn an_open_task_in_a_closed_sprint_is_warned_about() {
    let meta = json!({"sprints": [{"id": "Old", "state": "closed"}]});
    let (_, warnings) = checked(
        &meta,
        &json!([
            task("T-1", &json!({"sprint": "Old"})),
            task("T-2", &json!({"sprint": "Old", "status": "done"}))
        ]),
    );
    assert_eq!(
        warnings,
        [
            "T-1: todo in the closed sprint 'Old', where the loop won't take it: atm sprint move T-1 --to backlog \
          (or --to active)"
        ]
    );
}

#[test]
fn a_sprints_release_must_be_the_projects() {
    let meta = json!({"sprints": [{"id": "S1", "release": "2.0"}, {"id": "S2", "release": ""}]});
    let (errors, _) = checked(&meta, &json!([]));
    assert_eq!(
        errors,
        ["the sprint 'S1': the release '2.0' is not one of meta.releases"]
    );
}

#[test]
fn a_planned_release_whose_tasks_are_all_merged_is_warned_about_with_its_last_pr() {
    let merged = |at: &str, pr: i64| json!({"release": "1.0", "status": "done", "merged_at": at, "pr": {"number": pr}});
    let tasks = json!([
        task("T-1", &merged("2026-05-01T00:00:00Z", 7)),
        task("T-2", &merged("2026-05-02T00:00:00Z", 8)),
        // A skipped task doesn't keep it planned
        task("T-3", &json!({"release": "1.0", "status": "skipped"}))
    ]);
    let (_, warnings) = checked(&json!({"releases": [{"id": "1.0"}]}), &tasks);
    assert_eq!(
        warnings,
        [
            "the release '1.0': all its tasks are merged, but it is still planned: atm vcs pushed --pr 8 releases it"
        ]
    );
    // Released already, one task not merged, or none at all: nothing to say
    let released = json!({"releases": [{"id": "1.0", "state": "released"}]});
    assert_eq!(checked(&released, &tasks).1, Vec::<String>::new());
    let one_open = json!([
        task("T-1", &merged("2026-05-01T00:00:00Z", 7)),
        task("T-2", &json!({"release": "1.0"}))
    ]);
    assert_eq!(
        checked(&json!({"releases": [{"id": "1.0"}]}), &one_open).1,
        Vec::<String>::new()
    );
    assert_eq!(
        checked(&json!({"releases": [{"id": "1.0"}]}), &json!([])).1,
        Vec::<String>::new()
    );
}

#[test]
fn a_project_is_checked_as_its_store_holds_it_with_its_count() {
    let store = atm_db::MemoryStore::new(
        vec![
            task("T-1", &json!({})).as_object().unwrap().clone(),
            task("T-2", &json!({"dependencies": ["T-9"]}))
                .as_object()
                .unwrap()
                .clone(),
        ],
        vec![],
        &Map::new(),
    )
    .unwrap();
    let report = check_project(&Project::with_store(Box::new(store)), false).unwrap();
    assert_eq!(
        report,
        DoctorReport {
            errors: vec!["T-2: depends on T-9, which doesn't exist".into()],
            warnings: Vec::new(),
            count: Some(2),
        }
    );
}
