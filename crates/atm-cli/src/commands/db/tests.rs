//! `atm db` on a project in memory: what the archive moves, keeps and says, what comes back from it, the merge driver
//! on files of the test's own, and what each refuses or would do. The task files' moves (migrate, init) are the
//! store's, through git: the CLI suite's.

use atm_common::Result;
use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, archived_tasks, command, folder, folder_in, folder_with_inbox, nowhere,
    printed, printed_err, stored_tasks,
};
use super::{DbCommand, describe_ids, run};
use crate::commands::{Context, WorkingFolder};

fn db(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    run(command::<DbCommand>(words), ctx, f)?;
    Ok(printed())
}

fn ids(tasks: &Value) -> Vec<&str> {
    tasks
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect()
}

/// T-1 finished long ago, T-2 a day before the test's now, T-3 still to do; T-0 archived, finished.
fn finished() -> WorkingFolder<'static> {
    folder(
        json!([
            {"id": "T-1", "status": "done", "type": "feature", "completed_at": "2025-01-01T00:00:00Z"},
            {"id": "T-2", "status": "done", "type": "feature", "completed_at": "2026-01-01T00:00:00Z"},
            {"id": "T-3", "status": "todo", "type": "feature"}
        ]),
        json!([{"id": "T-0", "status": "done", "type": "feature", "completed_at": "2024-01-01T00:00:00Z"}]),
        json!({}),
    )
}

#[test]
fn the_archive_moves_what_finished_long_enough_ago_and_says_what_it_kept() {
    let mut f = finished();
    let out = db(&mut f, &["archive"], TEXT).unwrap();
    assert!(
        out.starts_with("Archived 1 task(s): T-1. tasks.json is now "),
        "{out}"
    );
    assert!(
        out.ends_with("\nKept 1 finished: T-2 (finished in the last 14 days).\n"),
        "{out}"
    );
    assert_eq!(ids(&stored_tasks(f.project().unwrap())), ["T-2", "T-3"]);
    assert_eq!(ids(&archived_tasks(f.project().unwrap())), ["T-0", "T-1"]);
    // Keeping none, the one finished yesterday goes too
    let all = db(&mut f, &["archive", "--keep-days", "0"], TEXT).unwrap();
    assert!(all.starts_with("Archived 1 task(s): T-2. "), "{all}");
    assert_eq!(
        db(&mut f, &["archive"], TEXT).unwrap(),
        "Nothing to archive.\n"
    );
}

#[test]
fn the_archive_s_dry_run_says_what_it_would_move_and_keep_and_moves_nothing() {
    let mut f = finished();
    assert_eq!(
        db(&mut f, &["archive"], DRY).unwrap(),
        "Would archive 1 task(s): T-1.\nWould keep 1 finished: T-2 (finished in the last 14 days).\n"
    );
    assert_eq!(
        ids(&stored_tasks(f.project().unwrap())),
        ["T-1", "T-2", "T-3"]
    );
    let would: Value = serde_json::from_str(&{
        run(
            command(&["archive"]),
            Context {
                json: true,
                dry_run: true,
            },
            &mut f,
        )
        .unwrap();
        printed()
    })
    .unwrap();
    assert_eq!(would["moved"], json!(["T-1"]));
    assert_eq!(would["dry_run"], json!(true));
    assert_eq!(would["kept"][0]["id"], json!("T-2"));
    assert!(would.get("inbox_moved").is_none(), "{would}");
}

#[test]
fn archived_tasks_come_back_and_a_finished_one_is_said_to_go_again() {
    let mut f = finished();
    assert_eq!(
        db(&mut f, &["unarchive", "T-0"], TEXT).unwrap(),
        "Brought back T-0 from the archive.\nT-0 is finished: the next `atm db archive` moves it back, unless reopened (`atm task state <id> todo --reason …`).\n"
    );
    assert_eq!(archived_tasks(f.project().unwrap()), json!([]));
    assert_eq!(
        ids(&stored_tasks(f.project().unwrap())),
        ["T-1", "T-2", "T-3", "T-0"]
    );
    assert!(db(&mut f, &["unarchive", "T-9"], TEXT).is_err());
    assert_eq!(
        db(&mut nowhere(), &["unarchive", "T-0", "T-1"], DRY).unwrap(),
        "[dry-run] would unarchive T-0, T-1\n"
    );
}

#[test]
fn unarchived_as_json_names_what_came_back_and_what_the_archive_would_take_again() {
    let mut f = folder(
        json!([]),
        json!([
            {"id": "T-0", "status": "done", "type": "feature", "completed_at": "2024-01-01T00:00:00Z"},
            {"id": "T-1", "status": "done", "type": "feature", "completed_at": "2024-01-01T00:00:00Z"}
        ]),
        json!({}),
    );
    let back: Value =
        serde_json::from_str(&db(&mut f, &["unarchive", "T-0", "T-1"], JSON).unwrap()).unwrap();
    assert_eq!(
        back,
        json!({"restored": ["T-0", "T-1"], "moves_back": ["T-0", "T-1"]})
    );
}

/// A whole archive moves the inbox's decided items too, and says so; one brought back by its reference comes back
/// into the inbox
#[test]
fn the_inboxs_decided_items_are_archived_and_brought_back() {
    let item = |id: &str, state: &str| {
        json!({
            "id": id, "text": "x", "state": state, "created_at": "2025-01-01T09:00:00Z",
            "created_by": "Ada", "updated_at": "2025-01-01T09:00:00Z"
        })
    };
    let mut discarded = item("IN-2", "discarded");
    discarded["reason"] = json!("not now");
    discarded["decided_at"] = json!("2025-01-01T10:00:00Z");
    discarded["decided_by"] = json!("Ada");
    let mut f = folder_with_inbox(
        json!([]),
        json!([item("IN-1", "created"), discarded]),
        json!({}),
    );
    assert_eq!(
        db(&mut f, &["archive"], TEXT).unwrap(),
        "Archived 1 inbox item(s): IN-2.\nNothing to archive.\n"
    );
    let back: Value =
        serde_json::from_str(&db(&mut f, &["unarchive", "IN-2"], JSON).unwrap()).unwrap();
    assert_eq!(
        back,
        json!({"restored": [], "moves_back": [], "inbox_restored": ["IN-2"]})
    );
}

/// A sprint whose name can't be one is none to archive
#[test]
fn a_sprint_that_cant_be_one_is_refused() {
    assert_eq!(
        db(&mut finished(), &["archive", "--sprint", "../x"], TEXT)
            .unwrap_err()
            .to_string(),
        "no sprint '../x'"
    );
}

#[test]
fn migrating_needs_task_files_and_a_dry_run_says_what_it_would_do() {
    assert_eq!(
        db(&mut finished(), &["migrate"], TEXT)
            .unwrap_err()
            .to_string(),
        "this project's store has no task files to maintain"
    );
    assert_eq!(
        db(&mut nowhere(), &["migrate"], DRY).unwrap(),
        "[dry-run] would move tasks.json into .agentic-task-manager/ and set up the folder\n"
    );
}

#[test]
fn init_refuses_a_meta_file_that_isnt_an_object_and_a_dry_run_does_nothing() {
    assert_eq!(
        db(&mut nowhere(), &["init"], DRY).unwrap(),
        "[dry-run] would give tasks.json a meta.id and register the merge driver\n"
    );
    let dir = TestDir::new();
    dir.with_file("meta.json", "[1]");
    assert_eq!(
        db(
            &mut folder_in(&dir, json!([])),
            &["init", "--meta-file", "meta.json"],
            TEXT
        )
        .unwrap_err()
        .to_string(),
        "meta.json must hold a JSON object: the meta keys to set"
    );
}

#[test]
fn the_merge_driver_keeps_both_sides_and_names_the_edits_that_conflict() {
    let version =
        |name: &str| json!({"meta": {}, "tasks": [{"id": "T-1", "name": name}]}).to_string();
    let dir = TestDir::new();
    dir.with_file("base", version("a"));
    dir.with_file("ours", version("a"));
    dir.with_file("theirs", version("b"));
    dir.with_file("ours2", version("c"));
    let mut f = folder_in(&dir, json!([]));
    let merge = |f: &mut WorkingFolder, ours: &str| {
        run(command(&["merge-driver", "base", ours, "theirs"]), TEXT, f).unwrap()
    };
    assert_eq!(merge(&mut f, "ours"), 0);
    assert_eq!(printed_err(), "");
    assert_eq!(merge(&mut f, "ours2"), 1);
    let err = printed_err();
    assert!(
        err.starts_with(
            "atm: tasks.json has conflicting edits (this branch's version was kept):\n  "
        ),
        "{err}"
    );
    // As JSON, the edits kept; the file named when git says which
    assert_eq!(
        run(
            command(&[
                "merge-driver",
                "base",
                "ours2",
                "theirs",
                ".agentic-task-manager/tasks.json"
            ]),
            JSON,
            &mut f
        )
        .unwrap(),
        1
    );
    // Both streams at once: asking for one takes the other too
    let (out, err) = crate::output::printed();
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(answer["conflicts"].as_array().map(Vec::len), Some(1));
    assert!(
        err.starts_with("atm: .agentic-task-manager/tasks.json has conflicting edits"),
        "{err}"
    );
}

#[test]
fn ids_are_said_up_to_a_limit_and_the_rest_counted() {
    assert_eq!(describe_ids(&["T-1", "T-2"], 12), "T-1, T-2");
    assert_eq!(
        describe_ids(&["T-1", "T-2", "T-3"], 2),
        "T-1, T-2 and 1 more"
    );
}
