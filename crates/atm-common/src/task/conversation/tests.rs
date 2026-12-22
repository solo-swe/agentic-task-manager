//! A task's conversation: threads started and replied to, issues ticked, unticked and resolved, who may resolve one,
//! who an open issue waits on, and what is refused.

use serde_json::{Value, json};

use super::*;

const REQUESTER: &str = "Hakan Serce";
const AGENT: &str = "claude:aaaa1111";
const OTHER_AGENT: &str = "claude:bbbb2222";

fn at(minute: u32) -> Instant {
    Instant::parse(&format!("2026-05-01T08:{minute:02}:00Z")).unwrap()
}

fn task(stored: Value) -> Task {
    serde_json::from_value(stored).unwrap()
}

/// A task its requester created
fn requested() -> Task {
    task(json!({"id": "T-1", "created_by": REQUESTER}))
}

fn text(t: &str) -> CommentText {
    CommentText::try_from(t).unwrap()
}

fn id(text: &str) -> CommentId {
    CommentId::parse(text).unwrap()
}

/// `by` says `said` on `task`: a new thread, or a reply to `reply_to`, ticking `issue` when it says
fn say(
    task: &mut Task,
    by: &str,
    said: &str,
    reply_to: Option<&str>,
    issue: Option<bool>,
) -> Result<CommentId> {
    let actor = Actor::named(by);
    let minute = u32::try_from(task.comments().count()).unwrap();
    task.add_comment(NewComment {
        text: text(said),
        reply_to: reply_to.map(id),
        issue,
        by: Some(&actor),
        at: at(minute),
        from_project: None,
    })
}

fn resolve(task: &mut Task, thread: &str, by: &str) -> Result<()> {
    task.resolve_thread(&id(thread), Some(&Actor::named(by)), at(59))
}

#[test]
fn a_comment_id_is_c_and_a_number_from_one() {
    for good in ["c1", "c12"] {
        assert_eq!(CommentId::parse(good).unwrap().as_str(), good);
    }
    for bad in ["", "c", "c0", "c01", "r1", "C1", "c-1", "c1x"] {
        assert!(CommentId::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(CommentId::numbered(7).to_string(), "c7");
}

#[test]
fn a_comment_says_something_and_at_most_its_limit() {
    for blank in ["", "  \n "] {
        assert!(CommentText::try_from(blank).is_err());
    }
    assert!(CommentText::try_from("x".repeat(MAX_COMMENT).as_str()).is_ok());
    let long = CommentText::try_from("é".repeat(MAX_COMMENT + 1).as_str())
        .unwrap_err()
        .to_string();
    assert!(
        long.contains("at most 20000 characters (this one has 20001)"),
        "{long}"
    );
}

#[test]
fn threads_are_started_and_replied_to_in_order_with_the_next_ids() {
    let mut t = requested();
    assert_eq!(t.threads(), []);
    assert_eq!(
        say(&mut t, REQUESTER, "First?", None, None).unwrap(),
        id("c1")
    );
    assert_eq!(
        say(&mut t, AGENT, "Second", None, Some(true)).unwrap(),
        id("c2")
    );
    assert_eq!(
        say(&mut t, AGENT, "Re first", Some("c1"), None).unwrap(),
        id("c3")
    );
    let threads = t.threads();
    let shape: Vec<(&str, Vec<&str>)> = threads
        .iter()
        .map(|th| {
            (
                th.id.as_str(),
                th.comments.iter().filter_map(Comment::text).collect(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        [("c1", vec!["First?", "Re first"]), ("c2", vec!["Second"])]
    );
    assert_eq!(threads[0].started_by.as_deref(), Some(REQUESTER));
    assert!(
        !threads[0].issue && !threads[0].open,
        "no tick: a discussion"
    );
    assert!(threads[1].issue && threads[1].open);
    // As stored: each entry with its ID, who, when; a reply names its thread
    assert_eq!(
        json!(t)["comments"][2],
        json!({"id": "c3", "at": "2026-05-01T08:02:00Z", "by": AGENT, "reply_to": "c1", "text": "Re first"})
    );
}

#[test]
fn a_reply_to_a_thread_the_task_doesnt_have_is_refused_and_nothing_written() {
    let mut t = requested();
    say(&mut t, REQUESTER, "First", None, None).unwrap();
    say(&mut t, REQUESTER, "Reply", Some("c1"), None).unwrap();
    for missing in ["c9", "c2"] {
        let refused = say(&mut t, AGENT, "x", Some(missing), None).unwrap_err();
        assert_eq!(
            refused.to_string(),
            format!("no thread {missing} on this task")
        );
    }
    assert_eq!(t.comments().count(), 2);
}

#[test]
fn the_latest_tick_decides_an_issue_and_a_resolution_closes_it_until_ticked_again() {
    let mut t = requested();
    say(&mut t, AGENT, "Which one?", None, Some(true)).unwrap();
    say(&mut t, REQUESTER, "Not an issue", Some("c1"), Some(false)).unwrap();
    assert!(!t.thread(&id("c1")).unwrap().issue, "unticked by a reply");
    say(&mut t, REQUESTER, "Well, it is", Some("c1"), Some(true)).unwrap();
    say(
        &mut t,
        AGENT,
        "a reply saying nothing of it",
        Some("c1"),
        None,
    )
    .unwrap();
    let open = t.thread(&id("c1")).unwrap();
    assert!(open.issue && open.open);
    resolve(&mut t, "c1", REQUESTER).unwrap();
    let resolved = t.thread(&id("c1")).unwrap();
    assert!(resolved.issue && !resolved.open);
    assert_eq!(
        (resolved.resolved_by.as_deref(), resolved.resolved_at),
        (Some(REQUESTER), Some(at(59)))
    );
    assert_eq!(resolved.comments.len(), 4, "the resolution isn't a comment");
    assert_eq!(
        json!(t)["comments"][4],
        json!({"id": "c5", "at": "2026-05-01T08:59:00Z", "by": REQUESTER, "reply_to": "c1", "resolved": true})
    );
    // Ticked again: open again
    say(&mut t, AGENT, "Back again", Some("c1"), Some(true)).unwrap();
    let reopened = t.thread(&id("c1")).unwrap();
    assert!(reopened.open && reopened.resolved_by.is_none());
}

#[test]
fn only_an_open_issue_is_resolved() {
    let mut t = requested();
    say(&mut t, AGENT, "Just saying", None, None).unwrap();
    say(&mut t, AGENT, "Question", None, Some(true)).unwrap();
    resolve(&mut t, "c2", AGENT).unwrap();
    for (thread, why) in [
        ("c1", "c1 is a discussion: it has nothing to resolve"),
        ("c2", "c2 is resolved already"),
        ("c7", "no thread c7 on this task"),
    ] {
        assert_eq!(
            resolve(&mut t, thread, REQUESTER).unwrap_err().to_string(),
            why
        );
    }
    assert_eq!(t.comments().count(), 3, "a refusal writes nothing");
}

/// Whoever started it, or a person; an agent never resolves another's
#[test]
fn who_may_resolve_an_issue() {
    let cases = [
        (REQUESTER, REQUESTER, true),
        (REQUESTER, "Someone Else", true),
        (REQUESTER, AGENT, false),
        (AGENT, AGENT, true),
        (AGENT, OTHER_AGENT, false),
        (AGENT, REQUESTER, true),
    ];
    for (started, resolver, may) in cases {
        let mut t = requested();
        say(&mut t, started, "Issue", None, Some(true)).unwrap();
        let resolved = resolve(&mut t, "c1", resolver);
        assert_eq!(resolved.is_ok(), may, "{started} resolved by {resolver}");
        if !may {
            assert_eq!(
                resolved.unwrap_err().to_string(),
                format!("only whoever started c1 ({started}) or a person resolves it")
            );
        }
    }
    // No one named (a person at the machine): may
    let mut t = requested();
    say(&mut t, AGENT, "Issue", None, Some(true)).unwrap();
    assert!(t.resolve_thread(&id("c1"), None, at(9)).is_ok());
}

/// An open issue started by someone other than the requester waits on the requester; one the requester started, on
/// the project; discussions and resolved issues on no one
#[test]
fn who_an_open_issue_waits_on() {
    let mut t = requested();
    say(&mut t, AGENT, "Question for you", None, Some(true)).unwrap();
    say(&mut t, REQUESTER, "Mine, for the project", None, Some(true)).unwrap();
    say(&mut t, AGENT, "Just a discussion", None, None).unwrap();
    say(&mut t, AGENT, "Resolved", None, Some(true)).unwrap();
    resolve(&mut t, "c4", AGENT).unwrap();
    let waits: Vec<Option<WaitingOn>> = t.threads().iter().map(|th| th.waiting_on).collect();
    assert_eq!(
        waits,
        [
            Some(WaitingOn::Requester),
            Some(WaitingOn::Project),
            None,
            None
        ]
    );
    assert_eq!(
        t.issues_waiting_on(),
        [WaitingOn::Requester, WaitingOn::Project]
    );
    // A task with no requester named: every open issue waits on the requester
    let mut unnamed = task(json!({"id": "T-2"}));
    say(&mut unnamed, REQUESTER, "Issue", None, Some(true)).unwrap();
    assert_eq!(unnamed.issues_waiting_on(), [WaitingOn::Requester]);
    assert_eq!(
        serde_json::to_value(&t.threads()[0]).unwrap()["waiting_on"],
        json!("requester")
    );
}

#[test]
fn a_conversation_written_elsewhere_reads_as_far_as_it_can() {
    let t = task(json!({"id": "T-1", "comments": [
        {"id": "c1", "text": "first", "by": "a"},
        {"text": "no id"},
        {"id": "c2", "reply_to": "c9", "text": "to no thread"},
        {"id": "c3", "resolved": true},
        {"id": "c4", "reply_to": "c1", "text": "ok", "issue": "yes", "from_project": "abcd1234"},
        "not a comment"
    ]}));
    let threads = t.threads();
    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].comments.len(), 2);
    let reply = &threads[0].comments[1];
    assert_eq!(reply.issue(), None, "a tick that isn't one says nothing");
    assert_eq!(reply.from_project().unwrap().as_str(), "abcd1234");
    assert_eq!(reply.thread(), Some(&id("c1")));
    assert_eq!(threads[0].comments[0].thread(), Some(&id("c1")));
    // The next ID is after the highest, whatever was read
    let mut t = t;
    assert_eq!(say(&mut t, AGENT, "next", None, None).unwrap(), id("c5"));
}

#[test]
fn a_comment_from_another_project_says_which() {
    let mut t = requested();
    let agent = Actor::named(AGENT);
    t.add_comment(NewComment {
        text: text("From afar"),
        reply_to: None,
        issue: Some(true),
        by: Some(&agent),
        at: at(1),
        from_project: Some(ProjectReference::parse("abcd1234").unwrap()),
    })
    .unwrap();
    assert_eq!(json!(t)["comments"][0]["from_project"], json!("abcd1234"));
    assert!(may_resolve(&t.threads()[0], Some(&agent)));
}
