//! A record read leniently: a field of the wrong type reads as absent, its known fields are its declaration's.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    MalformedField, field_names, lenient, lenient_elements, lenient_fields, lenient_rfc3339,
};
use crate::Instant;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Note {
    id: String,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    text: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    by: Option<String>,
    #[serde(default, deserialize_with = "lenient_elements")]
    tags: Vec<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    at: Option<Instant>,
}

fn read(text: &str) -> Note {
    serde_json::from_str(text).unwrap()
}

#[test]
fn a_field_of_the_wrong_type_reads_as_absent() {
    let note = read(r#"{"id":"n1","text":7,"by":["me"],"tags":"a","at":"yesterday"}"#);
    assert_eq!(
        (&note.text, &note.by, &note.tags, note.at),
        (&None, &None, &Vec::<String>::new(), None)
    );
}

#[test]
fn a_list_keeps_the_elements_that_are_what_they_should_be() {
    assert_eq!(read(r#"{"id":"n1","tags":["a",1,"b"]}"#).tags, ["a", "b"]);
}

#[test]
fn a_record_without_what_identifies_it_is_none() {
    for text in [r#"{"text":"hi"}"#, r#"{"id":3}"#, r#""n1""#] {
        assert!(serde_json::from_str::<Note>(text).is_err(), "{text}");
    }
}

#[test]
fn a_records_known_fields_are_its_declarations() {
    assert_eq!(field_names::<Note>(), ["id", "text", "by", "tags", "at"]);
}

#[test]
fn a_field_name_probe_reads_nothing_but_a_structs_field_names() {
    let names = std::rc::Rc::new(std::cell::Cell::new(&[][..]));
    assert!(String::deserialize(super::FieldNameProbe(std::rc::Rc::clone(&names))).is_err());
    assert_eq!(names.get(), Vec::<&str>::new());
    assert!(field_names::<String>().is_empty(), "not a struct");
}

#[test]
fn a_malformed_field_gives_its_name_what_it_holds_and_its_text() {
    let field = MalformedField::new("at", "'soon'".into(), Some("soon".into()));
    assert_eq!(
        (field.name(), field.held(), field.held_text()),
        ("at", "'soon'", Some("soon"))
    );
    assert_eq!(
        MalformedField::new("text", "7".into(), None).held_text(),
        None
    );
}

#[derive(Debug, Deserialize)]
struct FieldList {
    #[serde(default, deserialize_with = "lenient_fields")]
    by: Option<Vec<(String, Option<u64>)>>,
}

#[test]
fn an_objects_fields_are_read_in_its_order_each_or_none() {
    let by = |value: Value| {
        serde_json::from_value::<FieldList>(json!({"by": value}))
            .unwrap()
            .by
    };
    assert_eq!(
        by(json!({"b": 1, "a": "x"})),
        Some(vec![("b".into(), Some(1)), ("a".into(), None)])
    );
    assert_eq!(by(json!([1])), None);
}

#[derive(Debug, Deserialize)]
struct Stamp {
    #[serde(default, deserialize_with = "lenient_rfc3339")]
    at: Option<Instant>,
}

#[test]
fn a_time_another_program_wrote_is_read_to_the_second_or_absent() {
    let at = |value: Value| {
        serde_json::from_value::<Stamp>(json!({"at": value}))
            .unwrap()
            .at
    };
    assert_eq!(
        at(json!("2026-01-01T00:00:00.5+00:00")),
        Instant::parse("2026-01-01T00:00:00Z")
    );
    assert_eq!(at(json!("soon")), None);
    assert_eq!(at(json!(1)), None);
}
