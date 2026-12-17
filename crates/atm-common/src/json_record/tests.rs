//! A record read leniently and written back as its file had it: its fields' order, what it doesn't know, what was of
//! the wrong type, and what its reading defaulted.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Layout, lenient, lenient_elements, lenient_fields, lenient_rfc3339};
use crate::Instant;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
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
    #[serde(skip)]
    layout: Layout,
}

json_record!(Note, Serialize);

fn read(text: &str) -> Note {
    serde_json::from_str(text).unwrap()
}

fn written(note: &Note) -> String {
    serde_json::to_string(note).unwrap()
}

#[test]
fn a_file_reads_and_writes_back_byte_for_byte_whatever_its_order() {
    for text in [
        r#"{"id":"n1","text":"hi","by":"me","tags":["a"],"at":"2026-01-01T00:00:00Z"}"#,
        r#"{"at":"2026-01-01T00:00:00Z","tags":[],"by":null,"text":"hi","id":"n1"}"#,
        r#"{"id":"n1"}"#,
    ] {
        assert_eq!(written(&read(text)), text);
    }
}

#[test]
fn unknown_fields_are_kept_in_their_place() {
    let text = r#"{"pinned":true,"id":"n1","extra":{"x":1},"text":"hi"}"#;
    assert_eq!(written(&read(text)), text);
}

#[test]
fn a_field_of_the_wrong_type_reads_as_absent_and_is_written_back() {
    let text = r#"{"id":"n1","text":7,"by":["me"],"tags":"a","at":"yesterday"}"#;
    let note = read(text);
    assert_eq!(
        (&note.text, &note.by, &note.tags, note.at),
        (&None, &None, &Vec::<String>::new(), None)
    );
    assert_eq!(written(&note), text);
    assert_eq!(
        note.layout.unread_names().collect::<Vec<_>>(),
        ["text", "by", "tags", "at"]
    );
}

/// A list is read as the elements that are what they should be, and written back whole until it changes
#[test]
fn a_list_keeps_the_elements_that_are_what_they_should_be() {
    let text = r#"{"id":"n1","tags":["a",1,"b"]}"#;
    let mut note = read(text);
    assert_eq!(note.tags, ["a", "b"]);
    assert_eq!(written(&note), text);
    note.tags.push("c".into());
    assert_eq!(written(&note), r#"{"id":"n1","tags":["a","b","c"]}"#);
}

#[test]
fn a_field_set_over_a_wrong_one_is_written_in_its_place() {
    let mut note = read(r#"{"id":"n1","text":7,"by":3}"#);
    note.text = Some("hi".into());
    note.by = Some("me".into());
    assert_eq!(written(&note), r#"{"id":"n1","text":"hi","by":"me"}"#);
}

#[test]
fn a_field_unset_and_forgotten_is_gone_even_when_it_was_of_the_wrong_type() {
    let mut note = read(r#"{"id":"n1","text":7,"at":"2026-01-01T00:00:00Z"}"#);
    note.at = None;
    note.layout.forget("text");
    assert_eq!(written(&note), r#"{"id":"n1"}"#);
}

#[test]
fn a_field_gained_goes_after_those_the_file_had_in_the_order_declared() {
    let mut note = read(r#"{"text":"hi","id":"n1"}"#);
    note.at = Some(Instant::EPOCH);
    note.tags = vec!["a".into()];
    assert_eq!(
        written(&note),
        r#"{"text":"hi","id":"n1","tags":["a"],"at":"1970-01-01T00:00:00Z"}"#
    );
}

/// A record whose order is its history's places each field it sets: one it gains goes last, in the order set
#[test]
fn a_field_placed_goes_after_the_others_in_the_order_placed() {
    let mut note = read(r#"{"id":"n1"}"#);
    note.at = Some(Instant::EPOCH);
    note.layout.place("at");
    note.text = Some("hi".into());
    note.layout.place("text");
    note.layout.place("id");
    assert_eq!(
        written(&note),
        r#"{"id":"n1","at":"1970-01-01T00:00:00Z","text":"hi"}"#,
        "placed in the order set, the declared order notwithstanding; one it had keeps its place"
    );
}

#[test]
fn a_field_placed_after_another_moves_there() {
    let mut note = read(r#"{"text":"hi","id":"n1","by":"me"}"#);
    note.layout.place_after("by", "text");
    assert_eq!(written(&note), r#"{"text":"hi","by":"me","id":"n1"}"#);
    note.at = Some(Instant::EPOCH);
    note.layout.place_after("at", "nothing");
    assert_eq!(
        written(&note),
        r#"{"text":"hi","by":"me","id":"n1","at":"1970-01-01T00:00:00Z"}"#,
        "after a field it doesn't have: last"
    );
}

/// A field removed loses its place, as a field taken out of an object does: set again, it goes last
#[test]
fn a_field_removed_loses_its_place_and_its_stored_value() {
    let mut note = read(r#"{"text":7,"id":"n1","at":"2026-01-01T00:00:00Z"}"#);
    assert!(note.layout.remove("text"));
    assert!(!note.layout.remove("text"), "no longer had");
    assert!(!note.layout.remove("by"), "never had");
    assert_eq!(written(&note), r#"{"id":"n1","at":"2026-01-01T00:00:00Z"}"#);
    note.text = Some("hi".into());
    note.layout.place("text");
    assert_eq!(
        written(&note),
        r#"{"id":"n1","at":"2026-01-01T00:00:00Z","text":"hi"}"#
    );
}

#[test]
fn a_default_the_file_didnt_have_is_written_only_once_it_changes() {
    let mut note = read(r#"{"id":"n1"}"#);
    assert_eq!(written(&note), r#"{"id":"n1"}"#, "no by: null, no tags: []");
    note.by = Some("me".into());
    assert_eq!(written(&note), r#"{"id":"n1","by":"me"}"#);
}

#[test]
fn a_new_record_writes_every_field_it_has_in_the_order_declared() {
    let note = Note {
        id: "n1".into(),
        text: None,
        by: None,
        tags: Vec::new(),
        at: None,
        layout: Layout::default(),
    };
    assert_eq!(written(&note), r#"{"id":"n1","by":null,"tags":[]}"#);
}

/// A field the record writes as null when it has none is no default of the file's: a file without it reads and writes
/// back without it, one with it null with it
#[test]
fn a_null_the_record_writes_is_written_back_only_where_the_file_had_it() {
    for text in [r#"{"id":"n1"}"#, r#"{"id":"n1","by":null}"#] {
        assert_eq!(written(&read(text)), text);
    }
}

#[test]
fn a_record_without_what_identifies_it_or_not_an_object_is_none() {
    for text in [r#"{"text":"hi"}"#, r#"{"id":3}"#, "[]", r#""n1""#] {
        assert!(serde_json::from_str::<Note>(text).is_err(), "{text}");
    }
}

#[test]
fn records_are_the_same_whatever_order_their_files_had() {
    assert_eq!(
        read(r#"{"id":"n1","text":"hi"}"#),
        read(r#"{"text":"hi","id":"n1"}"#)
    );
    assert_ne!(read(r#"{"id":"n1","x":1}"#), read(r#"{"id":"n1","x":2}"#));
}

#[test]
fn a_record_is_read_from_and_gives_its_object_with_what_it_refused() {
    let stored = json!({"id": "n1", "x": 1, "text": 7});
    let note: Note = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(serde_json::to_value(&note).unwrap(), stored);
    assert_eq!(note.layout().refused("text"), Some(&json!(7)));
    assert_eq!(note.layout().refused("x"), Some(&json!(1)), "unknown");
    assert_eq!(note.layout().refused("id"), None, "read");
    assert_eq!(note.layout().refused("at"), None, "not there");
}

/// A field taken from another record keeps what that one kept: the file's value, written back while it reads as it did
#[test]
fn a_field_adopted_keeps_what_the_other_record_kept_of_it() {
    let theirs = read(r#"{"id":"b","by":5}"#);
    let mut mine = read(r#"{"id":"a"}"#);
    mine.layout.adopt(&theirs.layout, "by");
    assert_eq!(written(&mine), r#"{"id":"a","by":5}"#);
}

/// A record whose written form isn't an object can't be read or written
#[test]
fn a_record_written_as_anything_but_an_object_is_refused() {
    let object = json!({"id": "n1"}).as_object().unwrap().clone();
    let read = Layout::read_object(
        object,
        Note::deserialize,
        |_| Ok(Value::Null),
        |note: &mut Note| &mut note.layout,
    );
    assert_eq!(
        read.unwrap_err().to_string(),
        "a record is written as an object"
    );
    assert!(Layout::default().to_map(Ok(json!([1]))).is_err());
}

/// Each malformed field by its name and what it holds
fn malformed(note: &Note) -> Vec<(&'static str, String)> {
    super::held_by_name(&note.malformed_fields())
}

#[test]
fn a_records_known_fields_are_its_declarations_its_layout_left_out() {
    assert_eq!(
        super::field_names(Note::deserialize),
        ["id", "text", "by", "tags", "at"]
    );
}

#[test]
fn a_field_name_probe_reads_nothing_but_a_structs_field_names() {
    let names = std::rc::Rc::new(std::cell::Cell::new(&[][..]));
    assert!(String::deserialize(super::FieldNameProbe(std::rc::Rc::clone(&names))).is_err());
    assert_eq!(names.get(), Vec::<&str>::new());
}

#[test]
fn a_malformed_field_is_a_known_one_of_the_wrong_type_never_an_unknown_one() {
    let note = read(r#"{"x":1,"id":"n1","text":7,"by":"me","at":"soon","pinned":true}"#);
    assert_eq!(
        malformed(&note),
        [("text", "7".into()), ("at", "'soon'".into())]
    );
    assert!(
        read(r#"{"id":"n1","x":1}"#).malformed_fields().is_empty(),
        "unknown only"
    );
}

#[test]
fn a_lists_elements_left_out_are_each_malformed_the_list_of_the_wrong_type_whole() {
    assert_eq!(
        malformed(&read(r#"{"id":"n1","tags":["a",1,"b",{"c":2}]}"#)),
        [("tags", "1".into()), ("tags", r#"{"c":2}"#.into())]
    );
    assert_eq!(
        malformed(&read(r#"{"id":"n1","tags":"a"}"#)),
        [("tags", "'a'".into())]
    );
}

#[test]
fn a_null_is_no_malformed_field() {
    assert_eq!(
        malformed(&read(r#"{"id":"n1","text":null,"by":null}"#)),
        Vec::new()
    );
}

#[test]
fn a_malformed_text_is_given_as_text() {
    let fields = read(r#"{"id":"n1","at":"soon","text":7}"#).malformed_fields();
    let held: Vec<(&str, Option<&str>)> = fields
        .iter()
        .map(|field| (field.name(), field.held_text()))
        .collect();
    assert_eq!(held, [("at", Some("soon")), ("text", None)]);
}

#[test]
fn a_record_writes_a_field_its_file_had_or_it_was_given() {
    let writes = |note: &Note, name: &str| {
        note.layout
            .writes(Note::serialize(note, serde_json::value::Serializer), name)
    };
    // left out, and left to its default
    assert!(!writes(&read(r#"{"id":"n1"}"#), "text"));
    assert!(!writes(&read(r#"{"id":"n1"}"#), "tags"));
    // read, kept as the file had it, or given since
    assert!(writes(&read(r#"{"text":"own","id":"n1"}"#), "text"));
    assert!(writes(&read(r#"{"id":"n1","text":5}"#), "text"));
    assert!(writes(&read(r#"{"id":"n1","text":null}"#), "text"));
    let mut given = read(r#"{"id":"n1"}"#);
    given.text = Some("new".into());
    assert!(writes(&given, "text"));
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
