//! A task's notes: each with when, its kind, its text and who wrote it; at most 20,000 characters, as each question and
//! answer is; a block's answers in one note, however long.

use serde_json::{Value, json};

use super::{Answer, MAX_NOTE, Note, NoteKind, NoteText, Question};
use crate::{Actor, Instant, Task};

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn at(text: &str) -> Instant {
    Instant::parse(text).unwrap()
}

fn text(text: &str) -> NoteText {
    NoteText::try_from(text).unwrap()
}

#[test]
fn notes_say_who_wrote_them() {
    let mut t = task(json!({"id": "T-1"}));
    let alice = Actor::named("alice");
    t.add_note(
        NoteKind::Outcome,
        &text("Shipped"),
        Some(&alice),
        at("2026-01-01T00:00:00Z"),
    );
    t.add_note(NoteKind::Note, &text("x"), None, at("2026-01-01T00:00:01Z"));
    // No one named: no `by`
    t.add_note(
        NoteKind::Note,
        &text("y"),
        Some(&Actor::named("")),
        at("2026-01-01T00:00:02Z"),
    );
    assert_eq!(
        json!(t)["notes"],
        json!([
            {"at": "2026-01-01T00:00:00Z", "kind": "outcome", "text": "Shipped", "by": "alice"},
            {"at": "2026-01-01T00:00:01Z", "kind": "note", "text": "x"},
            {"at": "2026-01-01T00:00:02Z", "kind": "note", "text": "y"}
        ])
    );
    let first = t.notes().next().unwrap();
    assert_eq!(
        (first.at(), first.kind(), first.text(), first.by()),
        (
            Some(at("2026-01-01T00:00:00Z")),
            Some(NoteKind::Outcome),
            Some("Shipped"),
            Some("alice")
        )
    );
}

/// A note's text, a question and an answer: at the limit, kept; past it, refused with how long it is
#[test]
fn a_note_a_question_and_an_answer_are_at_most_20000_characters() {
    let at_limit = "é".repeat(MAX_NOTE);
    let past = "a".repeat(MAX_NOTE + 1);
    assert_eq!(
        NoteText::try_from(at_limit.as_str()).unwrap().as_str(),
        at_limit
    );
    assert_eq!(
        Question::try_from(at_limit.clone()).unwrap().to_string(),
        at_limit
    );
    assert_eq!(
        Answer::try_from(at_limit.as_str()).unwrap().as_str(),
        at_limit
    );
    assert_eq!(
        NoteText::try_from("").unwrap().as_str(),
        "",
        "an empty one is one"
    );
    for error in [
        NoteText::try_from(past.as_str()).unwrap_err(),
        Question::try_from(past.clone()).unwrap_err(),
        Answer::try_from(past.as_str()).unwrap_err(),
    ] {
        assert_eq!(error.code(), 2);
        assert!(
            error
                .to_string()
                .starts_with("a note is at most 20000 characters (this one has 20001)"),
            "{error}"
        );
    }
}

#[test]
fn a_question_is_written_and_read_as_its_text_and_a_long_one_isnt_one() {
    let question = Question::try_from("Which?").unwrap();
    assert_eq!(serde_json::to_value(&question).unwrap(), json!("Which?"));
    assert_eq!(
        serde_json::from_value::<Question>(json!("Which?")).unwrap(),
        question
    );
    assert!(serde_json::from_value::<Question>(json!("q".repeat(MAX_NOTE + 1))).is_err());
    assert!(serde_json::from_value::<Answer>(json!(3)).is_err());
}

#[test]
fn a_note_on_notes_that_arent_a_list_starts_the_list() {
    let mut t = task(json!({"id": "T-1", "notes": "broken"}));
    t.add_note(NoteKind::Handoff, &text("Left"), None, Instant::EPOCH);
    assert_eq!(
        json!(t)["notes"],
        json!([{"at": "1970-01-01T00:00:00Z", "kind": "handoff", "text": "Left"}])
    );
}

/// A note written elsewhere is read leniently and written back as it was: its unknown fields, a kind this atm doesn't
/// know, a field of the wrong type, a text longer than a note
#[test]
fn a_stored_note_is_written_back_as_it_was() {
    let long = "x".repeat(MAX_NOTE + 1);
    let stored = json!([
        {"kind": "verdict", "text": "ok", "at": "2026-01-01T00:00:00Z", "pinned": true},
        {"at": 5, "kind": "note", "text": long, "by": ["a"]}
    ]);
    let mut t = task(json!({"id": "T-1", "notes": stored}));
    let notes: Vec<&Note> = t.notes().collect();
    assert_eq!((notes[0].kind(), notes[0].text()), (None, Some("ok")));
    assert_eq!((notes[1].at(), notes[1].by()), (None, None));
    assert_eq!(notes[1].text(), Some(long.as_str()));
    assert_eq!(json!(t)["notes"], stored);
    t.add_note(NoteKind::Note, &text("more"), None, Instant::EPOCH);
    assert_eq!(json!(t)["notes"][0], stored[0], "kept as it was");
    assert_eq!(json!(t)["notes"][1], stored[1], "kept as it was");
}

/// A list's entry that isn't a note object is read as no note, and goes once a note is added
#[test]
fn an_entry_that_isnt_a_note_goes_once_the_notes_change() {
    let mut t = task(json!({"notes": ["junk", {"kind": "note", "text": "x"}]}));
    assert_eq!(t.notes().count(), 1);
    assert_eq!(json!(t)["notes"][0], json!("junk"), "until they change");
    t.add_note(NoteKind::Note, &text("y"), None, Instant::EPOCH);
    assert_eq!(
        json!(t)["notes"],
        json!([{"kind": "note", "text": "x"}, {"at": "1970-01-01T00:00:00Z", "kind": "note", "text": "y"}])
    );
}

#[test]
fn each_kind_is_stored_by_its_schema_name() {
    let kinds = [
        NoteKind::Handoff,
        NoteKind::Outcome,
        NoteKind::Review,
        NoteKind::Rejection,
        NoteKind::Failure,
        NoteKind::Answer,
        NoteKind::Note,
    ];
    let names: Vec<&str> = kinds.map(NoteKind::as_str).to_vec();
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
    for kind in kinds {
        assert_eq!(serde_json::to_value(kind).unwrap(), json!(kind.as_str()));
    }
}

#[test]
fn answers_pair_with_their_questions_in_one_note_however_long() {
    let answers = |questions: &[&str], answers: &[&str]| {
        let mut t = task(json!({"id": "T-1"}));
        let q: Vec<Question> = questions
            .iter()
            .map(|s| Question::try_from(*s).unwrap())
            .collect();
        let a: Vec<Answer> = answers
            .iter()
            .map(|s| Answer::try_from(*s).unwrap())
            .collect();
        t.add_answers(&q, &a, None, Instant::EPOCH);
        let note = json!(t)["notes"][0].clone();
        if !note.is_null() {
            assert_eq!(note["kind"], json!("answer"));
        }
        note["text"].clone()
    };
    assert_eq!(
        answers(&["Which?", "When?"], &["A"]),
        json!("Which? → A; When? → (no answer)")
    );
    assert_eq!(answers(&[], &["Just this"]), json!("Just this"));
    assert_eq!(answers(&["", "Q"], &["A", ""]), json!("A; Q → (no answer)"));
    // Neither a question nor an answer: an empty part
    assert_eq!(answers(&["", "Q"], &["", "B"]), json!("; Q → B"));
    // Nothing asked or answered: no note
    assert_eq!(answers(&[], &[]), Value::Null);
    let long = "q".repeat(MAX_NOTE);
    let text = answers(&[&long, &long], &["a", "b"]);
    assert!(text.as_str().unwrap().chars().count() > MAX_NOTE);
}
