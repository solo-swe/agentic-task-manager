use super::*;
use serde_json::{Value, json};

const A: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8091";
const B: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8092";
const C: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8093";
const OLD: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8094";

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task")
}

fn record_from(v: Value) -> ProjectRecord {
    serde_json::from_value(v).expect("a record")
}

fn resolve_in<'a>(
    record: &'a ProjectRecord,
    archive: &'a [Task],
    reference: &str,
) -> Result<TaskMatch<'a>> {
    resolve(record.info(), record.tasks(), archive, reference)
}

fn project() -> (ProjectRecord, Vec<Task>) {
    let record = record_from(json!({
        "meta": {"format": 2, "key": "ATM", "key_history": ["T"], "next_number": 542},
        "tasks": [
            {"id": A, "number": 527, "aliases": ["T-P1-03"]},
            {"id": B, "number": 538},
            {"id": C, "number": 541, "aliases": ["ATM-538"]}
        ]
    }));
    let archive = vec![task(json!({"id": OLD, "number": 12}))];
    (record, archive)
}

fn found(reference: &str) -> (String, bool, MatchKind) {
    let (record, archive) = project();
    let f = resolve_in(&record, &archive, reference).unwrap();
    (f.task.id().unwrap().to_string(), f.archived, f.via)
}

fn not_found(reference: &str) -> String {
    let (record, archive) = project();
    let e = resolve_in(&record, &archive, reference).unwrap_err();
    assert!(matches!(e, Error::NotFound(_)), "{e:?}");
    e.to_string()
}

#[test]
fn an_inbox_task_is_keyed_and_found_with_its_infix() {
    let record = record_from(json!({
        "meta": {"format": 2, "key": "ATM", "key_history": ["T"], "collection": "inbox"},
        "tasks": [{"id": A, "number": 5}]
    }));
    assert_eq!(
        key_of(record.info(), &record.tasks()[0])
            .unwrap()
            .to_string(),
        "ATM-IN-5"
    );
    let via = |reference: &str| {
        resolve_in(&record, &[] as &[Task], reference)
            .map(|f| f.via)
            .map_err(|e| e.to_string())
    };
    assert_eq!(via("ATM-IN-5"), Ok(MatchKind::Key));
    assert_eq!(via("atm-in-5"), Ok(MatchKind::Key));
    assert_eq!(via("IN-5"), Ok(MatchKind::Key));
    assert_eq!(via("T-IN-5"), Ok(MatchKind::EarlierPrefix));
    assert_eq!(
        via("ATM-5"),
        Err("no task 'ATM-5': ATM isn't this project's key (ATM-IN) nor one it had".into())
    );
    assert_eq!(
        via("ATM-IN-9"),
        Err("no task 'ATM-IN-9' in this project".into())
    );
}

#[test]
fn a_key_any_case_an_earlier_prefix_an_alias_or_the_uuid_finds_its_task() {
    assert_eq!(found("ATM-527"), (A.into(), false, MatchKind::Key));
    assert_eq!(found("atm-527"), (A.into(), false, MatchKind::Key));
    assert_eq!(found(" ATM-527 "), (A.into(), false, MatchKind::Key));
    assert_eq!(found("T-527"), (A.into(), false, MatchKind::EarlierPrefix));
    assert_eq!(found("T-P1-03"), (A.into(), false, MatchKind::Alias));
    assert_eq!(found(A), (A.into(), false, MatchKind::Uuid));
}

#[test]
fn keys_read_plain_and_an_old_draft_mark_still_finds_its_task() {
    for task in [
        json!({"id": A, "key": "ATM-527"}),
        json!({"id": A, "key": "ATM-527", "key_final": false}),
        json!({"id": A, "key": "ATM-527", "key_final": true}),
    ] {
        assert_eq!(label_of(&self::task(task.clone())), "ATM-527", "{task}");
    }
    assert_eq!(label_of(&self::task(json!({"id": "T-1"}))), "T-1");
    assert_eq!(
        label_of(&self::task(json!({"id": 5}))),
        "None",
        "an ID that isn't text"
    );
    assert_eq!(found("~ATM-527"), (A.into(), false, MatchKind::Key));
    assert_eq!(found(" ~atm-527 "), (A.into(), false, MatchKind::Key));
    assert_eq!(found("~T-527"), (A.into(), false, MatchKind::EarlierPrefix));
    assert_eq!(without_draft_mark("~"), "~");
    assert!(not_found("~").starts_with("no task '~'"));
}

#[test]
fn the_archive_too() {
    assert_eq!(found("ATM-12"), (OLD.into(), true, MatchKind::Key));
    assert_eq!(found("T-12"), (OLD.into(), true, MatchKind::EarlierPrefix));
    assert_eq!(found(OLD), (OLD.into(), true, MatchKind::Uuid));
}

#[test]
fn a_current_key_wins_over_an_alias_that_moved_off_it() {
    assert_eq!(found("ATM-538"), (B.into(), false, MatchKind::Key));
    assert_eq!(found("ATM-541"), (C.into(), false, MatchKind::Key));
    let (mut record, archive) = project();
    record.tasks_mut().remove(1);
    let f = resolve_in(&record, &archive, "ATM-538").unwrap();
    assert_eq!(
        (f.task.id().unwrap().as_str(), f.via),
        (C, MatchKind::Alias)
    );
}

#[test]
fn the_tasks_holding_a_reference_as_an_alias() {
    let (record, mut archive) = project();
    archive.push(task(
        json!({"id": OLD, "number": 3, "aliases": ["ATM-538"]}),
    ));
    let holders = |reference: &str| -> Vec<String> {
        alias_holders(record.tasks(), &archive, reference)
            .iter()
            .map(|t| t.id().unwrap().to_string())
            .collect()
    };
    for reference in ["ATM-538", "atm-538", "~ATM-538"] {
        assert_eq!(holders(reference), [C, OLD], "{reference}");
    }
    assert_eq!(holders("T-P1-03"), [A]);
    for none in ["ATM-527", "ATM-999", "", B] {
        assert!(holders(none).is_empty(), "{none}");
    }
}

#[test]
fn what_finds_nothing_says_why() {
    assert_eq!(not_found("ATM-999"), "no task 'ATM-999' in this project");
    assert_eq!(
        not_found("LFB-5"),
        "no task 'LFB-5': LFB isn't this project's key (ATM) nor one it had"
    );
    assert_eq!(
        not_found("nonsense"),
        "no task 'nonsense': give its key (ATM-527), or its UUID"
    );
    assert_eq!(
        not_found("0193a5b2-7c1d-7e2f-8a3b-000000000000"),
        "no task with the UUID 0193a5b2-7c1d-7e2f-8a3b-000000000000"
    );
}

#[test]
fn two_tasks_with_one_number_are_named_not_guessed() {
    let (mut record, archive) = project();
    record.tasks_mut()[1].set_number(527);
    let e = resolve_in(&record, &archive, "ATM-527").unwrap_err();
    assert!(!matches!(e, Error::NotFound(_)));
    assert_eq!(
        e.to_string(),
        format!("'ATM-527' names 2 tasks ({A}, {B}): use one's UUID, and run atm doctor")
    );
}

#[test]
fn two_tasks_one_reference_finds_are_named_by_each_way_of_finding() {
    let record = record_from(json!({
        "meta": {"format": 2, "key": "ATM", "key_history": ["T"], "next_number": 9},
        "tasks": [
            {"id": A, "number": 5, "aliases": ["OLD-1"]},
            {"id": A, "number": 6, "aliases": ["OLD-1"]}
        ]
    }));
    let archive: Vec<Task> = Vec::new();
    for reference in [A, "OLD-1"] {
        let e = resolve_in(&record, &archive, reference).unwrap_err();
        assert!(e.to_string().contains("names 2 tasks"), "{reference}: {e}");
    }
    let (mut record, archive) = project();
    record.tasks_mut()[1].set_number(527);
    let e = resolve_in(&record, &archive, "T-527").unwrap_err();
    assert!(e.to_string().contains("names 2 tasks"), "{e}");
}

#[test]
fn a_key_is_a_prefix_a_dash_and_digits() {
    assert_eq!(split_key("ATM-527"), Some(("ATM", 527)));
    for not_one in ["-5", "ATM-", "ATM-5x", "ATM"] {
        assert_eq!(split_key(not_one), None, "{not_one}");
        assert_eq!(key_number(not_one), None, "{not_one}");
    }
    for (reference, number) in [("ATM-527", 527), ("T-012", 12), ("ATM-IN-5", 5)] {
        assert_eq!(key_number(reference), Some(number), "{reference}");
    }
    assert_eq!(key_number("01a00000-0000-7000-8000-000000000001"), None);
}

#[test]
fn a_legacy_file_matches_ids_exactly() {
    let record = record_from(json!({"tasks": [{"id": "T-1"}, {"id": "T-10"}]}));
    let archive = vec![task(json!({"id": "T-0"}))];
    let f = resolve_in(&record, &archive, "T-10").unwrap();
    assert_eq!(
        (f.task.id().unwrap().as_str(), f.via),
        ("T-10", MatchKind::Id)
    );
    assert!(resolve_in(&record, &archive, "T-0").unwrap().archived);
    assert!(
        resolve_in(&record, &archive, "t-10").is_err(),
        "exactly, as before"
    );
    assert_eq!(
        resolve_in(&record, &archive, "T-2")
            .unwrap_err()
            .to_string(),
        "no task 'T-2'"
    );
}

#[test]
fn keys_numbers_and_order() {
    let (record, archive) = project();
    let tasks: Vec<&Task> = record.tasks().iter().collect();
    assert_eq!(
        key_of(record.info(), tasks[0]).map(|key| key.to_string()),
        Some("ATM-527".to_string())
    );
    assert_eq!(
        key_of(record_from(json!({"tasks": []})).info(), tasks[0]),
        None,
        "legacy: no keys"
    );
    assert_eq!(next_task_number(&record, &archive), Ok(542));
    let mut behind = record.clone();
    behind.set_next_number(3);
    assert_eq!(next_task_number(&behind, &archive), Ok(542));
    assert_eq!(
        next_task_number(&record_from(json!({"meta": {}, "tasks": []})), &[]),
        Ok(1)
    );
    let full = record_from(json!({"meta": {}, "tasks": [{"id": "x", "number": u64::MAX}]}));
    assert!(
        matches!(next_task_number(&full, &[]), Err(crate::Error::Invalid(m)) if m.contains("no number is left"))
    );
    let two = task(json!({"id": "x", "number": 2}));
    let ten = task(json!({"id": "a", "number": 10}));
    assert_eq!(
        task_order(&two, &ten),
        Ordering::Less,
        "by number, not by UUID"
    );
    let t2 = task(json!({"id": "T-2"}));
    let t10 = task(json!({"id": "T-10"}));
    assert_eq!(task_order(&t2, &t10), Ordering::Less, "legacy: as before");
}
