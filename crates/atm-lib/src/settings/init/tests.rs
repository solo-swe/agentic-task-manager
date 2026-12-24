//! `atm db init`: a new project's first data from the meta file (its key from its name, its format and next number),
//! an existing project's settings set and the keys no file may change refused, and its `meta.id`.

use atm_common::ProjectInfo;
use serde_json::{Map, Value, json};

use atm_db::MemoryStore;

use super::super::test_support::{fixed_status_ids, meta, project_with, without_data};
use super::{Readme, ensure_project_id, init_meta, setup_without_files, with_new_project_review};
use crate::runtime::MemoryRuntime;

// ATM-1119: the review mode a user chose for the projects they create, from their customization
#[test]
fn a_new_project_gets_the_review_mode_its_user_chose_while_reviews_is_on_else_none_written_out() {
    let given = settings(&json!({"project": "x"}));
    let customized = |text: &str| {
        MemoryRuntime::of(MemoryStore::without_data())
            .customized(text)
            .runtime()
    };
    let review = |text: &str, exists: bool, given: &ProjectInfo| {
        json!(with_new_project_review(&customized(text), exists, given))
            .get("review")
            .cloned()
    };
    let on = "features.reviews = true\nnew_project_review = blocker\n";
    // Chosen, Review on: the new project's
    assert_eq!(review(on, false, &given), Some(json!("blocker")));
    // Review off: none, written out (a project naming none is reviewed async), whatever was chosen
    let off = "features.reviews = false\nnew_project_review = blocker\n";
    assert_eq!(review(off, false, &given), Some(json!("none")));
    // A new user's: nothing kept, Review off
    assert_eq!(review("", false, &given), Some(json!("none")));
    // Chosen none
    let none = "features.reviews = true\nnew_project_review = none\n";
    assert_eq!(review(none, false, &given), Some(json!("none")));
    // Review on, none chosen (kept before there was a choice): async, as new projects were before
    let unchosen = "features.reviews = true\n";
    assert_eq!(review(unchosen, false, &given), Some(json!("async")));
    // The meta file's own mode is kept
    let own = settings(&json!({"project": "x", "review": "async"}));
    assert_eq!(review(on, false, &own), Some(json!("async")));
    // An existing project's mode isn't changed here
    assert_eq!(review(on, true, &given), None);
    // The rest of the meta as given
    assert_eq!(
        json!(with_new_project_review(&customized(on), false, &given))["project"],
        "x"
    );
}

/// The settings a meta file gives, read as `atm db init` reads them
fn settings(value: &Value) -> ProjectInfo {
    serde_json::from_value(value.clone()).expect("settings")
}

#[test]
fn a_new_project_starts_with_task_keys_from_its_name_and_the_keys_given() {
    let mut p = without_data();
    let created = init_meta(
        &mut p,
        &settings(&json!({"project": "My App", "description": "d", "id": "ignored"})),
    )
    .unwrap();
    assert_eq!(
        created,
        (true, vec!["description".into(), "project".into()])
    );
    let meta = meta(&p);
    assert_eq!(
        (
            &meta["project"],
            &meta["key"],
            &meta["format"],
            &meta["next_number"],
            &meta["created"]
        ),
        (
            &json!("My App"),
            &json!("MYAPP"),
            &json!(2),
            &json!(1),
            &json!("2026-05-01")
        )
    );
    assert_eq!(meta.get("id"), None, "an ID in the file isn't taken");
    assert!(p.store().exists());
}

#[test]
fn a_new_projects_key_given_is_kept_and_one_that_isnt_a_key_is_none_given() {
    let mut p = without_data();
    init_meta(&mut p, &settings(&json!({"project": "x", "key": "APP"}))).unwrap();
    assert_eq!(meta(&p)["key"], "APP");
    // One that isn't a key reads as none (ATM-1191): the project gets the key it would without one
    for bad in [json!("A"), json!("TOOLONG1"), json!(3), json!("A-B")] {
        let mut q = without_data();
        init_meta(&mut q, &settings(&json!({"project": "x", "key": bad}))).unwrap();
        assert_ne!(meta(&q)["key"], bad, "{bad}");
    }
}

#[test]
fn a_new_project_with_vocabularies_that_cant_work_writes_nothing() {
    let mut p = without_data();
    assert!(init_meta(&mut p, &settings(&json!({"project": "x", "types": []}))).is_err());
    assert!(!p.store().exists());
}

#[test]
fn an_existing_projects_settings_are_set_and_nothing_else() {
    let mut p = project_with(
        &json!([]),
        &json!([]),
        &json!({"project": "Old", "key": "OLD", "next_number": 5}),
    );
    let set = init_meta(
        &mut p,
        &settings(&json!({"project": "New", "review": "async", "key": "OLD"})),
    )
    .unwrap();
    assert_eq!(
        set,
        (false, vec!["project".into(), "review".into()]),
        "a key with its value now is left as it is"
    );
    assert_eq!(
        (&meta(&p)["project"], &meta(&p)["review"]),
        (&json!("New"), &json!("async"))
    );
    for (key, value, says) in [
        ("key", json!("NEW"), "atm project key set"),
        ("sprints", json!([]), "the atm sprint commands"),
        ("releases", json!([]), "the atm release commands"),
        ("next_number", json!(9), "atm keeps it itself"),
    ] {
        // A value it hasn't (for the key, a key it could be)
        let refused = init_meta(&mut p, &settings(&json!({"project": "Newer", key: value})))
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains(&format!("meta.{key}: {says}")),
            "{key}: {refused}"
        );
    }
    assert_eq!(meta(&p)["project"], "New", "a refusal writes nothing");
    // A setting atm doesn't know is none given (ATM-1191)
    assert_eq!(
        init_meta(&mut p, &settings(&json!({"project": "New", "whatever": 1}))).unwrap(),
        (false, vec!["project".into()])
    );
}

/// On a store that fixes a status's ID (the items store, ATM-1086): a file leaving one out is refused, naming it and
/// why, writing nothing; a new label renames it, a new status is added, and a file naming no statuses leaves them. A
/// store whose IDs may change takes a changed one
#[test]
fn a_status_id_left_out_is_refused_where_the_store_fixes_them() {
    let statuses = |list: Value| json!({"project": "x", "statuses": list});
    let held = json!([
        {"id": "todo", "label": "To do", "kind": "todo"},
        {"id": "doing", "label": "Doing", "kind": "active"},
        {"id": "done", "label": "Done", "kind": "done"}
    ]);
    let mut p = fixed_status_ids(&statuses(held.clone()));
    let renamed_id = json!([
        {"id": "todo", "label": "To do", "kind": "todo"},
        {"id": "in_progress", "label": "Doing", "kind": "active"},
        {"id": "done", "label": "Done", "kind": "done"}
    ]);
    let refused = init_meta(&mut p, &settings(&statuses(renamed_id.clone())))
        .unwrap_err()
        .to_string();
    assert!(
        refused.contains("meta.statuses leaves out doing: each task holds it"),
        "{refused}"
    );
    assert_eq!(meta(&p)["statuses"], held, "nothing written");
    let relabeled = json!([
        {"id": "todo", "label": "Backlog", "kind": "todo"},
        {"id": "doing", "label": "Doing", "kind": "active"},
        {"id": "review", "label": "Review", "kind": "review"},
        {"id": "done", "label": "Done", "kind": "done"}
    ]);
    init_meta(&mut p, &settings(&statuses(relabeled.clone()))).unwrap();
    assert_eq!(meta(&p)["statuses"], relabeled);
    init_meta(&mut p, &settings(&json!({"project": "y"}))).unwrap();
    assert_eq!(
        meta(&p)["statuses"],
        relabeled,
        "none named: left as they are"
    );
    let mut files = project_with(&json!([]), &json!([]), &statuses(held));
    init_meta(&mut files, &settings(&statuses(renamed_id.clone()))).unwrap();
    assert_eq!(meta(&files)["statuses"], renamed_id);
}

/// A store without task files (the sidedb store, ADR-017) has nothing set up in git, whether the project is in git or
/// not; a project without a folder has no README to write or plan
#[test]
fn a_store_without_task_files_sets_nothing_up_in_git() {
    let store = || MemoryStore::new(Vec::new(), Vec::new(), &Map::new()).unwrap();
    let in_git = MemoryRuntime::of(store())
        .with_vcs("p1", atm_vcs::fake::FakeRepository::default().handle())
        .open("p1");
    let outside = MemoryRuntime::of(store()).open("p1");
    for (project, git) in [(&in_git, true), (&outside, false)] {
        for readme in [Readme::Planned, Readme::Written] {
            let setup = setup_without_files(project, readme).unwrap();
            assert_eq!(
                (
                    setup.git,
                    setup.driver_registered,
                    setup.gitattributes_added,
                    setup.readme,
                    setup.rewrite_hook.is_none()
                ),
                (git, false, false, None, true),
                "{readme:?}"
            );
        }
    }
}

#[test]
fn a_project_is_given_an_id_once_and_one_without_data_none() {
    let mut p = project_with(&json!([]), &json!([]), &json!({}));
    let id = ensure_project_id(&mut p).unwrap().unwrap();
    assert_eq!(id.as_str().len(), 8);
    assert!(id.as_str().chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(meta(&p)["id"], json!(id));
    assert_eq!(ensure_project_id(&mut p).unwrap(), None, "it has one");
    assert_eq!(ensure_project_id(&mut without_data()).unwrap(), None);
    let mut empty_id = project_with(&json!([]), &json!([]), &json!({"id": ""}));
    assert!(
        ensure_project_id(&mut empty_id).unwrap().is_some(),
        "an empty ID is none"
    );
}
