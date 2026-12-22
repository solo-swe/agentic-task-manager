//! Waiting on the reviews in an atm whose clock is the test's: `review wait` and `review watch` told of a person's
//! comment made while they wait (the clock's scripted event), or at the end of their time with nothing, at once, as
//! text and as JSON, with the exit code each gives.

use atm_common::test_dir::TestDir;
use atm_common::{Clock, FixedClock};
use atm_lib::reviews::{
    self, Actor, Anchor, NewReview, NewRound, Patch, ReviewStore, RoundKind, Status,
};
use serde_json::{Value, json};

use super::super::super::test_project::{
    AGENT, JSON, TEXT, command, printed, printed_err, review_folder_on_clock,
};
use super::super::{ReviewCommand, run};
use crate::commands::{Context, WorkingFolder};

const PERSON: &str = "Hakan Serce";

/// The agent's T-1 under review in CR-1, which the agent opened; the runtime's clock
fn reviewed(dir: &TestDir) -> (WorkingFolder<'_>, std::sync::Arc<FixedClock>) {
    let tasks = json!([
        {"id": "T-1", "name": "One", "type": "feature", "status": "in_review", "started_by": AGENT}
    ]);
    let (mut f, clock) = review_folder_on_clock(dir, tasks);
    reviews::store(f.project().unwrap())
        .unwrap()
        .create_review(NewReview {
            title: "The change".into(),
            summary: String::new(),
            tasks: vec![atm_common::TaskHandle::parse("T-1").unwrap()],
            author: Some(Actor::from(AGENT)),
            reviewers: vec![Actor::from(PERSON)],
            baseline: None,
            status: Status::Waiting,
            first: NewRound {
                kind: RoundKind::Files,
                submodule: None,
                files: Vec::new(),
                patch: Patch(String::new()),
                by: Actor::from(AGENT),
                note: None,
            },
        })
        .unwrap();
    (f, clock)
}

/// While the clock waits next, the person comments on the whole of CR-1
fn person_comments_meanwhile(f: &mut WorkingFolder, clock: &FixedClock, body: &str) {
    let project = f.project().unwrap();
    let given = project.review_store();
    let id = reviews::store(project)
        .unwrap()
        .review(&reviews::ReviewRef("CR-1".into()))
        .unwrap()
        .identity()
        .id
        .clone();
    let body = body.to_string();
    clock.meanwhile(move || {
        given
            .lock()
            .unwrap()
            .add_comment(&id, Anchor::default(), &body, &Actor::from(PERSON))
            .unwrap();
    });
}

/// The exit code and what it printed
fn listen(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> (u8, String) {
    let code =
        run(command::<ReviewCommand>(words), ctx, f).unwrap_or_else(|e| panic!("{words:?}: {e}"));
    (code, printed())
}

#[test]
fn a_wait_whose_time_is_up_says_nothing_came_with_exit_code_3() {
    let dir = TestDir::new();
    let (mut f, clock) = reviewed(&dir);
    let wait = ["wait", "CR-1", "--for", "decision", "--timeout", "10m"];
    assert_eq!(
        listen(&mut f, &wait, TEXT),
        (3, "CR-1: nothing yet (the time is up)\n".into())
    );
    assert_eq!(
        clock.now().to_string(),
        "2026-01-02T03:14:05Z",
        "its whole time passed"
    );
    let (code, out) = listen(&mut f, &wait, JSON);
    assert_eq!(code, 3);
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!({"review": "CR-1", "timed_out": true})
    );
}

#[test]
fn a_wait_is_told_of_a_persons_comment_on_the_whole_review() {
    let dir = TestDir::new();
    let (mut f, clock) = reviewed(&dir);
    person_comments_meanwhile(&mut f, &clock, "Why this way?");
    let (code, out) = listen(&mut f, &["wait", "CR-1"], TEXT);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("CR-1 · waiting · The change · T-1\n  "),
        "{out}"
    );
    assert!(out.contains("Why this way?"), "{out}");
    person_comments_meanwhile(&mut f, &clock, "And this?");
    let (code, out) = listen(&mut f, &["wait", "CR-1"], JSON);
    let heard: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        (code, &heard["comments"][0]["body"]),
        (0, &json!("And this?"))
    );
}

#[test]
fn a_watch_with_once_ends_on_what_it_told_or_with_exit_code_3() {
    let dir = TestDir::new();
    let (mut f, clock) = reviewed(&dir);
    // Nothing: its time is up
    run(
        command(&["watch", "--once", "--timeout", "30s"]),
        TEXT,
        &mut f,
    )
    .map_or_else(|e| panic!("{e}"), |code| assert_eq!(code, 3));
    assert_eq!(
        printed_err(),
        format!("Watching the reviews for {AGENT}'s work.\n")
    );
    // The person's comment while it waits: told, a line each
    person_comments_meanwhile(&mut f, &clock, "Why?");
    let (code, out) = listen(&mut f, &["watch", "--once"], TEXT);
    assert_eq!(code, 0);
    assert!(out.contains("Why?") && out.ends_with('\n'), "{out}");
    person_comments_meanwhile(&mut f, &clock, "And?");
    let (code, out) = listen(&mut f, &["watch", "--once"], JSON);
    let heard: Value = serde_json::from_str(out.trim_end()).unwrap();
    assert_eq!((code, &heard["body"]), (0, &json!("And?")));
}

#[test]
fn a_watch_without_once_runs_until_its_time_and_one_since_a_time_tells_what_came_after_it() {
    let dir = TestDir::new();
    let (mut f, clock) = reviewed(&dir);
    person_comments_meanwhile(&mut f, &clock, "Why?");
    let (code, out) = listen(&mut f, &["watch", "--timeout", "1m"], TEXT);
    assert_eq!(code, 0);
    assert!(out.contains("Why?"), "{out}");
    // Told already; since a time before it, told again
    let (code, out) = listen(
        &mut f,
        &[
            "watch",
            "--once",
            "--since",
            "2000-01-01T00:00:00Z",
            "--timeout",
            "1s",
        ],
        TEXT,
    );
    assert_eq!(code, 0);
    assert!(out.contains("Why?"), "{out}");
    assert!(run(command(&["watch", "--since", "soon"]), TEXT, &mut f).is_err());
    assert!(run(command(&["watch", "--timeout", "never"]), TEXT, &mut f).is_err());
}

/// A wait on a review there is none of, and a watch whose reviews can't be read: refused, with why
#[test]
fn a_wait_on_no_review_and_a_watch_on_reviews_it_cant_read_are_refused() {
    let dir = TestDir::new();
    let (mut f, _) = reviewed(&dir);
    assert!(run(command(&["wait", "CR-9"]), TEXT, &mut f).is_err());
    let unreadable = TestDir::new();
    let mut f = super::super::super::test_project::project_folder_in(&unreadable);
    unreadable.with_file(".agentic-task-manager/tasks.json", r#"{"tasks": []}"#);
    unreadable.with_file(".agentic-task-manager/reviews", "not a folder");
    assert!(
        run(
            command(&["watch", "--once", "--timeout", "1s"]),
            TEXT,
            &mut f
        )
        .is_err(),
        "{}",
        printed_err()
    );
}

/// What came while no watch ran is unread: listed until read, a line each, as text or as JSON
#[test]
fn the_inbox_lists_what_is_unread_until_it_is_read() {
    let dir = TestDir::new();
    let (mut f, clock) = reviewed(&dir);
    // Its first read: from now
    assert_eq!(
        listen(&mut f, &["inbox"], TEXT).1,
        "Nothing unread about your work.\n"
    );
    person_comments_meanwhile(&mut f, &clock, "Why?");
    clock.pause(std::time::Duration::ZERO);
    let peeked = listen(&mut f, &["inbox", "--peek"], TEXT).1;
    assert!(
        peeked.contains("Why?") && peeked.ends_with('\n'),
        "{peeked}"
    );
    let read = listen(&mut f, &["inbox"], JSON).1;
    let line: Value = serde_json::from_str(read.trim_end()).unwrap();
    assert_eq!(line["body"], json!("Why?"));
    assert_eq!(listen(&mut f, &["inbox"], JSON).1, "", "read");
}

/// `review adopt` (ATM-1156): the review is yours, said with whom it was taken from; again, it is refused; with
/// `--orphaned` and nothing left, said so; JSON lists what it took
#[test]
fn adopt_takes_a_review_over_and_says_whom_from() {
    let dir = TestDir::new();
    let (mut f, _clock) = reviewed(&dir);
    // The agent has run atm here (its inbox read), so it is known to be away
    listen(&mut f, &["inbox"], TEXT);
    let adopt = ["adopt", "CR-1", "--agent", PERSON];
    assert_eq!(
        listen(&mut f, &adopt, TEXT).1,
        format!("CR-1 is yours now (taken over from {AGENT}, told when it next runs atm)\n")
    );
    let again = run(command::<ReviewCommand>(&adopt), TEXT, &mut f).unwrap_err();
    assert_eq!(again.to_string(), "CR-1 is yours already");
    assert_eq!(
        listen(&mut f, &["adopt", "--orphaned", "--agent", PERSON], TEXT).1,
        "No open review is left with no one listening.\n"
    );
    // A person's review isn't orphaned: they act on it themselves
    let (code, out) = listen(&mut f, &["adopt", "--orphaned"], JSON);
    assert_eq!(code, 0);
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), json!([]));
    // Taken back by the agent, as JSON: whom from
    let (_, out) = listen(&mut f, &["adopt", "CR-1"], JSON);
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        json!([{"review": "CR-1", "from": {"kind": "person", "actor": PERSON}}])
    );
}

#[test]
fn adoption_lines_say_whether_the_last_worker_listens() {
    use atm_lib::review_listen::ReviewListener;
    use atm_lib::reviews::{Adoption, ReviewRef};
    let line = |from| {
        super::adoption_line(&Adoption {
            review: ReviewRef("CR-7".into()),
            from,
        })
    };
    let agent = || Actor::from("claude:1");
    assert_eq!(line(ReviewListener::NoOne), "CR-7 is yours now");
    assert_eq!(
        line(ReviewListener::Watching(agent())),
        "CR-7 is yours now (taken over from claude:1, who still listens: told now)"
    );
    assert_eq!(
        line(ReviewListener::Elsewhere(agent())),
        "CR-7 is yours now (taken over from claude:1, not known here: told once the review reaches it)"
    );
    assert_eq!(
        line(ReviewListener::Person(Actor::from(PERSON))),
        format!("CR-7 is yours now (taken over from {PERSON})")
    );
}

/// Claude Code's hook: what is unread for the session its input names is its answer, once, as context for the agent;
/// an input that isn't a hook's, or an event the hook isn't for, gets no answer, with exit code 0 always
#[test]
fn the_hook_answers_what_is_unread_for_its_session() {
    let dir = TestDir::new();
    let (f, clock) = reviewed(&dir);
    let input = json!({"session_id": "a", "hook_event_name": "PostToolUse"}).to_string();
    let mut f = f.given_input(&input);
    assert_eq!(
        listen(&mut f, &["inbox"], TEXT).1,
        "Nothing unread about your work.\n"
    );
    person_comments_meanwhile(&mut f, &clock, "Why?");
    clock.pause(std::time::Duration::ZERO);
    let (code, answer) = listen(&mut f, &["inbox", "--hook"], TEXT);
    let answer: Value = serde_json::from_str(answer.trim_end()).unwrap();
    let context = answer["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(code == 0 && context.contains("Why?"), "{answer}");
    assert_eq!(
        listen(&mut f, &["inbox", "--hook"], TEXT),
        (0, String::new()),
        "read"
    );
    // Named by --agent, or without a session: the agent atm names here; nothing unread for either
    for (input, words) in [
        (
            r#"{"session_id": "a", "hook_event_name": "Stop"}"#,
            &["inbox", "--hook", "--agent", AGENT][..],
        ),
        (r#"{"hook_event_name": "Stop"}"#, &["inbox", "--hook"][..]),
    ] {
        let (f, _) = reviewed(&dir);
        let mut f = f.given_input(input);
        assert_eq!(listen(&mut f, words, TEXT), (0, String::new()), "{input}");
    }
    // A project that can't be opened (its settings name a store atm doesn't know), or reviews that can't be read: no
    // answer
    let unopened = TestDir::new();
    unopened.with_file(".agentic-task-manager/config", "store = cloud\n");
    let unreadable = TestDir::new();
    unreadable.with_file(".agentic-task-manager/tasks.json", r#"{"tasks": []}"#);
    unreadable.with_file(".agentic-task-manager/reviews", "not a folder");
    for dir in [&unopened, &unreadable] {
        let f = super::super::super::test_project::project_folder_in(dir);
        let mut f = f.given_input(r#"{"hook_event_name": "Stop"}"#);
        assert_eq!(
            listen(&mut f, &["inbox", "--hook"], TEXT),
            (0, String::new())
        );
    }
    for input in [
        "",
        "not JSON",
        r#"{"session_id": "a", "hook_event_name": "SessionStart"}"#,
    ] {
        let (f, _) = reviewed(&dir);
        let mut f = f.given_input(input);
        assert_eq!(
            listen(&mut f, &["inbox", "--hook"], TEXT),
            (0, String::new()),
            "{input}"
        );
    }
}
