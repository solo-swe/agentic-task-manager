//! A task's notes: each with when, its kind, its text and who wrote it; at most 500 characters; a block's answers in
//! one note, however long.

use serde_json::{Value, json};

use super::{MAX_NOTE, NoteKind, check_note};
use crate::{Actor, Instant, Task};

fn task(stored: Value) -> Task {
    Task::from_value(stored).expect("a task")
}

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

#[test]
fn notes_are_short_and_say_who_wrote_them() {
    let mut t = task(json!({"id": "T-1"}));
    let alice = Actor::named("alice");
    t.add_note(
        NoteKind::Outcome,
        "Shipped",
        Some(&alice),
        at("2026-01-01T00:00:00Z"),
    )
    .unwrap();
    t.add_note(NoteKind::Note, "x", None, at("2026-01-01T00:00:01Z"))
        .unwrap();
    // No one named: no `by`
    t.add_note(
        NoteKind::Note,
        "y",
        Some(&Actor::named("")),
        at("2026-01-01T00:00:02Z"),
    )
    .unwrap();
    assert_eq!(
        t.to_value()["notes"],
        json!([
            {"at": "2026-01-01T00:00:00Z", "kind": "outcome", "text": "Shipped", "by": "alice"},
            {"at": "2026-01-01T00:00:01Z", "kind": "note", "text": "x"},
            {"at": "2026-01-01T00:00:02Z", "kind": "note", "text": "y"}
        ])
    );
    // At the limit, kept; past it, refused and nothing written
    assert!(check_note(&"a".repeat(MAX_NOTE)).is_ok());
    let long = "a".repeat(MAX_NOTE + 1);
    let error = t
        .add_note(NoteKind::Note, &long, None, Instant::EPOCH)
        .unwrap_err();
    assert_eq!(error.code(), 2);
    assert!(
        error
            .to_string()
            .starts_with("a note is at most 500 characters (this one has 501)")
    );
    assert_eq!(t.to_value()["notes"].as_array().unwrap().len(), 3);
}

#[test]
fn a_note_on_notes_that_arent_a_list_starts_the_list() {
    let mut t = task(json!({"id": "T-1", "notes": "broken"}));
    t.add_note(NoteKind::Handoff, "Left", None, Instant::EPOCH)
        .unwrap();
    assert_eq!(
        t.to_value()["notes"],
        json!([{"at": "1970-01-01T00:00:00Z", "kind": "handoff", "text": "Left"}])
    );
}

#[test]
fn each_kind_is_stored_by_its_schema_name() {
    let names: Vec<&str> = [
        NoteKind::Handoff,
        NoteKind::Outcome,
        NoteKind::Review,
        NoteKind::Rejection,
        NoteKind::Failure,
        NoteKind::Answer,
        NoteKind::Note,
    ]
    .map(NoteKind::as_str)
    .to_vec();
    assert_eq!(
        names,
        [
            "handoff",
            "outcome",
            "review",
            "rejection",
            "failure",
            "answer",
            "note"
        ]
    );
}

#[test]
fn answers_pair_with_their_questions_in_one_note_however_long() {
    let answers = |questions: &[&str], answers: &[&str]| {
        let mut t = task(json!({"id": "T-1"}));
        let q: Vec<String> = questions.iter().map(|s| (*s).to_owned()).collect();
        let a: Vec<String> = answers.iter().map(|s| (*s).to_owned()).collect();
        t.add_answers(&q, &a, None, Instant::EPOCH);
        t.to_value()["notes"][0]["text"].clone()
    };
    assert_eq!(
        answers(&["Which?", "When?"], &["A"]),
        json!("Which? → A; When? → (no answer)")
    );
    assert_eq!(answers(&[], &["Just this"]), json!("Just this"));
    // Nothing asked or answered: no note
    assert_eq!(answers(&[], &[]), Value::Null);
    let long = "q".repeat(MAX_NOTE);
    let text = answers(&[&long, &long], &["a", "b"]);
    assert!(text.as_str().unwrap().chars().count() > MAX_NOTE);
}
