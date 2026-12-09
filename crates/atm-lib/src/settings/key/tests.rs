//! The project's short name changed (ADR-007 §6): the old one kept in its history in a keys file, a key going back
//! leaving the history, a legacy file only recording it, and what isn't a key or is the same refused.

use serde_json::json;

use super::super::test_support::{meta, project_with};
use super::{KeySet, set_project_key};

fn keyed(meta_fields: &serde_json::Value) -> crate::project::Project {
    let mut meta = json!({"format": 2, "next_number": 1});
    for (k, v) in meta_fields.as_object().unwrap() {
        meta[k] = v.clone();
    }
    project_with(&json!([]), &json!([]), &meta)
}

#[test]
fn in_a_keys_file_the_old_key_is_kept_in_its_history() {
    let mut p = keyed(&json!({"key": "OLD"}));
    assert_eq!(
        set_project_key(&mut p, " NEW ").unwrap(),
        KeySet {
            from: Some("OLD".into()),
            to: "NEW".into(),
            history: vec!["OLD".into()],
        }
    );
    assert_eq!(
        (&meta(&p)["key"], &meta(&p)["key_history"]),
        (&json!("NEW"), &json!(["OLD"]))
    );
    // Another: both kept, oldest first
    set_project_key(&mut p, "THIRD").unwrap();
    assert_eq!(meta(&p)["key_history"], json!(["OLD", "NEW"]));
}

#[test]
fn a_key_going_back_to_one_in_the_history_leaves_it() {
    // In any case: OLD leaves the history as it becomes the key again, NEW joins it
    let mut p = keyed(&json!({"key": "NEW", "key_history": ["OLD"]}));
    let back = set_project_key(&mut p, "old").unwrap();
    assert_eq!(back.history, ["NEW"]);
    assert_eq!(
        (&meta(&p)["key"], &meta(&p)["key_history"]),
        (&json!("old"), &json!(["NEW"]))
    );
}

#[test]
fn a_history_left_empty_is_removed() {
    // A legacy file going back to the one key its history held: nothing left to keep
    let mut p = project_with(
        &json!([]),
        &json!([]),
        &json!({"key": "NEW", "key_history": ["OLD"]}),
    );
    set_project_key(&mut p, "OLD").unwrap();
    assert_eq!(meta(&p).get("key_history"), None);
}

#[test]
fn a_legacy_file_or_one_without_a_key_only_records_it() {
    let mut legacy = project_with(&json!([]), &json!([]), &json!({"key": "OLD"}));
    let set = set_project_key(&mut legacy, "NEW").unwrap();
    assert_eq!((set.from.as_deref(), set.history.len()), (Some("OLD"), 0));
    assert_eq!(meta(&legacy).get("key_history"), None);
    let mut none = keyed(&json!({}));
    assert_eq!(set_project_key(&mut none, "ATM").unwrap().from, None);
}

#[test]
fn a_key_that_isnt_one_or_is_the_same_is_refused() {
    let mut p = keyed(&json!({"key": "ATM"}));
    for bad in ["A", "TOOLONG1", "A-B", ""] {
        assert!(
            set_project_key(&mut p, bad)
                .unwrap_err()
                .to_string()
                .contains("isn't a project key"),
            "{bad}"
        );
    }
    assert_eq!(
        set_project_key(&mut p, "ATM").unwrap_err().to_string(),
        "the project's key is ATM already"
    );
}
