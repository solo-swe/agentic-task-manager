//! A task file's document read as stored: its format, its vocabularies, a status's kind and a value as text.

use atm_common::ids::{KEYS_FORMAT, LEGACY_FORMAT};
use atm_common::{Kind, Vocabulary};
use serde_json::json;

use super::{as_text, file_format, kind_of, vocabulary_of};

#[test]
fn the_format_is_meta_format_or_1_without_one() {
    assert_eq!(file_format(&json!({"tasks": []})), Some(LEGACY_FORMAT));
    assert_eq!(
        file_format(&json!({"meta": {"format": 2}})),
        Some(KEYS_FORMAT)
    );
    for bad in [json!(0), json!("2"), json!(1.5), json!(-1)] {
        assert_eq!(
            file_format(&json!({"meta": {"format": bad}})),
            None,
            "{bad}"
        );
    }
}

#[test]
fn a_document_without_a_meta_object_has_the_defaults() {
    for document in [json!({"meta": 3}), json!({}), json!([])] {
        assert_eq!(
            vocabulary_of(&document).unwrap(),
            Vocabulary::default(),
            "{document}"
        );
    }
    assert_eq!(
        vocabulary_of(&json!({"meta": {"review": "x"}}))
            .unwrap_err()
            .to_string(),
        "meta.review must be one of blocker, async, batch, none",
        "a document's settings are checked"
    );
    assert_eq!(
        vocabulary_of(&json!({"meta": {"sprints": [{"id": "s1;x"}]}, "tasks": []}))
            .unwrap_err()
            .to_string(),
        "meta.sprints: 's1;x' is not a sprint name: ';' not allowed (letters, digits, spaces and ._-&,:()/+#)",
        "named as the file has it"
    );
}

#[test]
fn a_stored_status_has_its_kind_and_anything_else_none() {
    let vocab = Vocabulary::default();
    assert_eq!(kind_of(&vocab, Some(&json!("done"))), Some(Kind::Done));
    for none in [
        json!("made_up"),
        json!("not an ID"),
        json!(3),
        json!(null),
        json!(""),
    ] {
        assert_eq!(kind_of(&vocab, Some(&none)), None, "{none}");
    }
    assert_eq!(kind_of(&vocab, None), None);
}

#[test]
fn a_text_is_itself_and_anything_else_its_json() {
    for (value, text) in [
        (json!("a b"), "a b"),
        (json!(""), ""),
        (json!(7), "7"),
        (json!(2.5), "2.5"),
        (json!(null), "null"),
        (json!(true), "true"),
        (json!(["a", 1]), r#"["a",1]"#),
    ] {
        assert_eq!(as_text(&value), text, "{value}");
    }
}
