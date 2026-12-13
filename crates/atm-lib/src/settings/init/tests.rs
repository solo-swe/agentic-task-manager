//! `atm db init`: a new project's first data from the meta file (its key from its name, its format and next number),
//! an existing project's settings set and the keys no file may change refused, and its `meta.id`.

use serde_json::{Map, Value, json};

use super::super::test_support::{meta, project_with, without_data};
use super::{ensure_project_id, init_meta};

fn map(value: &Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

#[test]
fn a_new_project_starts_with_task_keys_from_its_name_and_the_keys_given() {
    let mut p = without_data();
    let created = init_meta(
        &mut p,
        &map(&json!({"project": "My App", "description": "d", "id": "ignored"})),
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
fn a_new_projects_key_given_is_kept_and_one_that_isnt_a_key_refused() {
    let mut p = without_data();
    init_meta(&mut p, &map(&json!({"project": "x", "key": "APP"}))).unwrap();
    assert_eq!(meta(&p)["key"], "APP");
    let mut q = without_data();
    for bad in [json!("A"), json!("TOOLONG1"), json!(3), json!("A-B")] {
        assert!(
            init_meta(&mut q, &map(&json!({"key": bad})))
                .unwrap_err()
                .to_string()
                .contains("isn't a project key"),
            "{bad}"
        );
    }
    assert!(!q.store().exists(), "nothing written");
}

#[test]
fn a_new_project_with_vocabularies_that_cant_work_writes_nothing() {
    let mut p = without_data();
    assert!(init_meta(&mut p, &map(&json!({"project": "x", "types": []}))).is_err());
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
        &map(&json!({"project": "New", "review": "async", "key": "OLD"})),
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
    for (key, says) in [
        ("key", "atm project key set"),
        ("sprints", "the atm sprint commands"),
        ("releases", "the atm release commands"),
        ("next_number", "atm keeps it itself"),
        ("whatever", "it isn't a project setting atm knows"),
    ] {
        // A value it hasn't (for the key, a key it could be)
        let refused = init_meta(&mut p, &map(&json!({"project": "Newer", key: "NEW"})))
            .unwrap_err()
            .to_string();
        assert!(
            refused.contains(&format!("meta.{key}: {says}")),
            "{key}: {refused}"
        );
    }
    assert_eq!(meta(&p)["project"], "New", "a refusal writes nothing");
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
