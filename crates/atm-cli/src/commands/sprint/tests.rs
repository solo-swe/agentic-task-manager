//! The sprint commands on a project in memory: what each prints, as text and as JSON, for each case it has; what a
//! refusal or a dry run leaves. What a close carries or a move allows is atm-lib's to test.

use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, folder, meta_now, nowhere, printed, printed_json, stored_tasks,
};
use super::{NONE_ACTIVE, SprintCommand, run};
use crate::commands::WorkingFolder;

fn sprints(meta: Value) -> WorkingFolder<'static> {
    folder(json!([]), json!([]), meta)
}

fn close(name: &str, carry_to: Option<&str>, new_name: Option<&str>) -> SprintCommand {
    SprintCommand::Close {
        name: name.into(),
        carry_to: carry_to.map(String::from),
        new_name: new_name.map(String::from),
        reviewed: false,
        agent: None,
    }
}

fn delete(name: &str, move_to: Option<&str>) -> SprintCommand {
    SprintCommand::Delete {
        name: name.into(),
        move_to: move_to.map(String::from),
        force: false,
        agent: None,
    }
}

fn moving(ids: &[&str], to: Option<&str>) -> SprintCommand {
    SprintCommand::Move {
        ids: ids.iter().map(|i| (*i).to_string()).collect(),
        to: to.map(String::from),
        agent: None,
    }
}

#[test]
fn the_list_says_how_to_add_a_sprint_or_list_the_closed_ones_and_always_shows_the_backlog() {
    let mut none = folder(
        json!([{"id": "T-1", "status": "todo"}]),
        json!([]),
        json!({}),
    );
    run(SprintCommand::List { all: false }, TEXT, &mut none).unwrap();
    let out = printed();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], "No sprints yet: atm sprint add creates one.");
    assert!(
        lines[1].starts_with("backlog") && lines[1].contains("1 task "),
        "{out}"
    );
    assert!(lines[1].ends_with("(atm sprint backlog)"), "{out}");
    let mut closed = sprints(json!({"sprints": [{"id": "Old", "state": "closed"}]}));
    run(SprintCommand::List { all: false }, TEXT, &mut closed).unwrap();
    assert!(
        printed().starts_with("No open sprints (--all lists the closed ones).\n"),
        "the closed one is hidden"
    );
}

#[test]
fn the_list_shows_each_sprint_with_its_counts_and_an_open_ones_goal_under_it() {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "done", "sprint": "Now"},
            {"id": "T-2", "status": "todo", "sprint": "Now"},
            {"id": "T-3", "status": "todo"}
        ]),
        json!([]),
        json!({"sprints": [
            {"id": "Old", "state": "closed", "goal": "never shown"},
            {"id": "Now", "state": "active", "goal": "ship it", "release": "1.0", "due": "2026-02-01"},
            {"id": "Next", "goal": ""}
        ]}),
    );
    run(SprintCommand::List { all: true }, TEXT, &mut f).unwrap();
    let out = printed();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 5, "{out}");
    assert!(
        lines[0].starts_with("Old") && lines[0].contains("closed"),
        "{out}"
    );
    assert!(
        lines[1].starts_with("Now") && lines[1].contains("active"),
        "{out}"
    );
    assert!(
        lines[1].contains("1.0") && lines[1].contains("due 2026-02-01"),
        "{out}"
    );
    assert!(
        lines[1].contains("2 tasks") && lines[1].contains("done 1 · todo 1"),
        "{out}"
    );
    assert_eq!(lines[2], "  ship it");
    assert!(
        lines[3].starts_with("Next") && lines[3].contains("planned"),
        "{out}"
    );
    assert!(
        lines[4].starts_with("backlog") && lines[4].contains("1 task "),
        "{out}"
    );
    run(SprintCommand::List { all: false }, JSON, &mut f).unwrap();
    let listed = printed_json();
    assert_eq!(listed["backlog"], json!(1));
    assert_eq!(listed["sprints"].as_array().unwrap().len(), 2);
}

#[test]
fn adding_says_the_sprint_s_name_or_prints_it() {
    let add = |name: Option<&str>| SprintCommand::Add {
        name: name.map(String::from),
        goal: None,
        release: None,
        due: None,
        after: None,
        agent: None,
    };
    let mut f = sprints(json!({}));
    run(add(Some("S1")), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Added the sprint “S1” (planned).\n");
    run(add(Some("S2")), JSON, &mut f).unwrap();
    assert_eq!(printed_json()["id"], json!("S2"));
    run(add(None), DRY, &mut nowhere()).unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would add the sprint (a generated name)\n"
    );
}

#[test]
fn an_edit_says_what_changed_or_that_nothing_did() {
    let edit = |goal: Option<&str>| SprintCommand::Edit {
        name: "S".into(),
        goal: goal.map(String::from),
        release: None,
        due: None,
        agent: None,
    };
    let mut f = sprints(json!({"sprints": [{"id": "S"}]}));
    run(edit(None), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "S: nothing changed\n");
    run(edit(Some("ship it")), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "S: changed goal\n");
    run(edit(Some("ship it")), JSON, &mut f).unwrap();
    assert_eq!(printed_json()["goal"], json!("ship it"));
    run(edit(None), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would edit the sprint S\n");
}

#[test]
fn a_rename_says_how_many_tasks_and_reports_follow_it() {
    let rename = |from: &str, to: &str| SprintCommand::Rename {
        name: from.into(),
        new: to.into(),
        agent: None,
    };
    let mut f = folder(
        json!([{"id": "T-1", "sprint": "S"}, {"id": "T-2", "sprint": "S"}]),
        json!([{"id": "T-0", "sprint": "S"}]),
        json!({"sprints": [
            {"id": "S"},
            {"id": "Old", "state": "closed", "report": {"done": [], "carried": [], "added": [], "to": "S"}},
            {"id": "Empty"}
        ]}),
    );
    run(rename("S", "T"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Renamed the sprint “S” to “T”: 3 tasks (1 archived) and 1 sprint report follow it.\n"
    );
    run(rename("Empty", "E"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Renamed the sprint “Empty” to “E”: 0 tasks follow it.\n"
    );
    run(rename("T", "U"), JSON, &mut f).unwrap();
    assert_eq!(
        printed_json(),
        json!({"from": "T", "to": "U", "tasks": 2, "archived": 1, "reports": 1})
    );
}

#[test]
fn starting_says_the_sprint_is_active() {
    let start = |name: &str| SprintCommand::Start {
        name: name.into(),
        agent: None,
    };
    let mut f = sprints(json!({"sprints": [{"id": "S"}]}));
    run(start("S"), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "The sprint “S” is now active.\n");
    let mut g = sprints(json!({"sprints": [{"id": "S"}]}));
    run(start("S"), JSON, &mut g).unwrap();
    assert_eq!(printed_json()["state"], json!("active"));
    assert!(run(start("Gone"), TEXT, &mut g).is_err());
    assert_eq!(printed(), "");
}

#[test]
fn closing_says_what_was_done_carried_and_added_and_that_none_is_active_after_the_active_one() {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "done", "sprint": "S"},
            {"id": "T-2", "status": "todo", "sprint": "S"},
            {"id": "T-3", "status": "todo", "sprint": "S",
             "sprint_history": [{"sprint": "S", "from": "2026-01-05T00:00:00Z"}]}
        ]),
        json!([]),
        json!({"sprints": [{"id": "S", "state": "active", "start": "2026-01-01T00:00:00Z"}]}),
    );
    run(close("S", Some("new"), Some("Later")), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        format!(
            "Closed the sprint “S”: 1 done, 2 carried to “Later” (new, planned) (T-2, T-3), 1 added mid-sprint.\n{NONE_ACTIVE}\n"
        )
    );
    assert_eq!(
        stored_tasks(f.project().unwrap())[1]["sprint"],
        json!("Later")
    );
}

#[test]
fn closing_a_planned_sprint_to_the_backlog_says_so_and_with_json_prints_the_sprints() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "sprint": "S"}]),
        json!([]),
        json!({"sprints": [{"id": "S"}, {"id": "Empty"}]}),
    );
    run(close("S", Some("backlog"), None), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Closed the sprint “S”: 0 done, 1 carried to the backlog (T-1).\n"
    );
    run(close("Empty", None, None), JSON, &mut f).unwrap();
    let closed = printed_json();
    assert_eq!(closed["sprint"]["id"], json!("Empty"));
    assert_eq!(closed["created"], Value::Null);
}

#[test]
fn a_refused_close_prints_nothing_and_writes_nothing() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "sprint": "S"}]),
        json!([]),
        json!({"sprints": [{"id": "S", "state": "active"}]}),
    );
    assert!(run(close("S", None, None), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
    assert_eq!(
        meta_now(&mut f)["sprints"],
        json!([{"id": "S", "state": "active"}])
    );
}

#[test]
fn deleting_says_where_its_tasks_went_and_that_none_is_active_after_the_active_one() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "sprint": "S"}, {"id": "T-2", "status": "todo", "sprint": "A"}]),
        json!([]),
        json!({"sprints": [{"id": "S"}, {"id": "A", "state": "active"}, {"id": "B"}, {"id": "Empty"}]}),
    );
    run(delete("S", None), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Deleted the sprint “S” (planned): 1 task moved to the backlog (T-1).\n"
    );
    run(delete("A", Some("B")), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        format!("Deleted the sprint “A” (active): 1 task moved to “B” (T-2).\n{NONE_ACTIVE}\n")
    );
    run(delete("Empty", None), JSON, &mut f).unwrap();
    assert_eq!(
        printed_json(),
        json!({"deleted": "Empty", "state": "planned", "moved": [], "to": "backlog"})
    );
}

/// A sprint with nothing to carry or move says only that it closed or went; one whose tasks wait for the sprint
/// review says how many in the list
#[test]
fn an_empty_sprint_closes_and_goes_with_nothing_more_said_and_the_list_counts_the_review() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "done", "sprint": "S", "sprint_review": "pending"}]),
        json!([]),
        json!({"sprints": [{"id": "S", "state": "planned"}, {"id": "E", "state": "planned"}]}),
    );
    run(SprintCommand::List { all: false }, TEXT, &mut f).unwrap();
    let listed = printed();
    assert!(
        listed.contains("done 1 · 1 waiting for the sprint review"),
        "{listed}"
    );
    run(close("E", None, None), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Closed the sprint “E”: 0 done.\n");
    run(delete("E", None), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Deleted the sprint “E” (closed).\n");
}

/// Each command that changes a sprint says what it would do in a dry run, and opens no project
#[test]
fn each_change_says_what_it_would_do_in_a_dry_run() {
    let rename = SprintCommand::Rename {
        name: "S".into(),
        new: "T".into(),
        agent: None,
    };
    let start = SprintCommand::Start {
        name: "S".into(),
        agent: None,
    };
    for (command, would) in [
        (rename, "rename the sprint S to T"),
        (start, "start the sprint S"),
        (close("S", None, None), "close the sprint S"),
        (delete("S", None), "delete the sprint S"),
    ] {
        run(command, DRY, &mut nowhere()).unwrap();
        assert_eq!(printed(), format!("[dry-run] would {would}\n"));
    }
}

#[test]
fn a_move_without_to_is_refused_as_a_usage_error_before_the_project_is_opened() {
    assert_eq!(
        run(moving(&["T-1"], None), TEXT, &mut nowhere())
            .unwrap_err()
            .to_string(),
        "Missing option '--to'."
    );
    run(moving(&["T-1", "T-2"], Some("S")), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would move T-1, T-2 to S\n");
}

#[test]
fn a_move_says_where_each_task_went_or_that_it_was_there_already() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "sprint": "S"}, {"id": "T-2", "status": "todo"}]),
        json!([]),
        json!({"sprints": [{"id": "S"}]}),
    );
    run(moving(&["T-1", "T-2"], Some("backlog")), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "T-1: S -> backlog\nT-2: already in backlog\n");
    run(moving(&["T-2"], Some("S")), JSON, &mut f).unwrap();
    let moved = printed_json();
    assert_eq!(moved[0]["id"], json!("T-2"));
    assert_eq!(moved[0]["to"], json!("S"));
}

#[test]
fn the_backlog_says_it_is_empty_or_lists_its_tasks_with_their_count() {
    let mut empty = folder(
        json!([{"id": "T-1", "status": "todo", "sprint": "S"}]),
        json!([]),
        json!({"sprints": [{"id": "S"}]}),
    );
    run(SprintCommand::Backlog { all: false }, TEXT, &mut empty).unwrap();
    assert_eq!(printed(), "The backlog is empty.\n");
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "todo", "name": "Open"},
            {"id": "T-2", "status": "done", "name": "Finished"}
        ]),
        json!([]),
        json!({}),
    );
    run(SprintCommand::Backlog { all: false }, TEXT, &mut f).unwrap();
    let out = printed();
    assert!(out.contains("T-1") && out.contains("Open"), "{out}");
    assert!(
        !out.contains("T-2"),
        "a finished task only with --all: {out}"
    );
    run(SprintCommand::Backlog { all: true }, JSON, &mut f).unwrap();
    let rows = printed_json();
    assert_eq!(rows.as_array().unwrap().len(), 2);
    assert_eq!(rows[0]["id"], json!("T-1"));
}

#[test]
fn a_command_names_its_actor_with_agent() {
    let mut f = sprints(json!({}));
    let add = SprintCommand::Add {
        name: Some("S".into()),
        goal: None,
        release: None,
        due: None,
        after: None,
        agent: Some("codex:b".into()),
    };
    run(add, TEXT, &mut f).unwrap();
    assert_eq!(
        f.project().unwrap().actor().map(ToString::to_string),
        Some("codex:b".into())
    );
}
