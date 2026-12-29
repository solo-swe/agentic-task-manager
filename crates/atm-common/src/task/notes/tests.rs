use serde_json::{Value, json};

use super::{Answer, MAX_NOTE, Note, NoteId, NoteKind, NoteText, Question};
use crate::{Actor, Instant, Task};

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn id_of(kind: NoteKind, text: &str, by: Option<&str>, at_time: &str) -> String {
    NoteId::of(kind, text, by, at(at_time)).as_str().to_string()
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
    t.add_note(
        NoteKind::Note,
        &text("y"),
        Some(&Actor::named("")),
        at("2026-01-01T00:00:02Z"),
    );
    let shipped = id_of(
        NoteKind::Outcome,
        "Shipped",
        Some("alice"),
        "2026-01-01T00:00:00Z",
    );
    let x = id_of(NoteKind::Note, "x", None, "2026-01-01T00:00:01Z");
    let y = id_of(NoteKind::Note, "y", None, "2026-01-01T00:00:02Z");
    assert_eq!(
        json!(t)["notes"],
        json!([
            {"id": shipped, "at": "2026-01-01T00:00:00Z", "kind": "outcome", "text": "Shipped", "by": "alice"},
            {"id": x, "at": "2026-01-01T00:00:01Z", "kind": "note", "text": "x"},
            {"id": y, "at": "2026-01-01T00:00:02Z", "kind": "note", "text": "y"}
        ])
    );
    let first = t.notes().next().unwrap();
    assert_eq!(first.id().map(NoteId::as_str), Some(shipped.as_str()));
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
    let left = id_of(NoteKind::Handoff, "Left", None, "1970-01-01T00:00:00Z");
    assert_eq!(
        json!(t)["notes"],
        json!([{"id": left, "at": "1970-01-01T00:00:00Z", "kind": "handoff", "text": "Left"}])
    );
}

#[test]
fn a_stored_note_is_read_leniently() {
    let long = "x".repeat(MAX_NOTE + 1);
    let stored = json!([
        {"kind": "verdict", "text": "ok", "at": "2026-01-01T00:00:00Z", "pinned": true},
        {"at": 5, "kind": "note", "text": long, "by": ["a"]}
    ]);
    let t = task(json!({"id": "T-1", "notes": stored}));
    let notes: Vec<&Note> = t.notes().collect();
    assert_eq!((notes[0].kind(), notes[0].text()), (None, Some("ok")));
    assert_eq!((notes[1].at(), notes[1].by()), (None, None));
    assert_eq!(notes[1].text(), Some(long.as_str()));
    assert_eq!(
        json!(t)["notes"],
        json!([
            {"at": "2026-01-01T00:00:00Z", "text": "ok"},
            {"kind": "note", "text": long}
        ])
    );
}

#[test]
fn an_entry_that_isnt_a_note_is_none() {
    let mut t = task(json!({"notes": ["junk", {"kind": "note", "text": "x"}]}));
    assert_eq!(t.notes().count(), 1);
    t.add_note(NoteKind::Note, &text("y"), None, Instant::EPOCH);
    let y = id_of(NoteKind::Note, "y", None, "1970-01-01T00:00:00Z");
    assert_eq!(
        json!(t)["notes"],
        json!([{"kind": "note", "text": "x"}, {"id": y, "at": "1970-01-01T00:00:00Z", "kind": "note", "text": "y"}])
    );
}

#[test]
fn a_notes_id_is_a_uuid_v7_of_its_time_and_differs_with_what_it_says_by_whom_and_of_which_kind() {
    let first = NoteId::of(
        NoteKind::Note,
        "x",
        Some("alice"),
        at("2026-01-01T00:00:00Z"),
    );
    let parsed = uuid::Uuid::parse_str(first.as_str()).unwrap();
    assert_eq!(parsed.get_version_num(), 7);
    let (seconds, _) = parsed.get_timestamp().unwrap().to_unix();
    assert_eq!(
        i64::try_from(seconds).unwrap(),
        at("2026-01-01T00:00:00Z").unix_seconds()
    );
    let others = [
        NoteId::of(
            NoteKind::Outcome,
            "x",
            Some("alice"),
            at("2026-01-01T00:00:00Z"),
        ),
        NoteId::of(
            NoteKind::Note,
            "y",
            Some("alice"),
            at("2026-01-01T00:00:00Z"),
        ),
        NoteId::of(NoteKind::Note, "x", Some("bob"), at("2026-01-01T00:00:00Z")),
        NoteId::of(NoteKind::Note, "x", None, at("2026-01-01T00:00:00Z")),
        NoteId::of(
            NoteKind::Note,
            "x",
            Some("alice"),
            at("2026-01-01T00:00:01Z"),
        ),
    ];
    for other in &others {
        assert_ne!(other, &first);
    }
    assert_eq!(
        NoteId::of(
            NoteKind::Note,
            "x",
            Some("alice"),
            at("2026-01-01T00:00:00Z")
        ),
        first,
        "the same note has the same id"
    );
    assert_eq!(
        NoteId::of(NoteKind::Note, "x", None, Instant::from_unix_millis(-5)),
        NoteId::of(NoteKind::Note, "x", None, Instant::EPOCH),
        "a time before 1970 counts from it"
    );
}

#[test]
fn the_same_note_added_again_is_kept_once_and_another_is_added() {
    let mut t = task(json!({"id": "T-1"}));
    let alice = Actor::named("alice");
    let when = at("2026-01-01T00:00:00Z");
    t.add_note(NoteKind::Note, &text("x"), Some(&alice), when);
    t.add_note(NoteKind::Note, &text("x"), Some(&alice), when);
    t.add_answers(
        &[Question::try_from("Q").unwrap()],
        &[Answer::try_from("A").unwrap()],
        None,
        when,
    );
    t.add_answers(
        &[Question::try_from("Q").unwrap()],
        &[Answer::try_from("A").unwrap()],
        None,
        when,
    );
    t.add_note(
        NoteKind::Note,
        &text("x"),
        Some(&alice),
        at("2026-01-01T00:00:01Z"),
    );
    let texts: Vec<_> = t.notes().map(|n| (n.text(), n.at())).collect();
    assert_eq!(
        texts,
        [
            (Some("x"), Some(when)),
            (Some("Q → A"), Some(when)),
            (Some("x"), Some(at("2026-01-01T00:00:01Z")))
        ]
    );
}

#[test]
fn notes_without_ids_are_never_taken_for_the_same_note() {
    let stored = json!({"kind": "note", "text": "x", "at": "2026-01-01T00:00:00Z"});
    let mut t = task(json!({"id": "T-1", "notes": [stored, stored]}));
    assert_eq!(t.notes().map(Note::id).collect::<Vec<_>>(), [None, None]);
    t.add_note(NoteKind::Note, &text("x"), None, at("2026-01-01T00:00:00Z"));
    assert_eq!(t.notes().count(), 3);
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
    assert_eq!(answers(&["", "Q"], &["", "B"]), json!("; Q → B"));
    assert_eq!(answers(&[], &[]), Value::Null);
    let long = "q".repeat(MAX_NOTE);
    let text = answers(&[&long, &long], &["a", "b"]);
    assert!(text.as_str().unwrap().chars().count() > MAX_NOTE);
}
