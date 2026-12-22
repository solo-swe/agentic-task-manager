//! A task's conversation through the project: who writes, who resolves, what is written in one change, and what is
//! refused without writing.

use serde_json::{Value, json};

use super::super::test_support::{field, project_with, tid};
use super::{CommentRequest, comment_on_task, resolve_task_thread};
use crate::project::Project;

const PERSON: &str = "Hakan Serce";
const AGENT: &str = "claude:aaaa1111";

/// T-1 to do (created by the person), T-0 archived, in a collection given by `meta`, worked on by `actor`
fn project_as(actor: &str, meta: &Value) -> Project {
    project_with(
        &json!([{"id": "T-1", "status": "todo", "created_by": PERSON}]),
        &json!([{"id": "T-0", "status": "done"}]),
        meta,
        &json!({}),
        actor,
        "main",
    )
}

fn said(text: &str) -> CommentRequest {
    CommentRequest {
        text: text.into(),
        ..CommentRequest::default()
    }
}

#[test]
fn a_comment_starts_a_thread_or_replies_as_the_projects_actor_and_is_written() {
    let mut p = project_as(AGENT, &json!({}));
    let first = comment_on_task(
        &mut p,
        &tid("T-1"),
        &CommentRequest {
            issue: Some(true),
            ..said("Which way?")
        },
    )
    .unwrap();
    assert_eq!(first.comment.as_str(), "c1");
    let reply = comment_on_task(
        &mut p,
        &tid("T-1"),
        &CommentRequest {
            reply_to: Some("c1".into()),
            ..said("This way")
        },
    )
    .unwrap();
    assert_eq!(reply.comment.as_str(), "c2");
    let stored = field(&p, "T-1", "comments");
    assert_eq!(
        stored,
        json!([
            {"id": "c1", "at": "2026-05-01T08:00:00Z", "by": AGENT, "text": "Which way?", "issue": true},
            {"id": "c2", "at": "2026-05-01T08:00:00Z", "by": AGENT, "reply_to": "c1", "text": "This way"}
        ])
    );
    assert_eq!(field(&p, "T-1", "updated_by"), json!(AGENT));
    assert_eq!(json!(reply.task)["comments"], stored);
}

#[test]
fn an_issue_is_resolved_by_whoever_started_it_or_a_person_never_another_agent() {
    let mut p = project_as(PERSON, &json!({}));
    let issue = CommentRequest {
        issue: Some(true),
        ..said("Decide this")
    };
    comment_on_task(&mut p, &tid("T-1"), &issue).unwrap();
    let mut p = p.with_actor(Some(AGENT.into()));
    let refused = resolve_task_thread(&mut p, &tid("T-1"), "c1")
        .unwrap_err()
        .to_string();
    assert_eq!(
        refused,
        format!("only whoever started c1 ({PERSON}) or a person resolves it")
    );
    assert_eq!(
        field(&p, "T-1", "comments").as_array().unwrap().len(),
        1,
        "nothing written"
    );
    // An agent resolves its own
    comment_on_task(&mut p, &tid("T-1"), &issue).unwrap();
    assert!(resolve_task_thread(&mut p, &tid("T-1"), "c2").is_ok());
    // A person, any
    let mut p = p.with_actor(Some(PERSON.into()));
    let resolved = resolve_task_thread(&mut p, &tid("T-1"), "c1").unwrap();
    assert!(resolved.threads().iter().all(|t| !t.open));
}

#[test]
fn an_unknown_or_archived_task_a_bad_thread_or_text_is_refused_and_nothing_written() {
    let mut p = project_as(AGENT, &json!({}));
    let refused = |p: &mut Project, id: &str, request: &CommentRequest| {
        comment_on_task(p, &tid(id), request)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(refused(&mut p, "T-9", &said("x")), "no task T-9");
    assert!(refused(&mut p, "T-0", &said("x")).contains("archive"));
    assert_eq!(
        refused(&mut p, "T-1", &said(" ")),
        "a comment says something"
    );
    let reply = |to: &str| CommentRequest {
        reply_to: Some(to.into()),
        ..said("x")
    };
    assert_eq!(
        refused(&mut p, "T-1", &reply("c1")),
        "no thread c1 on this task"
    );
    assert!(refused(&mut p, "T-1", &reply("r1")).contains("a comment's ID is c<number>"));
    assert!(resolve_task_thread(&mut p, &tid("T-1"), "nope").is_err());
    assert!(resolve_task_thread(&mut p, &tid("T-9"), "c1").is_err());
    assert_eq!(field(&p, "T-1", "comments"), Value::Null);
}

/// The inbox's policy lets anyone write in an item's conversation, as its thread always has
#[test]
fn an_agent_writes_in_an_inbox_items_conversation() {
    let mut p = project_as(AGENT, &json!({"collection": "inbox"}));
    let made = comment_on_task(&mut p, &tid("T-1"), &said("Seen it")).unwrap();
    assert_eq!(made.comment.as_str(), "c1");
}

#[test]
fn a_comment_from_another_project_records_which() {
    let mut p = project_as(AGENT, &json!({}));
    let request = CommentRequest {
        from_project: Some(atm_common::ProjectReference::parse("abcd1234").unwrap()),
        ..said("From afar")
    };
    comment_on_task(&mut p, &tid("T-1"), &request).unwrap();
    assert_eq!(
        field(&p, "T-1", "comments")[0]["from_project"],
        json!("abcd1234")
    );
}
