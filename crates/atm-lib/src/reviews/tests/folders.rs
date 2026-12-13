//! A decision checked on a project in a folder of the test's own, its task file as written; the flows through git are
//! the integration tests in `tests/reviews/` (ATM-711).

use std::path::Path;

use atm_common::ProjectAddress;
use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use crate::project::Project;
use crate::runtime::MemoryRuntime;

/// A project in git with tasks T-1 and T-2 (in progress, `blocker`), as `actor`.
fn project(root: &Path, actor: &str) -> Project {
    let tasks = json!({
        "meta": { "project": "Reviews", "review": "blocker" },
        "tasks": [
            { "id": "T-1", "name": "One", "type": "feature", "status": "in_progress", "started_by": "claude:1" },
            { "id": "T-2", "name": "Two", "type": "feature", "status": "in_progress" },
        ]
    });
    std::fs::create_dir_all(root.join(".agentic-task-manager")).unwrap();
    std::fs::write(
        root.join(".agentic-task-manager/tasks.json"),
        tasks.to_string(),
    )
    .unwrap();
    reopen(root, actor)
}

/// The project in `root`, opened in an atm of memory parts (its state folder in `root`), as `actor`.
fn reopen(root: &Path, actor: &str) -> Project {
    MemoryRuntime::default()
        .with_state_dir(root)
        .runtime()
        .open_project(&ProjectAddress::of_folder(root), false)
        .unwrap()
        .with_actor(Some(actor.into()))
}

/// ATM-670 (audit R7): a decision is checked against every task it changes before the review records it
#[test]
fn a_decision_is_checked_on_every_task_before_anything_is_written() {
    use crate::state::test_support::plain;
    use crate::state::{Command, StatusCommand};
    let dir = TestDir::new();
    project(dir.path(), "Hakan");
    let file = dir.path().join(".agentic-task-manager/tasks.json");
    let mut tasks: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    tasks["tasks"][1]["status"] = json!("in_review");
    tasks["tasks"][1]["review_state"] = json!("waiting");
    std::fs::write(&file, tasks.to_string()).unwrap();
    let before = std::fs::read_to_string(&file).unwrap();
    let p = reopen(dir.path(), "Hakan");
    let ids = crate::reviews::test_support::tids(&["T-1", "T-2"]);
    // A change its review's state doesn't allow (sent back without a rejection): refused, naming the task in review
    // it can't reach
    let refused = super::super::check_decision(&p, &ids, &plain(Command::Drop)).unwrap_err();
    assert!(
        refused
            .to_string()
            .starts_with("the decision can't reach T-2, so it isn't recorded"),
        "{refused}"
    );
    // A decision, fine; T-1, in progress, is left as it is
    let changes = StatusCommand::RequestChanges {
        reason: "CR-1 round 1: 1 open comment".try_into().unwrap(),
    };
    let approve = plain(Command::Approve);
    super::super::check_decision(&p, &ids, &changes).unwrap();
    super::super::check_decision(&p, &ids, &approve).unwrap();
    // Checking writes nothing
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    // An unknown task is named
    let missing =
        super::super::check_decision(&p, &crate::reviews::test_support::tids(&["T-9"]), &approve)
            .unwrap_err();
    assert_eq!(missing.to_string(), "no task T-9");
}
