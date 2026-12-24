use atm_lib::commit_location::CommitLocation;
use atm_lib::tasks::{Dependency, TaskDetails};
use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, archived_tasks, command, folder, printed, stored_tasks,
};
use super::{TaskCommand, TaskGroup, TaskRow, count_line, render_task, run};
use crate::commands::WorkingFolder;
use crate::output::Palette;

fn task(f: &mut WorkingFolder, words: &[&str], ctx: crate::commands::Context) -> String {
    run(command::<TaskCommand>(words), ctx, f).unwrap();
    printed()
}

/// What the command printed, read as JSON.
fn task_json(f: &mut WorkingFolder, words: &[&str], ctx: crate::commands::Context) -> Value {
    serde_json::from_str(&task(f, words, ctx)).expect("JSON printed")
}

fn three() -> WorkingFolder<'static> {
    folder(
        json!([
            {"id": "T-1", "name": "Base", "status": "done", "type": "feature", "labels": ["api", "ui"]},
            {"id": "T-2", "name": "Next", "status": "todo", "type": "feature", "dependencies": ["T-1"], "sprint": "S"},
            {"id": "T-3", "name": "Later", "status": "todo", "type": "bugfix", "dependencies": ["T-2"]}
        ]),
        json!([{"id": "T-0", "name": "Old", "status": "done", "type": "feature"}]),
        json!({"sprints": [{"id": "S", "state": "active"}]}),
    )
}

#[test]
fn the_list_is_a_line_a_task_and_their_count_by_status_or_says_none_match() {
    let mut f = three();
    let out = task(&mut f, &["list"], TEXT);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4, "{out}");
    assert_eq!(
        lines[0].split_whitespace().collect::<Vec<_>>(),
        ["T-1", "done", "P2", "Base", "api,", "ui"]
    );
    assert_eq!(lines[3], "3 tasks: 1 done, 2 todo");
    assert_eq!(
        task(&mut f, &["list", "--status", "blocked"], TEXT),
        "No tasks match.\n"
    );
    assert_eq!(
        task(&mut f, &["list", "--archived"], TEXT).lines().last(),
        Some("1 task: 1 done")
    );
    // A task without an ID, in a project without keys: shown as None
    let mut f = folder(
        json!([{"name": "Nameless", "status": "todo", "type": "feature"}]),
        json!([]),
        json!({}),
    );
    let out = task(&mut f, &["list"], TEXT);
    assert!(out.starts_with("None  todo"), "{out}");
}

/// `atm task [--collection C] …` as clap reads it after `atm`.
fn group(words: &[&str]) -> Result<TaskGroup, String> {
    #[derive(clap::Parser)]
    struct Line {
        #[command(flatten)]
        group: TaskGroup,
    }
    <Line as clap::Parser>::try_parse_from(std::iter::once("task").chain(words.iter().copied()))
        .map(|line| line.group)
        .map_err(|e| e.to_string())
}

/// ADR-019: `--collection inbox`, before or after the command's name, runs it on the inbox's tasks, as the inbox's
/// policy allows (an agent adds none); without it, on the project's tasks; a collection there isn't is refused
#[test]
fn a_task_command_runs_on_the_collection_it_names() {
    let mut f = three();
    for words in [
        ["--collection", "inbox", "list"],
        ["list", "--collection", "inbox"],
    ] {
        let mut on_inbox = three();
        group(&words).unwrap().run(TEXT, &mut on_inbox).unwrap();
        assert_eq!(printed(), "No tasks match.\n", "{words:?}");
    }
    group(&["list"]).unwrap().run(TEXT, &mut f).unwrap();
    assert_eq!(printed().lines().last(), Some("3 tasks: 1 done, 2 todo"));
    let refused = group(&["--collection", "inbox", "add", "--name", "Later"])
        .unwrap()
        .run(TEXT, &mut f)
        .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "only a person may add a task in the inbox"
    );
    let unknown = group(&["--collection", "ideas", "list"]).unwrap_err();
    assert!(
        unknown.contains("\"ideas\" isn't a collection (tasks, inbox)"),
        "{unknown}"
    );
    assert!(group(&["list"]).unwrap().is_list());
    assert!(!group(&["deps", "T-1"]).unwrap().is_list());
}

#[test]
fn the_list_as_json_is_the_rows_and_derived_is_each_task_in_full() {
    let mut f = three();
    assert_eq!(
        task_json(&mut f, &["list", "--ready"], JSON),
        json!([{"id": "T-2", "status": "todo", "kind": "todo", "sprint": "S", "priority": "P2", "labels": [], "name": "Next"}])
    );
    let views = task_json(&mut f, &["list", "--derived", "--sprint", "S"], TEXT);
    assert_eq!(views.as_array().map(Vec::len), Some(1), "{views}");
    assert_eq!(views[0]["task"]["id"], json!("T-2"));
    assert_eq!(views[0]["derived"]["kind"], json!("todo"));
    let snapshot = task_json(&mut f, &["list", "--derived", "--tolerant"], TEXT);
    assert!(
        snapshot.get("bytes").is_none(),
        "without its size: {snapshot}"
    );
    assert!(snapshot["tasks"].is_array(), "{snapshot}");
}

#[test]
fn the_count_line_counts_by_status_in_the_order_they_first_come() {
    let tasks: Vec<atm_common::Task> = [
        json!({"id": "T-1", "status": "in_progress"}),
        json!({"id": "T-2", "status": "done"}),
        json!({"id": "T-3", "status": "in_progress"}),
        json!({"id": "T-4"}),
    ]
    .into_iter()
    .map(|t| serde_json::from_value(t).unwrap())
    .collect();
    let p2 = priority("P2");
    let rows: Vec<TaskRow> = tasks.iter().map(|t| TaskRow::of(t, None, &p2)).collect();
    assert_eq!(count_line(&rows[..3]), "3 tasks: 2 in progress, 1 done");
    assert_eq!(count_line(&rows[1..2]), "1 task: 1 done");
    // A task without a status counts as `None`
    assert_eq!(count_line(&rows[3..]), "1 task: 1 None");
}

#[test]
fn details_show_each_task_in_full_and_as_json_say_which_are_archived() {
    let mut f = three();
    let out = task(&mut f, &["details", "T-2", "T-0"], TEXT);
    assert!(
        out.starts_with("T-2  Next\n  todo · S · feature · P2\n"),
        "{out}"
    );
    assert!(
        out.contains("\n\nT-0  Old\n  done · backlog · archived · feature · P2"),
        "{out}"
    );
    let tasks = task_json(&mut f, &["details", "T-2", "T-0"], JSON);
    assert_eq!(tasks[0].get("archived"), None);
    assert_eq!(tasks[1]["archived"], json!(true));
    assert!(run(command(&["details", "T-9"]), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
}

/// ATM-1245: details list a task's latest revisions where the store keeps its history, by who wrote them; asked for on
/// a store that keeps none, they say so plainly
#[test]
fn details_list_a_tasks_latest_revisions_where_its_store_keeps_them() {
    use atm_common::revision_history::{RevisionField, RevisionName, TaskRevision};
    let revision = |name: &str, by: &str, at: &str, changed: Option<&[&str]>| TaskRevision {
        name: RevisionName::of(name),
        author: Some(atm_common::Actor::named(by)),
        at: atm_common::Instant::parse(at),
        changed: changed.map(|fields| fields.iter().map(|f| RevisionField::of(*f)).collect()),
    };
    let list = json!([{"id": "T-1", "name": "One", "status": "todo", "type": "feature"}]);
    let history = vec![(
        "T-1",
        vec![
            revision(
                "3",
                "claude:0f56a916",
                "2026-12-24T09:00:00Z",
                Some(&["status", "started_at"]),
            ),
            revision("2", "Ada", "2026-12-23T08:00:00Z", Some(&["name"])),
            revision("1", "Ada", "2026-12-22T07:00:00Z", None),
        ],
    )];
    let mut f = super::super::test_project::folder_with_history(list.clone(), history.clone());
    let out = task(&mut f, &["details", "T-1"], TEXT);
    let shown = out.split("  history\n").nth(1).expect(&out);
    assert_eq!(
        shown,
        "    2026-12-24T09:00:00Z  claude:0f56a916  status, started_at\n    \
         2026-12-23T08:00:00Z  Ada  name\n    2026-12-22T07:00:00Z  Ada  fields unknown\n"
    );
    let out = task(&mut f, &["details", "T-1", "--history", "1"], TEXT);
    assert!(out.ends_with("--history <N> lists more\n"), "{out}");
    let json = task_json(&mut f, &["details", "T-1", "--history", "2"], JSON);
    assert_eq!(json[0]["history"]["revisions"][1]["author"], json!("Ada"));
    assert_eq!(json[0]["history"]["more"], json!(true));
    // A store that keeps none: nothing unless asked for, then said plainly; no history in the JSON
    let mut plain = folder(list, json!([]), json!({}));
    assert!(!task(&mut plain, &["details", "T-1"], TEXT).contains("history"));
    assert!(
        task(&mut plain, &["details", "T-1", "--history", "3"], TEXT)
            .ends_with(&format!("{}\n", super::NO_HISTORY))
    );
    assert_eq!(
        task_json(&mut plain, &["details", "T-1"], JSON)[0].get("history"),
        None
    );
}

/// ATM-1244: undo takes a task's last change back and redo makes it again, each saying which change it was
#[test]
fn undo_and_redo_say_which_change_they_took_back_or_made_again() {
    let mut f = three();
    task(&mut f, &["edit", "T-3", "--name", "Renamed"], TEXT);
    assert_eq!(task(&mut f, &["undo", "T-3"], TEXT), "Undid T-3's edit\n");
    assert_eq!(
        stored_tasks(f.project().unwrap())[2]["name"],
        json!("Later")
    );
    let redone = task_json(&mut f, &["redo", "T-3"], JSON);
    assert_eq!(redone["change"], json!({"kind": "edit"}));
    assert_eq!(redone["task"]["name"], json!("Renamed"));
    assert_eq!(
        task(&mut f, &["undo", "T-3"], DRY),
        "[dry-run] would undo T-3's last change\n"
    );
    assert_eq!(
        stored_tasks(f.project().unwrap())[2]["name"],
        json!("Renamed")
    );
    // Nothing of T-1 to undo
    assert!(run(command(&["undo", "T-1"]), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
}

#[test]
fn deps_say_what_a_task_waits_for_and_what_waits_for_it() {
    let mut f = three();
    assert_eq!(
        task(&mut f, &["deps", "T-2"], TEXT),
        "T-2 waits for: T-1 (done)\nT-2 is waited on by: T-3 (todo)\n"
    );
    assert_eq!(
        task(&mut f, &["deps", "T-1"], TEXT),
        "T-1 waits for: nothing\nT-1 is waited on by: T-2 (todo)\n"
    );
    let deps = task_json(&mut f, &["deps", "T-3"], JSON);
    assert_eq!(deps["waits_for"][0]["id"], json!("T-2"));
    assert_eq!(deps["waited_on_by"], json!([]));
}

#[test]
fn delete_says_what_it_deleted_from_where_and_a_dry_run_or_a_refusal_deletes_nothing() {
    let mut f = three();
    assert_eq!(
        task(&mut f, &["delete", "T-3"], DRY),
        "[dry-run] would delete T-3\n"
    );
    assert_eq!(
        stored_tasks(f.project().unwrap()).as_array().map(Vec::len),
        Some(3)
    );
    // T-2 is waited on by T-3
    assert!(run(command(&["delete", "T-2"]), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
    assert_eq!(
        task(&mut f, &["delete", "T-3", "T-0"], TEXT),
        "Deleted T-3 Later\nDeleted T-0 Old (from the archive)\n"
    );
    assert_eq!(
        stored_tasks(f.project().unwrap()).as_array().map(Vec::len),
        Some(2)
    );
    assert_eq!(archived_tasks(f.project().unwrap()), json!([]));
    assert_eq!(
        task_json(&mut f, &["delete", "T-2"], JSON)["deleted"][0]["key"],
        json!("T-2")
    );
}

fn priority(id: &str) -> atm_common::PriorityId {
    atm_common::PriorityId::parse(id).unwrap()
}

fn done() -> atm_common::StatusId {
    atm_common::StatusId::parse("done").unwrap()
}

fn view(task: Value) -> TaskDetails {
    TaskDetails {
        task: serde_json::from_value::<atm_common::Task>(task).expect("a task is an object"),
        archived: false,
        priority: priority("P2"),
        started_by: None,
        dependencies: Vec::new(),
        related: Vec::new(),
        duplicated_by: Vec::new(),
        made_from: Vec::new(),
        made_into: Vec::new(),
        commit_location: None,
    }
}

fn location(branch: Option<&str>, in_base: bool, release: Option<&str>) -> CommitLocation {
    CommitLocation {
        commit: atm_common::CommitSha::parse("abc1234").unwrap(),
        branch: branch.map(|b| atm_common::BranchName::parse(b).unwrap()),
        base: atm_common::BranchName::main(),
        in_base,
        release: release.map(|r| atm_common::TagName::parse(r).unwrap()),
    }
}

/// Where its work is, as a line under its commit (ATM-1165): by branch and base, with its PR and release
#[test]
fn a_tasks_work_is_shown_by_branch_base_pull_request_and_release() {
    let cases = [
        (
            json!({"id": "T-1", "commit": "abc1234"}),
            location(Some("fast"), false, None),
            "on fast, not in main yet",
        ),
        (
            json!({"id": "T-1", "commit": "abc1234", "pr": {"number": 7}}),
            location(Some("fast"), false, None),
            "on fast, not in main yet · PR #7 open",
        ),
        (
            json!({"id": "T-1", "commit": "abc1234", "pr": {"number": 7},
                   "merged_at": "2026-12-20T10:00:00Z"}),
            location(None, true, Some("v0.52.0")),
            "in main · PR #7 merged · released in v0.52.0",
        ),
        (
            json!({"id": "T-1", "commit": "abc1234"}),
            location(None, false, None),
            "on no branch, not in main",
        ),
    ];
    for (task, at, line) in cases {
        let mut shown = view(task);
        shown.commit_location = Some(at);
        let text = render(&shown);
        let work = text
            .lines()
            .find(|l| l.trim_start().starts_with("work"))
            .unwrap_or_else(|| panic!("no work line in {text}"));
        assert_eq!(work.trim_start().trim_start_matches("work").trim(), line);
    }
    // Without a location (no commit, or one this clone hasn't): no line
    assert!(!render(&view(json!({"id": "T-1", "commit": "abc1234"}))).contains("work"));
}

fn render(v: &TaskDetails) -> String {
    render_task(v, &Palette::default())
}

/// What it was made from and into, the project that left it, and its conversation: each thread with its state, then
/// its comments
#[test]
fn a_tasks_sources_and_conversation_are_shown_in_its_details() {
    let mut shown = view(json!({
        "id": "T-2", "name": "Two", "created_by": "Hakan", "from_project": "abcd1234",
        "comments": [
            {"id": "c1", "at": "2026-05-01T08:00:00Z", "by": "claude:a", "text": "Which?", "issue": true},
            {"id": "c2", "at": "2026-05-01T08:01:00Z", "by": "Hakan", "reply_to": "c1", "text": "This\none"},
            {"id": "c3", "at": "2026-05-01T08:02:00Z", "by": "Hakan", "text": "Mine", "issue": true},
            {"id": "c4", "at": "2026-05-01T08:03:00Z", "by": "Hakan", "reply_to": "c3", "resolved": true},
            {"id": "c5", "at": "2026-05-01T08:04:00Z", "by": "Hakan", "text": "FYI", "from_project": "ATM"},
            {"id": "c6", "at": "2026-05-01T08:05:00Z", "by": "Hakan", "text": "Open, mine", "issue": true}
        ]
    }));
    shown.made_from = vec!["IN-3".into()];
    shown.made_into = vec!["T-5".into()];
    let text = render(&shown);
    for line in [
        "made from     IN-3",
        "made into     T-5",
        "from project  abcd1234",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    let conversation = text.split("  conversation\n").nth(1).unwrap();
    assert_eq!(
        conversation,
        [
            "    c1  open issue, waiting on the requester",
            "      c1  2026-05-01T08:00:00Z  claude:a",
            "        Which?",
            "      c2  2026-05-01T08:01:00Z  Hakan",
            "        This",
            "        one",
            "    c3  resolved by Hakan",
            "      c3  2026-05-01T08:02:00Z  Hakan",
            "        Mine",
            "    c5  discussion",
            "      c5  2026-05-01T08:04:00Z  Hakan (from ATM)",
            "        FYI",
            "    c6  open issue",
            "      c6  2026-05-01T08:05:00Z  Hakan",
            "        Open, mine",
        ]
        .join("\n")
    );
    // None: no section
    assert!(!render(&view(json!({"id": "T-1"}))).contains("conversation"));
}

#[test]
fn a_listed_tasks_row_has_its_key_twice_with_task_keys_and_its_pr_only_with_one() {
    let keyed = serde_json::from_value::<atm_common::Task>(json!({
        "id": "u1", "key": "ATM-1", "name": "One", "status": "done", "sprint": "S1", "labels": ["api"],
        "pr": {"number": 3}, "merged_at": "2026-05-01T08:00:00Z"
    }))
    .unwrap();
    assert_eq!(
        serde_json::to_string(&TaskRow::of(
            &keyed,
            Some(atm_common::Kind::Done),
            &priority("P1")
        ))
        .unwrap(),
        r#"{"id":"u1","label":"ATM-1","status":"done","kind":"done","sprint":"S1","priority":"P1","labels":["api"],"name":"One","pr":{"number":3},"merged_at":"2026-05-01T08:00:00Z","key":"ATM-1"}"#
    );
    // Before task keys, an unknown status and no name: no label or key, and nulls and empties where it has nothing
    let bare =
        serde_json::from_value::<atm_common::Task>(json!({"id": "T-1", "status": "odd"})).unwrap();
    assert_eq!(
        json!(TaskRow::of(&bare, None, &priority("P2"))),
        json!({"id": "T-1", "status": "odd", "kind": null, "sprint": null, "priority": "P2", "labels": [], "name": ""})
    );
    // A pull request not merged yet: its merge time is there, null
    let open = serde_json::from_value::<atm_common::Task>(
        json!({"id": "T-2", "status": "todo", "pr": {"number": 4}}),
    )
    .unwrap();
    let row = json!(TaskRow::of(&open, None, &priority("P2")));
    assert_eq!(
        (&row["pr"], row.get("merged_at")),
        (&json!({"number": 4}), Some(&Value::Null))
    );
}

#[test]
fn a_task_in_full_its_facts_in_a_column_then_its_description_and_notes() {
    let mut v = view(json!({
        "id": "T-1", "name": "One", "type": "feature", "status": "done", "labels": ["api"],
        "description": "First line.\nSecond line.", "started_at": "2026-05-01T08:00:00Z",
        "completed_at": "2026-05-01T08:30:00Z", "completed_by": "alice", "commit": "abc1234", "files": ["src/a.ts"],
        "notes": [{"at": "2026-05-01T08:30:00Z", "by": "alice", "kind": "outcome", "text": "Shipped `src/b.ts`"}]
    }));
    v.priority = priority("P1");
    v.started_by = Some("alice".into());
    // Its files: those listed, then those its text mentions
    assert_eq!(
        render(&v),
        "T-1  One\n  done · backlog · feature · P1\n\n  labels     api\n  files      src/a.ts\n             src/b.ts\n  \
         started    2026-05-01T08:00:00Z by alice\n  completed  2026-05-01T08:30:00Z by alice\n  commit     abc1234\n\n  \
         description\n    First line.\n    Second line.\n\n  notes\n    2026-05-01T08:30:00Z  outcome  alice\n      \
         Shipped `src/b.ts`"
    );
}

/// ATM-900: a start and a done name the person by name after an agent, alone when no one else is named, and not
/// twice when it is who ran it
#[test]
fn a_start_and_a_done_name_the_person_when_it_isnt_who_ran_it() {
    let ana = json!({"name": "Ana Lima", "email": "ana@example.com"});
    let mut v = view(json!({
        "id": "T-1", "name": "One", "status": "done", "created_at": "2026-05-01T07:00:00Z",
        "started_at": "2026-05-01T08:00:00Z",
        "started_by_person": ana, "completed_at": "2026-05-01T08:30:00Z", "completed_by": "Ana Lima",
        "completed_by_person": ana
    }));
    v.started_by = Some("claude:a".into());
    let shown = render(&v);
    // No one named: the time alone
    assert!(
        shown.contains("created    2026-05-01T07:00:00Z\n"),
        "{shown}"
    );
    assert!(
        shown.contains("started    2026-05-01T08:00:00Z by claude:a (Ana Lima)\n"),
        "{shown}"
    );
    assert!(
        shown.contains("completed  2026-05-01T08:30:00Z by Ana Lima"),
        "{shown}"
    );
    assert!(!shown.contains("Ana Lima (Ana Lima)"), "{shown}");
    assert!(!shown.contains("ana@example.com"), "{shown}");
    v.started_by = None;
    assert!(render(&v).contains("started    2026-05-01T08:00:00Z by Ana Lima\n"));
}

#[test]
fn dependencies_resolution_and_relations_one_per_line() {
    let mut v = view(
        json!({"id": "T-2", "name": "Two", "type": "feature", "status": "skipped",
        "resolution": "duplicate", "duplicate_of": "T-1", "sprint": "S"}),
    );
    v.dependencies = vec![
        Dependency {
            id: "T-1".into(),
            status: Some(done()),
            archived: false,
        },
        Dependency {
            id: "T-0".into(),
            status: Some(done()),
            archived: true,
        },
        Dependency {
            id: "T-9".into(),
            status: None,
            archived: false,
        },
        // One whose status isn't text reads as none too
        Dependency {
            id: "T-8".into(),
            status: None,
            archived: false,
        },
    ];
    v.related = vec!["T-4".into(), "T-1".into()];
    v.duplicated_by = vec!["T-5".into()];
    assert_eq!(
        render(&v),
        "T-2  Two\n  skipped · S · feature · P2\n\n  depends on     T-1 (done)\n                 T-0 (done, archived)\n  \
         \x20              T-9 (missing)\n                 T-8 (missing)\n  resolution     duplicate (of T-1)\n  \
         related        T-4\n                 T-1\n  duplicated by  T-5"
    );
}

#[test]
fn an_archived_task_says_so_and_missing_fields_show_as_none() {
    let mut v = view(json!({"id": "T-1"}));
    v.archived = true;
    assert_eq!(render(&v), "T-1  \n  None · backlog · archived · None · P2");
}

#[test]
fn an_old_failure_shows_when_there_are_no_notes() {
    let v = view(
        json!({"id": "T-1", "name": "x", "status": "todo", "type": "bugfix",
        "last_failure": {"at": "2026-01-01T00:00:00Z", "reason": "tests failed"}}),
    );
    assert!(render(&v).ends_with("\n\n  last failure: 2026-01-01T00:00:00Z: tests failed"));
}

#[test]
fn a_text_where_a_list_belongs_is_no_list() {
    let v =
        view(json!({"id": "T-1", "name": "x", "status": "todo", "type": "docs", "files": "ab"}));
    assert!(
        !render(&v).contains("files"),
        "atm doctor says what is wrong with it"
    );
}
