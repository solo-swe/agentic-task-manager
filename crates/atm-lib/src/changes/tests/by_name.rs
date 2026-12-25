use serde_json::{Value, json};

use super::super::change_task_status;
use super::super::test_support::{field, held, project_read_by_name, records, sid, tid};
use crate::Project;
use crate::state::test_support::plain;
use crate::state::{Command, StatusCommand};

fn by_name(tasks: &Value, actor: &str, claims: &Value) -> Project {
    project_read_by_name(tasks, &json!([]), actor, claims)
}

#[test]
fn start_and_done_read_their_tasks_by_name_and_say_what_is_ready() {
    let mut p = by_name(
        &json!([
            {"id": "T-1", "status": "todo", "review": "none"},
            {"id": "T-2", "status": "todo", "dependencies": ["T-1"]},
            {"id": "T-3", "status": "todo", "dependencies": ["T-1", "T-4"]},
            {"id": "T-4", "status": "todo"},
            {"id": "T-5", "status": "todo"}
        ]),
        "claude:a",
        &json!({}),
    );
    let started = change_task_status(&mut p, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(started.previous, Some(sid("todo")));
    assert!(records(&p, "claims").contains_key("T-1"));
    assert_eq!(field(&p, "T-1", "status"), json!("in_progress"));
    let ok = StatusCommand::Done {
        note: Some("ok".try_into().unwrap()),
        commit: None,
    };
    let done = change_task_status(&mut p, &ok, &tid("T-1"), None).unwrap();
    assert_eq!(done.unblocked, ["T-2"]);
    assert_eq!(field(&p, "T-1", "status"), json!("done"));
    for other in ["T-2", "T-3", "T-4", "T-5"] {
        assert_eq!(field(&p, other, "status"), json!("todo"), "{other}");
        assert_eq!(field(&p, other, "updated_at"), Value::Null, "{other}");
    }
}

#[test]
fn a_task_another_agent_holds_is_taken_over_through_its_change_set() {
    let tasks = json!([
        {"id": "T-1", "status": "in_progress", "started_by": "alice", "review": "none"},
        {"id": "T-2", "status": "todo"}
    ]);
    let claims = json!({"T-1": held("T-1", "alice", "main", 600)});
    for (change, status, claimed_by) in [
        (plain(Command::Start), "in_progress", Some("bob")),
        (plain(Command::Done), "done", None),
        (plain(Command::Release), "todo", None),
    ] {
        let command = change.command();
        let mut bob = by_name(&tasks, "bob", &claims);
        change_task_status(&mut bob, &change, &tid("T-1"), None)
            .unwrap_or_else(|e| panic!("{command:?}: {e}"));
        assert_eq!(field(&bob, "T-1", "status"), json!(status), "{command:?}");
        let holder = records(&bob, "claims")
            .get("T-1")
            .map(|c| c["agent"].clone());
        assert_eq!(holder, claimed_by.map(|by| json!(by)), "{command:?}");
    }
}

#[test]
fn an_expired_claim_on_another_task_is_dropped_as_a_task_is_started() {
    let tasks = json!([
        {"id": "T-1", "status": "todo"},
        {"id": "T-2", "status": "in_progress", "started_by": "alice"}
    ]);
    let claims = json!({"T-2": held("T-2", "alice", "main", -10)});
    let mut bob = by_name(&tasks, "bob", &claims);
    let started = change_task_status(&mut bob, &plain(Command::Start), &tid("T-1"), None).unwrap();
    assert_eq!(started.expired.len(), 1);
    assert_eq!(started.expired[0].task(), Some(&tid("T-2")));
    assert!(!records(&bob, "claims").contains_key("T-2"));
    assert!(records(&bob, "claims").contains_key("T-1"));
}
