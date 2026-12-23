//! A vocabulary entry renamed (T-500): the tasks of both files follow, the default priority too, the project's own
//! list renamed in place and the defaults written when it has none, and what is refused.

use serde_json::json;

use super::super::test_support::{meta, project_with};
use super::{RenamedTerm, TermId, VocabList, rename_term};
use crate::project::Project;

fn term(list: VocabList, id: &str) -> TermId {
    TermId::parse(list, id).unwrap()
}

/// `from` of `list` renamed `new` (none: kept) and labeled `label`, as [`rename_term`] does it.
fn rename(
    p: &mut Project,
    list: VocabList,
    (from, new): (&str, Option<&str>),
    label: Option<&str>,
) -> atm_common::Result<RenamedTerm> {
    let new = new.map(|n| term(list, n));
    rename_term(p, &term(list, from), new.as_ref(), label)
}

fn tid(id: &str) -> atm_common::TaskId {
    atm_common::TaskId::parse(id).unwrap()
}

#[test]
fn a_type_renamed_is_followed_by_the_tasks_of_both_files_and_the_defaults_are_written() {
    let mut p = project_with(
        &json!([{"id": "T-1", "type": "bugfix"}, {"id": "T-2", "type": "feature"}]),
        &json!([{"id": "T-0", "type": "bugfix"}]),
        &json!({}),
    );
    let renamed = rename(
        &mut p,
        VocabList::Type,
        ("bugfix", Some("bug")),
        Some("Bug"),
    )
    .unwrap();
    assert_eq!(
        renamed,
        RenamedTerm {
            from: term(VocabList::Type, "bugfix"),
            to: term(VocabList::Type, "bug"),
            label: "Bug".into(),
            tasks: 1,
            archived: 1,
        }
    );
    let types = meta(&p)["types"].as_array().unwrap().clone();
    assert!(types.contains(&json!({"id": "bug", "label": "Bug"})));
    let stored = |task: Option<&atm_common::Task>| task.unwrap().task_type().cloned();
    assert_eq!(
        stored(p.store().get_task(&tid("T-1")).unwrap()).unwrap(),
        "bug"
    );
    assert_eq!(
        stored(p.store().get_archived_task(&tid("T-0")).unwrap()).unwrap(),
        "bug"
    );
}

#[test]
fn a_status_keeps_its_kind_and_a_label_alone_changes_only_the_label() {
    let mut p = project_with(
        &json!([{"id": "T-1", "status": "in_progress"}]),
        &json!([]),
        &json!({}),
    );
    let labeled = rename(
        &mut p,
        VocabList::Status,
        ("in_progress", None),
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
    rename(&mut p, VocabList::Priority, ("P2", Some("normal")), None).unwrap();
    assert_eq!(meta(&p)["default_priority"], "normal");
    let mut q = project_with(&json!([]), &json!([]), &json!({}));
    rename(&mut q, VocabList::Priority, ("P0", Some("urgent")), None).unwrap();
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
    rename(&mut p, VocabList::Type, ("chore", Some("task")), None).unwrap();
    assert_eq!(
        meta(&p)["types"],
        json!([
            {"id": "feat", "label": "Feature"},
            {"id": "task", "label": "Chore"}
        ]),
        "in its place, with what atm knows of each entry"
    );
}

#[test]
fn an_unknown_entry_a_taken_id_another_vocabularys_or_nothing_to_change_is_refused() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    let refused = |p: &mut Project, from: &str, new: Option<&str>| {
        rename(p, VocabList::Type, (from, new), None)
            .unwrap_err()
            .to_string()
    };
    assert!(
        refused(&mut p, "nope", Some("x")).starts_with("no type nope; the types: feature, bugfix")
    );
    assert_eq!(
        refused(&mut p, "feature", Some("bugfix")),
        "there is already a type bugfix"
    );
    assert_eq!(
        refused(&mut p, "feature", Some("feature")),
        "nothing to change: give a new ID or --label for feature"
    );
    let priority = term(VocabList::Priority, "P1");
    assert_eq!(
        rename_term(
            &mut p,
            &term(VocabList::Type, "feature"),
            Some(&priority),
            None
        )
        .unwrap_err()
        .to_string(),
        "P1 is no type for feature",
        "a new ID of another vocabulary"
    );
    assert_eq!(meta(&p).get("types"), None, "nothing written");
}

/// A field renamed to another vocabulary's term changes no task (`rename_term` refuses it first)
#[test]
fn a_task_field_is_renamed_only_within_its_vocabulary() {
    let task: atm_common::Task = serde_json::from_value(
        json!({"id": "T-1", "name": "a", "type": "feature", "status": "todo"}),
    )
    .unwrap();
    let mut list = vec![task];
    let (status, kind) = (
        term(VocabList::Status, "todo"),
        term(VocabList::Type, "bug"),
    );
    assert_eq!(super::rename_field(&mut list, &status, &kind), 0);
    assert_eq!(
        list[0].status().map(ToString::to_string).as_deref(),
        Some("todo")
    );
}
