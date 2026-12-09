//! A vocabulary entry renamed (T-500): the tasks of both files follow, the default priority too, the project's own
//! list renamed in place and the defaults written when it has none, and what is refused.

use serde_json::{Value, json};

use super::super::test_support::{meta, project_with};
use super::{RenamedTerm, VocabList, rename_term, renamed_in_place};

#[test]
fn a_type_renamed_is_followed_by_the_tasks_of_both_files_and_the_defaults_are_written() {
    let mut p = project_with(
        &json!([{"id": "T-1", "type": "bugfix"}, {"id": "T-2", "type": "feature"}]),
        &json!([{"id": "T-0", "type": "bugfix"}]),
        &json!({}),
    );
    let renamed = rename_term(&mut p, VocabList::Type, "bugfix", Some("bug"), Some("Bug")).unwrap();
    assert_eq!(
        renamed,
        RenamedTerm {
            from: "bugfix".into(),
            to: "bug".into(),
            label: json!("Bug"),
            tasks: 1,
            archived: 1,
        }
    );
    let types = meta(&p)["types"].as_array().unwrap().clone();
    assert!(types.contains(&json!({"id": "bug", "label": "Bug"})));
    assert_eq!(
        p.store().get_task("T-1").unwrap().unwrap().task_type(),
        Some("bug")
    );
    assert_eq!(
        p.store()
            .get_archived_task("T-0")
            .unwrap()
            .unwrap()
            .task_type(),
        Some("bug")
    );
}

#[test]
fn a_status_keeps_its_kind_and_a_label_alone_changes_only_the_label() {
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "in_progress"}]),
        &json!([]),
        &json!({}),
    );
    let labeled = rename_term(
        &mut p,
        VocabList::Status,
        "in_progress",
        None,
        Some("Doing"),
    )
    .unwrap();
    assert_eq!((labeled.to.as_str(), labeled.tasks), ("in_progress", 1));
    let doing = meta(&p)["statuses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == "in_progress")
        .cloned()
        .unwrap();
    assert_eq!(
        doing,
        json!({"id": "in_progress", "label": "Doing", "kind": "active"})
    );
}

#[test]
fn the_default_priority_follows_its_entry() {
    let mut p = project_with(
        &json!([{"id": "T-1", "priority": "P2"}]),
        &json!([]),
        &json!({}),
    );
    rename_term(&mut p, VocabList::Priority, "P2", Some("normal"), None).unwrap();
    assert_eq!(meta(&p)["default_priority"], "normal");
    let mut q = project_with(&json!([]), &json!([]), &json!({}));
    rename_term(&mut q, VocabList::Priority, "P0", Some("urgent"), None).unwrap();
    assert_eq!(
        meta(&q).get("default_priority"),
        None,
        "not the default: left as it is"
    );
}

#[test]
fn the_projects_own_list_is_renamed_in_place() {
    let own = json!({"types": [
        {"id": "feat", "label": "Feature", "color": "blue"},
        {"id": "chore", "label": "Chore", "hint": "upkeep"}
    ]});
    let mut p = project_with(&json!([]), &json!([]), &own);
    rename_term(&mut p, VocabList::Type, "chore", Some("task"), None).unwrap();
    assert_eq!(
        meta(&p)["types"],
        json!([
            {"id": "feat", "label": "Feature", "color": "blue"},
            {"id": "task", "label": "Chore", "hint": "upkeep"}
        ])
    );
}

#[test]
fn an_unknown_entry_a_taken_id_an_empty_one_or_nothing_to_change_is_refused() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    let refused =
        |p: &mut crate::project::Project, from: &str, new: Option<&str>, label: Option<&str>| {
            rename_term(p, VocabList::Type, from, new, label)
                .unwrap_err()
                .to_string()
        };
    assert!(
        refused(&mut p, "nope", Some("x"), None)
            .starts_with("no type nope; the types: feature, bugfix")
    );
    assert_eq!(
        refused(&mut p, "feature", Some("bugfix"), None),
        "there is already a type bugfix"
    );
    assert_eq!(
        refused(&mut p, "feature", Some("  "), None),
        "the new ID is empty"
    );
    assert_eq!(
        refused(&mut p, "feature", Some("feature"), None),
        "nothing to change: give a new ID or --label for feature"
    );
    assert_eq!(meta(&p).get("types"), None, "nothing written");
}

#[test]
fn a_renamed_entry_keeps_its_other_keys_and_so_do_the_others() {
    let stored = json!([
        { "id": "todo", "label": "To Do", "kind": "todo", "color": "#999" },
        { "id": "doing", "label": "Doing", "kind": "active", "hint": "work" },
        "plain",
    ]);
    assert_eq!(
        renamed_in_place(Some(&stored), "doing", "wip", Some("WIP")),
        Some(json!([
            { "id": "todo", "label": "To Do", "kind": "todo", "color": "#999" },
            { "id": "wip", "label": "WIP", "kind": "active", "hint": "work" },
            "plain",
        ]))
    );
    assert_eq!(
        renamed_in_place(Some(&stored), "plain", "simple", None).unwrap()[2],
        json!("simple")
    );
    assert_eq!(
        renamed_in_place(Some(&stored), "plain", "simple", Some("Simple")).unwrap()[2],
        json!({ "id": "simple", "label": "Simple" })
    );
    assert_eq!(renamed_in_place(None, "doing", "wip", None), None);
    assert_eq!(renamed_in_place(Some(&stored), "gone", "wip", None), None);
    assert_eq!(
        renamed_in_place(Some(&Value::Null), "doing", "wip", None),
        None
    );
}
