use serde_json::{Value, json};

use super::*;

mod docs;

fn task(v: Value) -> Task {
    serde_json::from_value(v).expect("a task is an object")
}

fn vocab() -> Vocabulary {
    Vocabulary::default()
}

fn tid(id: &str) -> TaskId {
    TaskId::parse(id).unwrap()
}

/// What a test gives a command, as a front end's options are: each text as given, built into the command's
/// [`StatusCommand`] by [`change_of`] as `atm task state` builds it.
#[derive(Debug, Clone, Default)]
struct CommandOptions {
    status: Option<String>,
    note: Option<String>,
    reason: Option<String>,
    commit: Option<String>,
    waiting_on: Option<String>,
    questions: Vec<String>,
    answers: Vec<String>,
    resolution: Option<String>,
    duplicate_of: Option<String>,
}

/// `command` with what `given` gives it, checked as the front ends check it.
fn change_of(command: Command, given: &CommandOptions) -> Result<StatusCommand> {
    let note = given_note(given.note.as_deref())?;
    let reason = given_note(given.reason.as_deref())?;
    Ok(match command {
        Command::Start => StatusCommand::Start,
        Command::Review => StatusCommand::Review { note },
        Command::Done => StatusCommand::Done {
            note,
            commit: given
                .commit
                .as_deref()
                .filter(|c| !c.is_empty())
                .map(CommitSha::parse)
                .transpose()?,
        },
        Command::Fail => StatusCommand::Fail { reason },
        Command::Release => StatusCommand::Release { handoff: note },
        Command::Approve | Command::RequestChanges | Command::Reject => {
            StatusCommand::decision(command, note, reason)?
        }
        Command::Drop => StatusCommand::Drop { handoff: note },
        Command::Block => {
            let questions = given
                .questions
                .iter()
                .map(|q| Question::try_from(q.as_str()))
                .collect::<Result<Vec<_>>>()?;
            StatusCommand::Block {
                on: blocked_on(given.waiting_on.as_deref())?,
                cause: BlockCause::new(questions, reason)?,
            }
        }
        Command::Unblock => StatusCommand::Unblock {
            answers: given
                .answers
                .iter()
                .map(|a| Answer::try_from(a.as_str()))
                .collect::<Result<Vec<_>>>()?,
            handoff: note,
        },
        Command::Reopen => StatusCommand::Reopen { reason },
        Command::Skip => StatusCommand::Skip {
            resolution: SkipResolution::parse(
                given.resolution.as_deref(),
                given.duplicate_of.as_deref().map(tid),
            )?,
            reason,
        },
    })
}

/// `command` on `t`, by `actor` (none: nobody named), at a fixed time, with no other tasks and no reviews.
fn run(
    t: &mut Task,
    command: Command,
    given: &CommandOptions,
    actor: Option<&Actor>,
) -> Result<Option<StatusId>> {
    let none = |_: &TaskId| Ok(None);
    change_status(
        t,
        &change_of(command, given)?,
        given.status.as_deref(),
        &vocab(),
        &[],
        actor,
        STAMP,
        &none,
        &|_| None,
    )
}

/// The fixed time the tests change statuses at: 2026-01-01T00:00:00Z
const STAMP: Instant = Instant::from_unix_seconds(1_767_225_600);

#[test]
fn the_tests_stamp_is_the_one_written() {
    assert_eq!(STAMP.to_string(), "2026-01-01T00:00:00Z");
}

/// The status of each kind in the default vocabulary.
fn status_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Todo => "todo",
        Kind::Active => "in_progress",
        Kind::Review => "in_review",
        Kind::Blocked => "blocked",
        Kind::Done => "done",
        Kind::Skipped => "skipped",
    }
}

/// Options that pass every command's argument checks.
fn full_options() -> CommandOptions {
    CommandOptions {
        reason: Some("why".into()),
        waiting_on: Some("user".into()),
        questions: vec!["Q?".into()],
        ..CommandOptions::default()
    }
}

/// docs/task-states.md's transitions: (command, from, to). Every other pair is refused.
const TABLE: [(Command, Kind, Kind); 23] = [
    (Command::Start, Kind::Todo, Kind::Active),
    (Command::Start, Kind::Review, Kind::Active),
    // A person's from to do (ATM-1112); an agent's is refused (its own test)
    (Command::Review, Kind::Todo, Kind::Review),
    (Command::Review, Kind::Active, Kind::Review),
    // A round on a review sent back (ATM-713)
    (Command::Review, Kind::Review, Kind::Review),
    (Command::Done, Kind::Active, Kind::Done),
    (Command::Done, Kind::Review, Kind::Done),
    // A person's, settling the block (ATM-1150); an agent's is refused (its own test)
    (Command::Done, Kind::Blocked, Kind::Done),
    (Command::Fail, Kind::Active, Kind::Todo),
    (Command::Release, Kind::Active, Kind::Todo),
    (Command::Approve, Kind::Review, Kind::Review),
    (Command::RequestChanges, Kind::Review, Kind::Review),
    (Command::Reject, Kind::Review, Kind::Review),
    (Command::Drop, Kind::Review, Kind::Todo),
    (Command::Block, Kind::Todo, Kind::Blocked),
    (Command::Block, Kind::Active, Kind::Blocked),
    // A person's, in one step (ATM-1111)
    (Command::Block, Kind::Review, Kind::Blocked),
    (Command::Unblock, Kind::Blocked, Kind::Todo),
    (Command::Reopen, Kind::Done, Kind::Todo),
    (Command::Reopen, Kind::Skipped, Kind::Todo),
    (Command::Skip, Kind::Todo, Kind::Skipped),
    (Command::Skip, Kind::Active, Kind::Skipped),
    (Command::Skip, Kind::Blocked, Kind::Skipped),
];

/// An item of the inbox (ADR-019) is never started, blocked or reviewed, whoever asks: its collection has no claims and
/// no code reviews. Skipping it (a discard) is any collection's
#[test]
fn a_collection_without_claims_or_reviews_refuses_their_commands() {
    let record: atm_common::ProjectRecord =
        serde_json::from_value(json!({"meta": {"collection": "inbox"}, "tasks": []})).unwrap();
    let inbox = Vocabulary::of_record(&record).unwrap();
    let on_item = |command: Command| {
        let mut item = task(json!({"id": "T-1", "status": "created"}));
        change_status(
            &mut item,
            &change_of(command, &full_options()).unwrap(),
            None,
            &inbox,
            &[],
            None,
            STAMP,
            &|_| Ok(None),
            &|_| None,
        )
    };
    let claims = Error::Refused("the inbox has no claims or the loop".into());
    let reviews = Error::Refused("the inbox has no code reviews".into());
    for (command, refusal) in [
        (Command::Start, &claims),
        (Command::Block, &claims),
        (Command::Review, &reviews),
    ] {
        assert_eq!(on_item(command).unwrap_err(), *refusal, "{command:?}");
    }
    assert_eq!(
        on_item(Command::Skip).unwrap(),
        Some(StatusId::parse("created").unwrap())
    );
    // What each command needs
    for command in Command::ALL {
        let needs = command.feature();
        match command {
            Command::Done | Command::Reopen | Command::Skip => assert_eq!(needs, None),
            Command::Review
            | Command::Approve
            | Command::RequestChanges
            | Command::Reject
            | Command::Drop => assert_eq!(needs, Some(Feature::Reviews)),
            _ => assert_eq!(needs, Some(Feature::Claims), "{command:?}"),
        }
    }
}

#[test]
fn every_kind_and_command_follows_the_table() {
    for command in Command::ALL {
        for kind in Kind::ALL {
            // In review, the review's decision opens the way out (start and done need approval or changes asked
            // for, drop and skip a rejection): give it the one that opens this command's way
            let review_state = match command {
                Command::Drop | Command::Skip => "rejected",
                Command::Review => "changes_requested",
                _ => "approved",
            };
            let mut t =
                task(json!({"id": "T-1", "status": status_of(kind), "review_state": review_state}));
            let expected = TABLE
                .iter()
                .find(|(c, from, _)| *c == command && *from == kind)
                .map(|(_, _, to)| *to);
            let expected = expected
                .or((command == Command::Skip && kind == Kind::Review).then_some(Kind::Skipped));
            let result = run(
                &mut t,
                command,
                &full_options(),
                Some(&Actor::named("alice")),
            );
            if let Some(to) = expected {
                assert!(
                    result.is_ok(),
                    "{} from {kind:?}: {result:?}",
                    command.name()
                );
                assert_eq!(
                    t.kind(&vocab()),
                    Some(to),
                    "{} from {kind:?}",
                    command.name()
                );
            } else {
                let error = result.expect_err("refused");
                assert!(
                    error
                        .to_string()
                        .starts_with(&format!("can't {} T-1: it is ", command.name())),
                    "{error}"
                );
            }
        }
    }
}

/// ATM-1111: a person blocks or skips a task in review in one step, whatever its review's state; an agent blocks none
/// there, and skips one only once its review rejected it
#[test]
fn a_person_blocks_or_skips_a_task_in_review_and_an_agent_doesnt() {
    let options = full_options();
    for state in ["waiting", "approved", "changes_requested", "rejected"] {
        for command in [Command::Block, Command::Skip] {
            let fresh = || task(json!({"id": "T-1", "status": "in_review", "review_state": state}));
            let mut by_person = fresh();
            let person = run(
                &mut by_person,
                command,
                &options,
                Some(&Actor::named("alice")),
            );
            assert!(person.is_ok(), "{} {state}: {person:?}", command.name());
            let mut by_agent = fresh();
            let agent = run(
                &mut by_agent,
                command,
                &options,
                Some(&Actor::named("claude:1")),
            );
            match (command, state) {
                (Command::Skip, "rejected") => assert!(agent.is_ok(), "{agent:?}"),
                (Command::Block, _) => assert_eq!(
                    agent.unwrap_err().to_string(),
                    "can't block T-1: it is in review, and a person blocks a task in review"
                ),
                _ => assert!(
                    agent
                        .unwrap_err()
                        .to_string()
                        .contains("its review isn't rejected"),
                    "skip {state}"
                ),
            }
            let agent_left = if command == Command::Skip && state == "rejected" {
                Kind::Skipped
            } else {
                Kind::Review
            };
            assert_eq!(by_agent.kind(&vocab()), Some(agent_left));
        }
    }
}

/// ATM-1112: in review from to do is a person's, the first move of an approval that still counts on a task whose claim
/// was given back (CMD-639); an agent starts its task first
#[test]
fn a_person_puts_a_task_in_to_do_in_review_and_an_agent_doesnt() {
    let options = full_options();
    let mut by_person = task(json!({"id": "T-1", "status": "todo"}));
    let person = run(
        &mut by_person,
        Command::Review,
        &options,
        Some(&Actor::named("alice")),
    );
    assert!(person.is_ok(), "{person:?}");
    assert_eq!(by_person.kind(&vocab()), Some(Kind::Review));
    let mut by_agent = task(json!({"id": "T-1", "status": "todo"}));
    let agent = run(
        &mut by_agent,
        Command::Review,
        &options,
        Some(&Actor::named("claude:1")),
    );
    assert_eq!(
        agent.unwrap_err().to_string(),
        "can't put T-1 in review from to do: start it first (atm task state T-1 in_progress)"
    );
    assert_eq!(by_agent.kind(&vocab()), Some(Kind::Todo));
}

/// ATM-713 (docs/task-review-state-machine.md §3.2: changes requested → waiting, a round): a review sent back asks for
/// review again, its last round kept with its outcome; waiting or decided otherwise, it is the review's to decide
#[test]
fn a_review_sent_back_is_asked_for_again_and_only_then() {
    let mut sent_back = task(json!({
        "id": "T-1", "status": "in_review", "review_state": "changes_requested",
        "review_requested_at": "2026-11-01T10:00:00Z", "reviewed_at": "2026-11-01T11:00:00Z",
    }));
    let options = CommandOptions {
        note: Some("CR-1: round 2".into()),
        ..CommandOptions::default()
    };
    run(
        &mut sent_back,
        Command::Review,
        &options,
        Some(&Actor::named("claude:1")),
    )
    .unwrap();
    assert_eq!(json!(sent_back)["status"], "in_review");
    assert_eq!(json!(sent_back)["review_state"], "waiting");
    assert!(sent_back.reviewed_at().is_none());
    assert_eq!(
        json!(sent_back)["reviews"],
        json!([{ "from": "2026-11-01T10:00:00Z", "to": "2026-11-01T11:00:00Z", "outcome": "changes_requested" }])
    );
    for state in ["waiting", "approved", "rejected"] {
        let mut t = task(json!({"id": "T-1", "status": "in_review", "review_state": state}));
        let error = run(
            &mut t,
            Command::Review,
            &options,
            Some(&Actor::named("claude:1")),
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("can't ask for T-1's review again: it is in review"),
            "{state}: {error}"
        );
        assert_eq!(json!(t)["review_state"], state, "{state}: unchanged");
    }
}

#[test]
fn the_destinations_agree_with_the_table() {
    for (command, _, to) in TABLE {
        assert_eq!(command.destination(), to, "{}", command.name());
    }
}

#[test]
fn start_needs_done_dependencies_and_records_who() {
    let none = |_: &TaskId| Ok(None);
    let dep = task(json!({"id": "T-0", "status": "todo"}));
    let mut t = task(json!({"id": "T-1", "status": "todo", "dependencies": ["T-0"]}));
    let error = change_status(
        &mut t,
        &StatusCommand::Start,
        None,
        &vocab(),
        &[&dep],
        None,
        STAMP,
        &none,
        &|_| None,
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "can't start T-1: waiting on T-0 (todo)");
    let mut t = task(json!({"id": "T-1", "status": "todo", "agent": "old", "completed_at": "x"}));
    assert_eq!(
        run(
            &mut t,
            Command::Start,
            &CommandOptions::default(),
            Some(&Actor::named("bob"))
        )
        .unwrap(),
        Some(StatusId::parse("todo").unwrap())
    );
    assert_eq!(
        json!(t),
        json!({
            "id": "T-1", "status": "in_progress", "updated_at": "2026-01-01T00:00:00Z", "updated_by": "bob",
            "started_at": "2026-01-01T00:00:00Z", "started_by": "bob",
            "worker": {"who": "bob", "since": "2026-01-01T00:00:00Z"}
        })
    );
}

#[test]
fn done_records_the_outcome_and_a_batch_task_waits_for_the_sprint_review() {
    let mut t = task(json!({"id": "T-1", "status": "in_progress"}));
    let options = CommandOptions {
        note: Some("Shipped".into()),
        commit: Some("abc".into()),
        ..CommandOptions::default()
    };
    run(&mut t, Command::Done, &options, Some(&Actor::named("bob"))).unwrap();
    assert_eq!(json!(t)["commit"], json!("abc"));
    assert_eq!(json!(t)["notes"][0]["kind"], json!("outcome"));
    let mut b = task(json!({"id": "T-2", "status": "in_progress", "review": "batch"}));
    run(
        &mut b,
        Command::Done,
        &options,
        Some(&Actor::named("claude:1")),
    )
    .unwrap();
    assert_eq!(
        (
            json!(b)["sprint_review"].clone(),
            json!(b)["notes"][0]["kind"].clone()
        ),
        (json!("pending"), json!("review"))
    );
    let mut r = task(json!({"id": "T-3", "status": "in_progress", "review": "blocker"}));
    let error = run(
        &mut r,
        Command::Done,
        &options,
        Some(&Actor::named("claude:1")),
    )
    .unwrap_err();
    assert_eq!(error.code(), 2);
    assert!(error.to_string().starts_with(
        "T-3 is reviewed (blocker): open its code review with atm review create --task T-3"
    ));
}

#[test]
fn a_review_keeps_its_rounds_and_its_decision_opens_one_way_out() {
    let mut t = task(json!({"id": "T-1", "status": "in_progress"}));
    run(
        &mut t,
        Command::Review,
        &CommandOptions {
            note: Some("Check".into()),
            ..CommandOptions::default()
        },
        Some(&Actor::named("a")),
    )
    .unwrap();
    assert_eq!(json!(t)["review_state"], json!("waiting"));
    let error = run(
        &mut t,
        Command::Done,
        &CommandOptions::default(),
        Some(&Actor::named("a")),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "can't finish T-1: its review isn't approved (atm task review approve T-1 decides it)"
    );
    let error = run(
        &mut t,
        Command::Reject,
        &CommandOptions::default(),
        Some(&Actor::named("a")),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "a review that isn't approved says why: --reason"
    );
    run(
        &mut t,
        Command::Approve,
        &CommandOptions::default(),
        Some(&Actor::named("u")),
    )
    .unwrap();
    assert_eq!(
        (json!(t)["status"].clone(), json!(t)["review_state"].clone()),
        (json!("in_review"), json!("approved"))
    );
    run(
        &mut t,
        Command::Done,
        &CommandOptions::default(),
        Some(&Actor::named("a")),
    )
    .unwrap();
    assert_eq!(
        json!(t)["reviews"],
        json!([{"from": "2026-01-01T00:00:00Z", "to": "2026-01-01T00:00:00Z", "outcome": "approved"}])
    );
    assert!(json!(t).get("review_state").is_none());
}

#[test]
fn block_says_what_it_waits_for_and_unblock_turns_the_answers_into_a_note() {
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    let error = run(
        &mut t,
        Command::Block,
        &CommandOptions {
            waiting_on: Some("x".into()),
            ..CommandOptions::default()
        },
        None,
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "--on must be user or agent");
    let error = run(
        &mut t,
        Command::Block,
        &CommandOptions {
            waiting_on: Some("user".into()),
            ..CommandOptions::default()
        },
        None,
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "say what it waits for: --question (repeatable) or --reason"
    );
    let block = CommandOptions {
        waiting_on: Some("user".into()),
        questions: vec!["Which?".into()],
        ..CommandOptions::default()
    };
    run(&mut t, Command::Block, &block, None).unwrap();
    assert_eq!(
        (
            json!(t)["waiting_on"].clone(),
            json!(t)["questions"].clone()
        ),
        (json!("user"), json!(["Which?"]))
    );
    run(
        &mut t,
        Command::Unblock,
        &CommandOptions {
            answers: vec!["A".into()],
            ..CommandOptions::default()
        },
        Some(&Actor::named("u")),
    )
    .unwrap();
    assert_eq!(json!(t)["status"], json!("todo"));
    assert_eq!(
        json!(t)["blocks"],
        json!([{"from": "2026-01-01T00:00:00Z", "to": "2026-01-01T00:00:00Z", "on": "user"}])
    );
    assert_eq!(
        json!(t)["notes"][0],
        json!({"at": "2026-01-01T00:00:00Z", "kind": "answer", "text": "Which? → A", "by": "u"})
    );
}

#[test]
fn skip_records_its_resolution_and_refuses_what_doesnt_fit() {
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    let bad = CommandOptions {
        reason: Some("r".into()),
        resolution: Some("done".into()),
        ..CommandOptions::default()
    };
    assert_eq!(
        run(&mut t, Command::Skip, &bad, None)
            .unwrap_err()
            .to_string(),
        "--resolution must be one of wont_do, obsolete, duplicate"
    );
    let itself = CommandOptions {
        reason: Some("r".into()),
        resolution: Some("duplicate".into()),
        duplicate_of: Some("T-1".into()),
        ..CommandOptions::default()
    };
    assert_eq!(
        run(&mut t, Command::Skip, &itself, None)
            .unwrap_err()
            .to_string(),
        "T-1 can't be a duplicate of itself"
    );
    let dup = CommandOptions {
        reason: Some("same".into()),
        resolution: Some("duplicate".into()),
        duplicate_of: Some("T-0".into()),
        ..CommandOptions::default()
    };
    run(&mut t, Command::Skip, &dup, None).unwrap();
    assert_eq!(
        (
            json!(t)["resolution"].clone(),
            json!(t)["duplicate_of"].clone()
        ),
        (json!("duplicate"), json!("T-0"))
    );
    assert_eq!(json!(t)["notes"][0]["text"], json!("Skipped: same"));
}

fn opts(f: impl FnOnce(&mut CommandOptions)) -> CommandOptions {
    let mut o = CommandOptions::default();
    f(&mut o);
    o
}

/// A project with two statuses of the review kind (and the others one each).
fn two_review_statuses() -> Vocabulary {
    let meta = json!({"statuses": [
        {"id": "todo", "kind": "todo"}, {"id": "doing", "kind": "active"},
        {"id": "qa", "kind": "review"}, {"id": "uat", "kind": "review"},
        {"id": "done", "kind": "done"}, {"id": "skipped", "kind": "skipped"},
        {"id": "blocked", "kind": "blocked"}
    ]});
    Vocabulary::of_info(&serde_json::from_value(meta.clone()).unwrap()).unwrap()
}

/// `command` on `t` in a project of `vocab`, by nobody named, with no other tasks and no reviews.
fn run_in(
    vocab: &Vocabulary,
    t: &mut Task,
    command: Command,
    given: &CommandOptions,
) -> Result<Option<StatusId>> {
    let none = |_: &TaskId| Ok(None);
    let change = change_of(command, given)?;
    let status = given.status.as_deref();
    change_status(t, &change, status, vocab, &[], None, STAMP, &none, &|_| {
        None
    })
}

#[test]
fn start_from_review_needs_its_decision_to_send_it_back_to_work() {
    for (state, allowed) in [
        ("waiting", false),
        ("rejected", false),
        ("approved", true),
        ("changes_requested", true),
    ] {
        let mut t = task(json!({
            "id": "T-1", "status": "in_review", "review_state": state,
            "review_requested_at": R, "reviewed_at": D
        }));
        let result = run(
            &mut t,
            Command::Start,
            &CommandOptions::default(),
            Some(&Actor::named("a")),
        );
        if allowed {
            result.unwrap();
            assert_eq!(json!(t)["status"], json!("in_progress"), "{state}");
            // the round ends at the decision, with its outcome; a new round of work starts
            assert_eq!(
                json!(t)["reviews"],
                json!([{"from": R, "to": D, "outcome": state}])
            );
            for gone in ["review_state", "reviewed_at", "review_requested_at"] {
                assert!(json!(t).get(gone).is_none(), "{state}: {gone}");
            }
        } else {
            assert_eq!(
                result.unwrap_err().to_string(),
                "can't start T-1: it waits for its review (atm task review approve or request-changes T-1 decides it)",
                "{state}"
            );
            assert_eq!(json!(t)["status"], json!("in_review"), "{state}: unchanged");
        }
    }
}

#[test]
fn a_review_round_without_a_decision_ends_when_the_task_leaves_review() {
    // skipped after a rejection with no reviewed_at: the round ends now
    let mut t = task(json!({
        "id": "T-1", "status": "in_review", "review_state": "rejected", "review_requested_at": R
    }));
    run(&mut t, Command::Skip, &CommandOptions::default(), None).unwrap();
    assert_eq!(
        json!(t)["reviews"],
        json!([{"from": R, "to": "2026-01-01T00:00:00Z", "outcome": "rejected"}])
    );
}

/// When a review was asked for and decided, before the commands' time (2026-01-01T00:00:00Z).
const R: &str = "2025-12-31T10:00:00Z";
const D: &str = "2025-12-31T12:00:00Z";

#[test]
fn drop_and_skip_from_review_need_a_rejection() {
    for (command, way) in [
        (Command::Drop, "send back to to do"),
        (Command::Skip, "skip"),
    ] {
        for state in ["waiting", "approved", "changes_requested"] {
            let mut t = task(json!({"id": "T-1", "status": "in_review", "review_state": state}));
            assert_eq!(
                run(&mut t, command, &CommandOptions::default(), None)
                    .unwrap_err()
                    .to_string(),
                format!(
                    "can't {way} T-1: its review isn't rejected (atm task review reject T-1 --reason … decides it)"
                ),
                "{state}"
            );
        }
    }
}

#[test]
fn drop_undoes_the_rejected_work() {
    let mut t = task(json!({
        "id": "T-1", "status": "in_review", "review_state": "rejected", "commit": "abc",
        "started_by": "a", "review_requested_at": "R"
    }));
    run(
        &mut t,
        Command::Drop,
        &CommandOptions::default(),
        Some(&Actor::named("u")),
    )
    .unwrap();
    assert_eq!(json!(t)["status"], json!("todo"));
    for gone in [
        "commit",
        "started_by",
        "review_requested_at",
        "review_state",
    ] {
        assert!(json!(t).get(gone).is_none(), "{gone}");
    }
}

#[test]
fn the_review_decisions_record_what_was_decided() {
    let in_review = || task(json!({"id": "T-1", "status": "in_review", "review_state": "waiting"}));
    let mut t = in_review();
    run(
        &mut t,
        Command::Approve,
        &opts(|o| o.note = Some("fine".into())),
        Some(&Actor::named("u")),
    )
    .unwrap();
    assert_eq!(
        (
            json!(t)["reviewed_at"].clone(),
            json!(t)["notes"][0]["text"].clone()
        ),
        (json!("2026-01-01T00:00:00Z"), json!("Approved: fine"))
    );
    let mut t = in_review();
    run(
        &mut t,
        Command::Approve,
        &CommandOptions::default(),
        Some(&Actor::named("u")),
    )
    .unwrap();
    assert_eq!(json!(t)["notes"][0]["text"], json!("Approved"));
    for (command, state) in [
        (Command::RequestChanges, "changes_requested"),
        (Command::Reject, "rejected"),
    ] {
        let mut t = in_review();
        assert_eq!(
            run(
                &mut t,
                command,
                &CommandOptions::default(),
                Some(&Actor::named("u"))
            )
            .unwrap_err()
            .to_string(),
            "a review that isn't approved says why: --reason"
        );
        run(
            &mut t,
            command,
            &opts(|o| o.reason = Some("no".into())),
            Some(&Actor::named("u")),
        )
        .unwrap();
        assert_eq!(json!(t)["review_state"], json!(state));
        assert_eq!(
            (
                json!(t)["notes"][0]["kind"].clone(),
                json!(t)["notes"][0]["text"].clone()
            ),
            (json!("rejection"), json!("no"))
        );
    }
}

#[test]
fn an_empty_reason_is_no_reason() {
    let mut t = task(json!({"id": "T-1", "status": "in_review", "review_state": "waiting"}));
    let error = run(
        &mut t,
        Command::Reject,
        &opts(|o| o.reason = Some(String::new())),
        None,
    )
    .unwrap_err();
    assert_eq!(error.code(), 2);
}

#[test]
fn a_decision_keeps_the_review_status_the_task_is_in() {
    let vocab = two_review_statuses();
    let mut t = task(json!({"id": "T-1", "status": "uat", "review_state": "waiting"}));
    run_in(&vocab, &mut t, Command::Approve, &CommandOptions::default()).unwrap();
    assert_eq!(json!(t)["status"], json!("uat"));
}

#[test]
fn status_chooses_among_the_destination_kinds_statuses() {
    let vocab = two_review_statuses();
    let mut t = task(json!({"id": "T-1", "status": "doing"}));
    run_in(&vocab, &mut t, Command::Review, &CommandOptions::default()).unwrap();
    assert_eq!(
        json!(t)["status"],
        json!("qa"),
        "the first of the kind by default"
    );
    let mut t = task(json!({"id": "T-1", "status": "doing"}));
    run_in(
        &vocab,
        &mut t,
        Command::Review,
        &opts(|o| o.status = Some("uat".into())),
    )
    .unwrap();
    assert_eq!(json!(t)["status"], json!("uat"));
    for (chosen, why) in [
        ("done", "its kind is done"),
        ("nope", "the project has no such status"),
    ] {
        let mut t = task(json!({"id": "T-1", "status": "doing"}));
        let error = run_in(
            &vocab,
            &mut t,
            Command::Review,
            &opts(|o| o.status = Some(chosen.into())),
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("--status {chosen} is not one of the review statuses ({why}); use qa or uat")
        );
        assert_eq!(json!(t)["status"], json!("doing"), "unchanged");
    }
}

#[test]
fn a_refusal_names_every_status_the_command_applies_to() {
    let vocab = two_review_statuses();
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    assert_eq!(
        run_in(&vocab, &mut t, Command::Approve, &CommandOptions::default())
            .unwrap_err()
            .to_string(),
        "can't approve T-1: it is todo, not qa or uat"
    );
}

#[test]
fn a_task_without_a_known_status_counts_as_to_do() {
    // Its status before is what it had: none when it had none, or not as a status's ID
    for (status, before) in [
        (json!(null), None),
        (json!(7), None),
        (json!("not a status"), None),
        (json!("nonsense"), Some("nonsense")),
    ] {
        let mut t = task(json!({"id": "T-1", "status": status}));
        let previous = run(&mut t, Command::Start, &CommandOptions::default(), None).unwrap();
        assert_eq!(previous.as_ref().map(StatusId::as_str), before);
        assert_eq!(json!(t)["status"], json!("in_progress"));
    }
}

#[test]
fn a_dependency_is_done_when_it_is_finished_or_archived() {
    const OTHER_DONE: &str = "b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a01";
    const OTHER_WORKING: &str = "b-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a02";
    const OTHER_GONE: &str = "c-id:0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8a03";
    let archived =
        |id: &TaskId| Ok((*id == "T-A").then(|| task(json!({"id": "T-A", "status": "done"}))));
    // Another project's task, as its project says (ADR-007 §7)
    let foreign = |other: &atm_common::ForeignReference| {
        let found = |met, status: &str| {
            Some(atm_common::rules::ForeignDependency {
                met,
                status: Some(StatusId::parse(status).unwrap()),
            })
        };
        match other.to_string().as_str() {
            OTHER_DONE => found(true, "done"),
            OTHER_WORKING => found(false, "in_progress"),
            _ => None,
        }
    };
    let waits_on = |on: &str, status: &str| format!("{on} ({status})");
    for (deps, waiting) in [
        (json!(["T-D"]), None),
        (json!(["T-A"]), None),
        (json!(["T-A", "T-W"]), Some("T-W (in_progress)".to_string())),
        // a skipped task isn't done: what depends on it waits
        (json!(["T-S"]), Some("T-S (skipped)".into())),
        (json!(["T-X"]), Some("T-X (missing)".into())),
        // one without a status
        (json!(["T-N"]), Some("T-N (None)".into())),
        (json!([OTHER_DONE]), None),
        (
            json!([OTHER_WORKING]),
            Some(waits_on(OTHER_WORKING, "in_progress")),
        ),
        (json!([OTHER_GONE]), Some(waits_on(OTHER_GONE, "missing"))),
    ] {
        let done = task(json!({"id": "T-D", "status": "done"}));
        let skipped = task(json!({"id": "T-S", "status": "skipped"}));
        let working = task(json!({"id": "T-W", "status": "in_progress"}));
        let without = task(json!({"id": "T-N"}));
        let mut t = task(json!({"id": "T-1", "status": "todo", "dependencies": deps}));
        let result = change_status(
            &mut t,
            &StatusCommand::Start,
            None,
            &vocab(),
            &[&done, &skipped, &working, &without],
            None,
            STAMP,
            &archived,
            &foreign,
        );
        match waiting {
            None => assert!(result.is_ok(), "{deps}: {result:?}"),
            Some(on) => assert_eq!(
                result.unwrap_err().to_string(),
                format!("can't start T-1: waiting on {on}")
            ),
        }
    }
}

#[test]
fn done_asks_an_agent_for_the_review_its_mode_needs() {
    for (mode, agent, outcome) in [
        // blocker and async: an agent asks for the review; a person may finish it
        ("blocker", Some(Actor::named("claude:1")), None),
        ("async", Some(Actor::named("claude:1")), None),
        ("blocker", Some(Actor::named("alice")), Some("outcome")),
        ("async", None, Some("outcome")),
        // batch: a person's done is an ordinary done
        ("batch", Some(Actor::named("alice")), Some("outcome")),
        ("none", Some(Actor::named("claude:1")), Some("outcome")),
    ] {
        let mut t = task(json!({"id": "T-1", "status": "in_progress", "review": mode}));
        let result = run(
            &mut t,
            Command::Done,
            &opts(|o| o.note = Some("n".into())),
            agent.as_ref(),
        );
        match outcome {
            None => assert_eq!(result.unwrap_err().code(), 2, "{mode} {agent:?}"),
            Some(kind) => {
                result.unwrap();
                assert_eq!(
                    json!(t)["notes"][0]["kind"],
                    json!(kind),
                    "{mode} {agent:?}"
                );
                assert!(json!(t).get("sprint_review").is_none(), "{mode} {agent:?}");
            }
        }
    }
}

#[test]
fn done_from_an_approved_review_records_who_finished_it_and_no_sprint_review() {
    let mut t = task(json!({
        "id": "T-1", "status": "in_review", "review": "batch", "review_state": "approved"
    }));
    run(
        &mut t,
        Command::Done,
        &CommandOptions::default(),
        Some(&Actor::named("claude:1")),
    )
    .unwrap();
    assert_eq!(json!(t)["completed_by"], json!("claude:1"));
    assert!(json!(t).get("sprint_review").is_none());
}

#[test]
fn skip_without_a_resolution_wont_do_it_and_refuses_a_stray_duplicate_of() {
    let mut t = task(json!({"id": "T-1", "status": "todo"}));
    assert_eq!(
        run(
            &mut t,
            Command::Skip,
            &opts(|o| o.duplicate_of = Some("T-0".into())),
            None
        )
        .unwrap_err()
        .to_string(),
        "--duplicate-of goes with --resolution duplicate"
    );
    run(&mut t, Command::Skip, &CommandOptions::default(), None).unwrap();
    assert!(
        json!(t).get("resolution").is_none(),
        "won't do is the default"
    );
    assert_eq!(json!(t)["notes"][0]["text"], json!("Skipped: None"));
    assert_eq!(json!(t)["skipped_at"], json!("2026-01-01T00:00:00Z"));
}

#[test]
fn a_skip_as_a_duplicate_of_itself_is_refused_before_the_tasks_status() {
    let mut t = task(json!({"id": "T-1", "status": "done"}));
    let error = run(
        &mut t,
        Command::Skip,
        &opts(|o| {
            o.resolution = Some("duplicate".into());
            o.duplicate_of = Some("T-1".into());
        }),
        None,
    )
    .unwrap_err();
    assert_eq!(
        (error.code(), error.to_string()),
        (2, "T-1 can't be a duplicate of itself".to_string())
    );
}

/// A command's arguments are checked as it is made, before any task is looked at (CR-295): each refusal says which
/// option, as `atm task state` and `atm task review` have always said it
#[test]
fn a_commands_arguments_are_refused_as_it_is_made() {
    let long = "x".repeat(atm_common::task::MAX_NOTE + 1);
    let refusal = |result: Result<StatusCommand>| {
        let error = result.unwrap_err();
        assert_eq!(error.code(), 2, "{error}");
        error.to_string()
    };
    assert_eq!(given_note(None).unwrap(), None);
    assert_eq!(given_note(Some("")).unwrap(), None, "empty: none given");
    assert_eq!(
        given_note(Some("n")).unwrap(),
        Some(NoteText::try_from("n").unwrap())
    );
    assert!(given_note(Some(&long)).is_err());
    for name in [None, Some(""), Some("x"), Some("User")] {
        assert_eq!(
            blocked_on(name).unwrap_err().to_string(),
            "--on must be user or agent",
            "{name:?}"
        );
    }
    assert_eq!(blocked_on(Some("agent")).unwrap(), BlockedOn::Agent);
    assert_eq!(blocked_on(Some("user")).unwrap(), BlockedOn::User);
    let why = NoteText::try_from("why").unwrap();
    for (questions, reason, ok) in [
        (vec![], None, false),
        (vec![], Some(NoteText::try_from("").unwrap()), false),
        (vec![], Some(why.clone()), true),
        (vec![Question::try_from("Q?").unwrap()], None, true),
    ] {
        let given = format!("{questions:?} {reason:?}");
        match BlockCause::new(questions, reason) {
            Ok(_) => assert!(ok, "{given}"),
            Err(e) => {
                assert!(!ok, "{given}");
                assert_eq!(
                    e.to_string(),
                    "say what it waits for: --question (repeatable) or --reason"
                );
            }
        }
    }
    for (resolution, of, expected) in [
        (None, None, Ok(SkipResolution::WontDo)),
        (Some(""), None, Ok(SkipResolution::WontDo)),
        (Some("wont_do"), None, Ok(SkipResolution::WontDo)),
        (Some("obsolete"), None, Ok(SkipResolution::Obsolete)),
        (
            Some("duplicate"),
            None,
            Ok(SkipResolution::Duplicate { of: None }),
        ),
        (
            Some("duplicate"),
            Some("T-0"),
            Ok(SkipResolution::Duplicate {
                of: Some(tid("T-0")),
            }),
        ),
        (
            Some("done"),
            None,
            Err("--resolution must be one of wont_do, obsolete, duplicate"),
        ),
        (
            None,
            Some("T-0"),
            Err("--duplicate-of goes with --resolution duplicate"),
        ),
        (
            Some("obsolete"),
            Some("T-0"),
            Err("--duplicate-of goes with --resolution duplicate"),
        ),
    ] {
        let parsed = SkipResolution::parse(resolution, of.map(tid));
        assert_eq!(
            parsed.map_err(|e| e.to_string()),
            expected.map_err(String::from),
            "{resolution:?} {of:?}"
        );
    }
    // A decision that isn't approved says why; an approval needn't; only a review's decisions are decisions
    for command in [Command::RequestChanges, Command::Reject] {
        for reason in [None, Some(NoteText::try_from("").unwrap())] {
            assert_eq!(
                refusal(StatusCommand::decision(command, None, reason)),
                "a review that isn't approved says why: --reason"
            );
        }
        let decided = StatusCommand::decision(command, None, Some(why.clone())).unwrap();
        assert_eq!((decided.command(), decided.reason()), (command, Some(&why)));
    }
    assert_eq!(
        StatusCommand::decision(Command::Approve, None, None).unwrap(),
        StatusCommand::Approve { note: None }
    );
    let error = StatusCommand::decision(Command::Start, None, None).unwrap_err();
    assert_eq!(error.to_string(), "start isn't a review's decision");
}

/// What a command carries, as the records a clone's worktrees share keep it: its reason, its answers, the task a
/// duplicate duplicates
#[test]
fn a_command_says_its_reason_answers_and_duplicate() {
    let why = NoteText::try_from("why").unwrap();
    let answer = Answer::try_from("yes").unwrap();
    let block = StatusCommand::Block {
        on: BlockedOn::User,
        cause: BlockCause::new(Vec::new(), Some(why.clone())).unwrap(),
    };
    let unblock = StatusCommand::Unblock {
        answers: vec![answer.clone()],
        handoff: Some(why.clone()),
    };
    let duplicate = StatusCommand::Skip {
        resolution: SkipResolution::Duplicate {
            of: Some(tid("T-0")),
        },
        reason: Some(why.clone()),
    };
    assert_eq!(block.reason(), Some(&why));
    assert_eq!(unblock.reason(), None, "a handoff isn't a reason");
    assert_eq!(unblock.answers(), [answer]);
    assert_eq!(block.answers(), []);
    assert_eq!(duplicate.duplicate_of(), Some(&tid("T-0")));
    assert_eq!(duplicate.reason(), Some(&why));
    assert_eq!(StatusCommand::Start.duplicate_of(), None);
    for command in Command::ALL {
        let change = change_of(
            command,
            &CommandOptions {
                reason: Some("why".into()),
                waiting_on: Some("user".into()),
                ..CommandOptions::default()
            },
        )
        .unwrap();
        assert_eq!(change.command(), command);
    }
}

#[test]
fn skipping_a_blocked_task_ends_its_block() {
    let mut t = task(json!({
        "id": "T-1", "status": "blocked", "waiting_on": "agent", "questions": ["Q"], "blocked_at": R
    }));
    run(
        &mut t,
        Command::Skip,
        &opts(|o| o.resolution = Some("obsolete".into())),
        None,
    )
    .unwrap();
    assert_eq!(
        json!(t)["blocks"],
        json!([{"from": R, "to": "2026-01-01T00:00:00Z", "on": "agent"}])
    );
    for gone in ["waiting_on", "questions", "blocked_at"] {
        assert!(json!(t).get(gone).is_none(), "{gone}");
    }
    assert_eq!(json!(t)["resolution"], json!("obsolete"));
}

/// ATM-1150: a person finishes a blocked task in one step, its block ended and its questions gone, the outcome noted;
/// an agent waits for the answer, and nothing changes
#[test]
fn a_person_finishes_a_blocked_task_and_an_agent_doesnt() {
    let blocked = || {
        task(json!({
            "id": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Mark it done?"], "blocked_at": R
        }))
    };
    let decided = opts(|o| o.note = Some("Built by T-2.".into()));
    let mut by_person = blocked();
    run(
        &mut by_person,
        Command::Done,
        &decided,
        Some(&Actor::named("alice")),
    )
    .unwrap();
    let done = json!(by_person);
    assert_eq!(done["status"], "done");
    assert_eq!(done["completed_at"], "2026-01-01T00:00:00Z");
    assert_eq!(
        done["blocks"],
        json!([{"from": R, "to": "2026-01-01T00:00:00Z", "on": "user"}])
    );
    for gone in ["waiting_on", "questions", "blocked_at"] {
        assert!(done.get(gone).is_none(), "{gone}");
    }
    assert_eq!(done["notes"][0]["kind"], "outcome");
    assert_eq!(done["notes"][0]["text"], "Built by T-2.");

    let mut by_agent = blocked();
    let before = json!(by_agent);
    let refused = run(
        &mut by_agent,
        Command::Done,
        &decided,
        Some(&Actor::named("claude:1")),
    )
    .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "can't done T-1: it is blocked, waiting on an answer (a person may finish it, or answer it with atm task \
         state T-1 todo --answer …)"
    );
    assert_eq!(json!(by_agent), before, "nothing changed");

    // Nobody named counts as no person
    let mut by_nobody = blocked();
    assert!(run(&mut by_nobody, Command::Done, &decided, None).is_err());
}

#[test]
fn block_with_a_reason_notes_it_and_keeps_who_started_the_work() {
    let mut t = task(json!({"id": "T-1", "status": "in_progress", "started_by": "a"}));
    run(
        &mut t,
        Command::Block,
        &opts(|o| {
            o.waiting_on = Some("agent".into());
            o.reason = Some("needs T-2".into());
        }),
        Some(&Actor::named("a")),
    )
    .unwrap();
    assert_eq!(
        (
            json!(t)["started_by"].clone(),
            json!(t)["questions"].clone(),
            json!(t)["notes"][0]["text"].clone()
        ),
        (json!("a"), json!([]), json!("needs T-2"))
    );
    assert_eq!(json!(t)["blocked_at"], json!("2026-01-01T00:00:00Z"));
}

#[test]
fn unblock_notes_every_question_answered_or_not_and_nothing_when_there_was_none() {
    let mut t = task(json!({"id": "T-1", "status": "blocked", "questions": ["A?", "B?"]}));
    run(
        &mut t,
        Command::Unblock,
        &opts(|o| o.answers = vec!["yes".into()]),
        None,
    )
    .unwrap();
    assert_eq!(
        json!(t)["notes"][0]["text"],
        json!("A? → yes; B? → (no answer)")
    );
    let mut t = task(json!({"id": "T-1", "status": "blocked", "waiting_on": "user"}));
    run(&mut t, Command::Unblock, &CommandOptions::default(), None).unwrap();
    assert!(json!(t).get("notes").is_none());
    assert!(
        json!(t).get("blocks").is_none(),
        "no blocked_at, no interval"
    );
}

#[test]
fn reopen_undoes_the_work_and_notes_why() {
    for status in ["done", "skipped"] {
        let mut t = task(json!({
            "id": "T-1", "status": status, "commit": "abc", "completed_at": "C", "resolution": "obsolete"
        }));
        run(
            &mut t,
            Command::Reopen,
            &opts(|o| o.reason = Some("again".into())),
            None,
        )
        .unwrap();
        assert_eq!(json!(t)["status"], json!("todo"));
        for gone in ["commit", "completed_at", "resolution"] {
            assert!(json!(t).get(gone).is_none(), "{status}: {gone}");
        }
        assert_eq!(json!(t)["notes"][0]["text"], json!("Reopened: again"));
    }
}

#[test]
fn fail_notes_the_reason_given() {
    let mut t = task(json!({"id": "T-1", "status": "in_progress"}));
    run(
        &mut t,
        Command::Fail,
        &opts(|o| o.reason = Some("tests red".into())),
        None,
    )
    .unwrap();
    assert_eq!(
        (
            json!(t)["notes"][0]["kind"].clone(),
            json!(t)["notes"][0]["text"].clone()
        ),
        (json!("failure"), json!("tests red"))
    );
}

#[test]
fn every_text_is_at_most_a_note_long_and_a_refusal_changes_nothing() {
    let long = "x".repeat(atm_common::task::MAX_NOTE + 1);
    let at_limit = "x".repeat(atm_common::task::MAX_NOTE);
    let cases: [(Command, &str, CommandOptions); 5] = [
        (
            Command::Release,
            "in_progress",
            opts(|o| o.note = Some(long.clone())),
        ),
        (
            Command::Fail,
            "in_progress",
            opts(|o| o.reason = Some(long.clone())),
        ),
        (
            Command::Block,
            "todo",
            opts(|o| {
                o.waiting_on = Some("user".into());
                o.questions = vec![long.clone()];
            }),
        ),
        (
            Command::Unblock,
            "blocked",
            opts(|o| o.answers = vec![long.clone()]),
        ),
        (
            Command::Review,
            "in_progress",
            opts(|o| o.note = Some(long.clone())),
        ),
    ];
    for (command, status, options) in cases {
        let mut t = task(json!({"id": "T-1", "status": status}));
        let before = t.clone();
        let error = run(&mut t, command, &options, None).unwrap_err();
        assert_eq!(error.code(), 2, "{}", command.name());
        assert!(
            error.to_string().starts_with("a note is at most 20000"),
            "{error}"
        );
        assert_eq!(t, before, "{}", command.name());
    }
    let mut t = task(json!({"id": "T-1", "status": "in_progress"}));
    run(
        &mut t,
        Command::Release,
        &opts(|o| o.note = Some(at_limit)),
        None,
    )
    .unwrap();
}

#[test]
fn unblock_records_answers_longer_together_than_one_note() {
    let part = "x".repeat(300);
    let mut t = task(json!({"id": "T-1", "status": "blocked", "questions": [part.clone()]}));
    run(
        &mut t,
        Command::Unblock,
        &opts(|o| o.answers = vec![part.clone()]),
        None,
    )
    .unwrap();
    assert_eq!(
        json!(t)["notes"][0]["text"],
        json!(format!("{part} → {part}"))
    );
}

#[test]
fn a_note_atm_words_too_long_is_refused_after_the_kind_and_the_guards() {
    // a reopening's note is its reason with a word before it: a reason at a note's length makes one too long
    let at_limit = "x".repeat(atm_common::task::MAX_NOTE);
    let mut t = task(json!({"id": "T-1", "status": "in_progress"}));
    let error = run(
        &mut t,
        Command::Reopen,
        &opts(|o| o.reason = Some(at_limit.clone())),
        None,
    )
    .unwrap_err();
    assert!(
        error.to_string().starts_with("can't reopen T-1: it is"),
        "the kind first: {error}"
    );
    let mut t = task(json!({"id": "T-1", "status": "done"}));
    let error = run(
        &mut t,
        Command::Reopen,
        &opts(|o| o.reason = Some(at_limit)),
        None,
    )
    .unwrap_err();
    assert!(error.to_string().starts_with("a note is at most 20000"));
    assert_eq!(error.code(), 2);
}

#[test]
fn going_back_to_todo_keeps_or_drops_the_commit() {
    let mut t = task(json!({"id": "T-1", "status": "in_progress", "commit": "abc"}));
    run(
        &mut t,
        Command::Release,
        &CommandOptions {
            note: Some("half".into()),
            ..CommandOptions::default()
        },
        None,
    )
    .unwrap();
    assert_eq!(
        (
            json!(t)["commit"].clone(),
            json!(t)["notes"][0]["kind"].clone()
        ),
        (json!("abc"), json!("handoff"))
    );
    let mut f = task(json!({"id": "T-2", "status": "in_progress", "commit": "abc"}));
    run(&mut f, Command::Fail, &CommandOptions::default(), None).unwrap();
    assert!(f.commit().is_none());
    assert_eq!(json!(f)["notes"][0]["text"], json!("verification failed"));
}
