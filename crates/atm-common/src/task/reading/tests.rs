//! Each field read as its own type: what a well-formed task gives, and absent for a task without it or holding
//! something else there.

use serde_json::{Value, json};

use crate::task::{HistoryEntry, Question};
use crate::vocabulary::{Kind, Vocabulary};
use crate::{
    Actor, BlockedOn, CommitSha, Instant, PriorityId, ReleaseId, ReviewMode, ReviewState, SprintId,
    Task, TaskKey, TaskReference, TaskResolution, TypeId,
};

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).expect("a task")
}

fn vocab() -> Vocabulary {
    Vocabulary::default()
}

#[test]
fn text_fields_are_read_and_absent_when_missing_or_not_text() {
    let whole = task(json!({
        "type": "feature", "priority": "P1", "description": "D", "release": "1.0", "review": "async",
        "review_state": "approved", "waiting_on": "user", "duplicate_of": "T-9", "commit": "abc"
    }));
    assert_eq!(whole.task_type().map(TypeId::as_str), Some("feature"));
    assert_eq!(whole.priority().map(PriorityId::as_str), Some("P1"));
    assert_eq!(whole.description(), Some("D"));
    assert_eq!(whole.release().map(ReleaseId::as_str), Some("1.0"));
    assert_eq!(whole.review_mode(), Some(ReviewMode::Async));
    assert_eq!(whole.review_state(), Some(ReviewState::Approved));
    assert_eq!(whole.waiting_on(), Some(BlockedOn::User));
    assert_eq!(
        whole.duplicate_of(),
        Some(&TaskReference::parse("T-9").unwrap())
    );
    assert_eq!(whole.commit().map(CommitSha::as_str), Some("abc"));
    let odd = task(json!({
        "type": 1, "priority": null, "description": [], "release": "not an ID!", "review": true, "review_state": 2,
        "waiting_on": [], "duplicate_of": "", "commit": ""
    }));
    // A text that isn't the field's kind of value
    let malformed = task(json!({
        "type": "a b", "priority": "", "review": "sometimes", "review_state": "later",
        "waiting_on": "nobody", "duplicate_of": "no $ task", "commit": "not hex"
    }));
    for none in [odd, malformed, Task::new()] {
        assert_eq!(none.task_type(), None);
        assert_eq!(none.priority(), None);
        assert_eq!(none.description(), None);
        assert_eq!(none.release(), None);
        assert_eq!(none.review_mode(), None);
        assert_eq!(none.review_state(), None);
        assert_eq!(none.waiting_on(), None);
        assert_eq!(none.duplicate_of(), None, "an empty one is none");
        assert_eq!(none.commit(), None, "an empty one is none");
    }
}

#[test]
fn who_and_when_are_read_as_written() {
    let minute = |m: u32| format!("2026-05-01T08:{m:02}:00Z");
    let t = task(json!({
        "created_by": "hakan", "created_at": minute(1), "updated_at": minute(2), "started_at": minute(3),
        "completed_at": minute(4), "skipped_at": minute(5), "merged_at": minute(6), "reviewed_at": minute(7),
        "blocked_at": minute(8), "review_requested_at": minute(9), "key": "ATM-7"
    }));
    assert_eq!(t.created_by(), Some(&Actor::named("hakan")));
    assert_eq!(
        [
            t.created_at(),
            t.updated_at(),
            t.started_at(),
            t.completed_at(),
            t.skipped_at(),
            t.merged_at(),
            t.reviewed_at(),
            t.blocked_at(),
            t.review_requested_at(),
        ],
        [1, 2, 3, 4, 5, 6, 7, 8, 9].map(|m| Instant::parse(&minute(m)))
    );
    assert_eq!(t.key(), Some(&TaskKey::parse("ATM-7").unwrap()));
    let none = task(
        json!({"created_by": 1, "blocked_at": null, "review_requested_at": [], "started_at": "s", "key": 7}),
    );
    assert_eq!((none.created_by(), none.key()), (None, None));
    assert_eq!(
        (
            none.blocked_at(),
            none.review_requested_at(),
            none.started_at()
        ),
        (None, None, None),
        "a time that isn't one is none"
    );
}

#[test]
fn a_resolution_is_its_own_and_none_when_empty() {
    assert_eq!(
        task(json!({"resolution": "duplicate"})).resolution(),
        Some(TaskResolution::Duplicate)
    );
    for odd in [json!(""), json!(null), json!(3), json!("abandoned")] {
        assert_eq!(task(json!({"resolution": odd})).resolution(), None, "{odd}");
    }
    assert_eq!(Task::new().resolution(), None);
}

#[test]
fn a_tasks_urgency_is_its_prioritys_place_and_the_defaults_without_one() {
    let vocab = vocab();
    let rank = |stored: Value| task(stored).priority_rank(&vocab);
    assert_eq!(rank(json!({"priority": "P0"})), 0);
    assert_eq!(rank(json!({"priority": "P3"})), 3);
    assert_eq!(
        rank(json!({})),
        rank(json!({"priority": "P2"})),
        "the default is P2"
    );
    assert!(rank(json!({"priority": "P0"})) < rank(json!({})));
}

#[test]
fn the_stretches_of_its_work_and_waits_are_read_as_stored() {
    let t = task(json!({
        "attempts": [{"from": "a", "to": "b", "by": "x"}, 1],
        "blocks": [{"from": "c", "to": "d", "on": "user"}],
        "reviews": ["junk", {"from": "2026-05-01T08:00:00Z", "to": "f"}, {"from": "g", "to": "h"}],
        "requirements": ["FR-1", 2], "use_cases": ["UC-1"]
    }));
    assert_eq!(
        t.attempts().map(HistoryEntry::by).collect::<Vec<_>>(),
        [Some(&Actor::named("x"))]
    );
    assert_eq!(
        t.blocks().map(HistoryEntry::on).collect::<Vec<_>>(),
        [Some(BlockedOn::User)]
    );
    assert_eq!(
        t.review_rounds()
            .map(HistoryEntry::from)
            .collect::<Vec<_>>(),
        [Instant::parse("2026-05-01T08:00:00Z"), None]
    );
    assert_eq!(t.requirements().collect::<Vec<_>>(), ["FR-1"]);
    assert_eq!(t.use_cases().collect::<Vec<_>>(), ["UC-1"]);
    let none = Task::new();
    assert_eq!(
        (
            none.attempts().count(),
            none.blocks().count(),
            none.review_rounds().count()
        ),
        (0, 0, 0)
    );
    assert_eq!(
        (none.requirements().count(), none.use_cases().count()),
        (0, 0)
    );
}

#[test]
fn a_tasks_kind_is_its_statuss_in_the_vocabulary() {
    // (status, kind, finished)
    for (status, kind, finished) in [
        (json!("todo"), Some(Kind::Todo), false),
        (json!("in_progress"), Some(Kind::Active), false),
        (json!("in_review"), Some(Kind::Review), false),
        (json!("blocked"), Some(Kind::Blocked), false),
        (json!("done"), Some(Kind::Done), true),
        (json!("skipped"), Some(Kind::Skipped), true),
        (json!("unknown"), None, false),
        (json!(7), None, false),
    ] {
        let t = task(json!({"status": status}));
        assert_eq!(
            (t.kind(&vocab()), t.is_finished(&vocab())),
            (kind, finished),
            "{status}"
        );
    }
    assert_eq!(Task::new().kind(&vocab()), None);
}

#[test]
fn the_number_is_a_whole_number() {
    assert_eq!(task(json!({"number": 527})).number(), Some(527));
    for odd in [json!("527"), json!(-1), json!(1.5), json!(null)] {
        assert_eq!(task(json!({"number": odd})).number(), None, "{odd}");
    }
}

/// ATM-1085: the loop skips a task another works on and was seen within half an hour; not one with no worker, its own,
/// one with no heartbeat (`json-git`'s claims decide there), or one whose worker is gone
#[test]
fn a_task_is_worked_on_by_another_while_their_heartbeat_lives() {
    let now = Instant::parse("2026-05-01T09:00:00Z").unwrap();
    let worker = json!({"who": "claude:b", "since": "2026-05-01T08:00:00Z"});
    let beat = |at: &str| json!({"at": at, "from": "command"});
    let a = Actor::named("claude:a");
    let b = Actor::named("claude:b");
    let cases = [
        (json!({}), Some(&a), false),
        (
            json!({"worker": worker, "heartbeat": beat("2026-05-01T08:45:00Z")}),
            Some(&a),
            true,
        ),
        (
            json!({"worker": worker, "heartbeat": beat("2026-05-01T08:45:00Z")}),
            None,
            true,
        ),
        (
            json!({"worker": worker, "heartbeat": beat("2026-05-01T08:45:00Z")}),
            Some(&b),
            false,
        ),
        (json!({"worker": worker}), Some(&a), false),
        (
            json!({"worker": worker, "heartbeat": beat("2026-05-01T08:30:00Z")}),
            Some(&a),
            false,
        ),
        (
            json!({"worker": "claude:b", "heartbeat": beat("2026-05-01T08:45:00Z")}),
            Some(&a),
            false,
        ),
    ];
    for (fields, me, expected) in cases {
        let t = task(fields.clone());
        assert_eq!(
            t.worked_on_by_another(me, now),
            expected,
            "{fields} for {me:?}"
        );
    }
    let t = task(json!({"owner": worker}));
    assert_eq!(t.owner().map(crate::task::Assignment::who), Some(&b));
    assert_eq!(t.heartbeat(), None);
}

#[test]
fn who_started_it_is_started_by_or_the_agent_of_an_older_file() {
    let (a, b, c) = (Actor::named("a"), Actor::named("b"), Actor::named("c"));
    assert_eq!(
        task(json!({"started_by": "a", "agent": "b"})).worked_by(),
        Some(&a)
    );
    assert_eq!(
        task(json!({"started_by": "", "agent": "b"})).worked_by(),
        Some(&b)
    );
    assert_eq!(task(json!({"agent": "b"})).worked_by(), Some(&b));
    assert_eq!(task(json!({"started_by": 7})).worked_by(), None);
    assert_eq!(Task::new().worked_by(), None);
    // As written on it, the older name aside
    let t = task(json!({"started_by": "a", "completed_by": "c", "agent": "b"}));
    assert_eq!((t.started_by(), t.completed_by()), (Some(&a), Some(&c)));
    assert_eq!(task(json!({"agent": "b"})).started_by(), None);
}

#[test]
fn code_reviews_and_an_old_phase_are_read_as_stored() {
    let t = task(json!({"code_reviews": [{"id": "r1", "ref": "CR-1"}, "junk"], "phase": 2}));
    assert_eq!(t.code_reviews().count(), 1);
    assert_eq!(t.phase().as_deref(), Some("2"));
    assert!(t.has_phase() && !Task::new().has_phase());
    assert_eq!(Task::new().phase(), None);
}

#[test]
fn list_fields_give_the_entries_of_their_type_and_nothing_for_anything_else() {
    let t = task(json!({
        "dependencies": ["T-1", 2, "T-3", "no $ task"], "labels": ["ux", "UI"], "components": ["cli", "a b"],
        "files": ["a.rs", "/etc/passwd", "../out"], "aliases": ["T-9", ""], "related": ["T-4", ""],
        "questions": ["Which?"]
    }));
    let texts = |entries: std::slice::Iter<'_, TaskReference>| -> Vec<String> {
        entries.map(ToString::to_string).collect()
    };
    assert_eq!(texts(t.dependencies()), ["T-1", "T-3"]);
    assert_eq!(t.labels().collect::<Vec<_>>(), ["ux"]);
    assert_eq!(t.components().collect::<Vec<_>>(), ["cli"]);
    assert_eq!(t.listed_files().collect::<Vec<_>>(), ["a.rs"]);
    assert_eq!(t.aliases().collect::<Vec<_>>(), ["T-9"]);
    assert_eq!(texts(t.related()), ["T-4"]);
    assert_eq!(
        t.questions().map(Question::as_str).collect::<Vec<_>>(),
        ["Which?"]
    );
    let odd = task(json!({"dependencies": "T-1", "labels": {}, "components": null}));
    assert_eq!(odd.dependencies().count(), 0);
    assert_eq!(odd.labels().count(), 0);
    assert_eq!(odd.components().count(), 0);
    assert_eq!(Task::new().listed_files().count(), 0);
}

/// Its files, as text.
fn files_of(stored: Value) -> Vec<String> {
    task(stored)
        .files()
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn its_files_are_those_listed_then_those_its_text_mentions_each_once() {
    let none = Vec::<String>::new();
    for (case, stored, expected) in [
        (
            "none",
            json!({"description": "Nothing named."}),
            none.clone(),
        ),
        ("without any text", json!({}), none.clone()),
        (
            "only listed",
            json!({"files": ["b.rs", "a.rs"]}),
            vec!["b.rs", "a.rs"].into_iter().map(String::from).collect(),
        ),
        (
            "only mentioned",
            json!({"description": "Change `src/a.rs`."}),
            vec!["src/a.rs".to_string()],
        ),
        (
            "both, the listed first",
            json!({"files": ["z.rs"], "description": "Change [it](src/a.rs)."}),
            vec!["z.rs".to_string(), "src/a.rs".to_string()],
        ),
        (
            "listed and mentioned once",
            json!({"files": ["src/a.rs", "src/a.rs"], "description": "`src/a.rs`, `b.rs`, `b.rs`"}),
            vec!["src/a.rs".to_string(), "b.rs".to_string()],
        ),
        (
            "the description, then each note in order",
            json!({
                "description": "`d.rs`",
                "notes": [
                    {"kind": "handoff", "text": "`n1.rs` and `d.rs`"}, {"kind": "note"}, {"kind": "note", "text": "`n2.rs`"}
                ]
            }),
            vec!["d.rs", "n1.rs", "n2.rs"]
                .into_iter()
                .map(String::from)
                .collect(),
        ),
        (
            "outside paths and code blocks left out",
            json!({"description": "`/etc/passwd`, `../x.rs`, [u](https://a.example/b.rs)\n```\n`c.rs`\n```"}),
            none.clone(),
        ),
    ] {
        assert_eq!(files_of(stored), expected, "{case}");
    }
}

#[test]
fn its_listed_files_are_only_those_written_on_it() {
    let t = task(json!({"files": ["a.rs"], "description": "`b.rs`"}));
    assert_eq!(t.listed_files().collect::<Vec<_>>(), ["a.rs"]);
}

#[test]
fn notes_and_sprint_history_give_their_entries_that_are_objects() {
    let t = task(json!({
        "notes": [{"kind": "note", "text": "x"}, "junk"],
        "sprint_history": [{"sprint": "S1"}, 3, {"sprint": "S2"}]
    }));
    assert_eq!(t.notes().count(), 1);
    assert_eq!(
        t.sprint_history()
            .filter_map(HistoryEntry::sprint)
            .map(SprintId::as_str)
            .collect::<Vec<_>>(),
        ["S1", "S2"]
    );
    assert_eq!(Task::new().notes().count(), 0);
}

#[test]
fn an_older_files_last_failure_is_read_when_it_says_something() {
    let failed = task(json!({"last_failure": {"at": "2026-05-01T08:00:00Z", "reason": "r"}}));
    let failure = failed.last_failure().unwrap();
    assert_eq!(
        (failure.at(), failure.reason()),
        (Instant::parse("2026-05-01T08:00:00Z"), Some("r"))
    );
    for odd in [json!({}), json!("r"), json!(null)] {
        assert_eq!(
            task(json!({"last_failure": odd})).last_failure(),
            None,
            "{odd}"
        );
    }
    assert_eq!(Task::new().last_failure(), None);
}

#[test]
fn a_pull_request_is_open_until_it_is_merged() {
    // (task, number, merged, in an open one)
    for (stored, number, merged, open) in [
        (json!({"pr": {"number": 7}}), Some(7), false, true),
        (
            json!({"pr": {"number": 7}, "merged_at": "2026-05-01T00:00:00Z"}),
            Some(7),
            true,
            false,
        ),
        (
            json!({"pr": {"number": 7}, "merged_at": ""}),
            Some(7),
            false,
            true,
        ),
        // A pull request without a number is none
        (json!({"pr": {"url": "x"}}), None, false, false),
        (json!({"pr": 7}), None, false, false),
        (json!({}), None, false, false),
    ] {
        let t = task(stored.clone());
        assert_eq!(
            (
                t.pull_request_number(),
                t.is_merged(),
                t.in_open_pull_request()
            ),
            (number, merged, open),
            "{stored}"
        );
    }
}

#[test]
fn reviews_and_work_with_the_user_are_read_from_their_marks() {
    assert!(task(json!({"sprint_review": "pending"})).awaits_sprint_review());
    assert!(!task(json!({"sprint_review": "reviewed"})).awaits_sprint_review());
    assert!(!Task::new().awaits_sprint_review());
    assert!(task(json!({"with": "user"})).is_with_user());
    assert!(!task(json!({"with": "agent"})).is_with_user());
    assert!(!Task::new().is_with_user());
}

#[test]
fn a_task_finished_when_it_was_completed_or_skipped_else_last_changed() {
    let at = Instant::parse;
    let (done, skipped, changed) = (
        "2026-05-01T00:00:00Z",
        "2026-05-02T00:00:00Z",
        "2026-05-03T00:00:00Z",
    );
    assert_eq!(
        task(json!({"completed_at": done, "skipped_at": skipped, "updated_at": changed}))
            .finished_at(),
        at(done)
    );
    assert_eq!(
        task(json!({"skipped_at": skipped, "updated_at": changed})).finished_at(),
        at(skipped)
    );
    assert_eq!(
        task(json!({"updated_at": changed})).finished_at(),
        at(changed)
    );
    assert_eq!(
        task(json!({"completed_at": "soon", "updated_at": changed})).finished_at(),
        at(changed),
        "a time that isn't one is passed over"
    );
    assert_eq!(Task::new().finished_at(), None);
}
