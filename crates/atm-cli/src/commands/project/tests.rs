//! The project commands on a project in memory: what each prints, as text and as JSON, for each case it has; what a
//! refusal or a dry run leaves. The report's counts, the stats and the timeline are atm-lib's to test; here, how they
//! are shown.

use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::test_project::{
    AGENT, DRY, JSON, TEXT, folder, folder_on, folder_with_inbox, meta_now, nowhere, printed,
    printed_json, project_folder_in, stored_tasks, two_projects,
};
use super::settings::WorkflowArgs;
use super::{KeyCommand, ProjectCommand, VocabCommand, inbox_lines, minutes_text, run};
use crate::commands::WorkingFolder;

fn status(all: bool) -> ProjectCommand {
    ProjectCommand::Status {
        sprint: vec![],
        backlog: false,
        release: None,
        component: None,
        all,
    }
}

fn status_lines_of(f: &mut WorkingFolder, all: bool) -> Vec<String> {
    run(status(all), TEXT, f).unwrap();
    printed().lines().map(String::from).collect()
}

fn workflow(action: Option<&str>, wf_type: Option<&str>) -> WorkflowArgs {
    WorkflowArgs {
        action: action.map(String::from),
        wf_type: wf_type.map(String::from),
        base: None,
        verify: None,
        max_rounds: None,
        commit_template: None,
        trailers: None,
        trailer: vec![],
        shared: None,
        branches: None,
    }
}

fn logo(action: Option<&str>, path: Option<&str>) -> ProjectCommand {
    ProjectCommand::Logo {
        action: action.map(String::from),
        path: path.map(String::from),
    }
}

fn rename(list: &str, id: &str, new: Option<&str>, label: Option<&str>) -> ProjectCommand {
    ProjectCommand::Vocab(VocabCommand::Rename {
        list: list.into(),
        id: id.into(),
        new: new.map(String::from),
        label: label.map(String::from),
    })
}

#[test]
fn the_status_shows_the_active_sprint_with_its_goal_and_what_waits_for_its_review() {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "done", "sprint": "S", "sprint_review": "pending", "name": "Shipped"},
            {"id": "T-2", "status": "todo", "sprint": "S", "name": "Next one"}
        ]),
        json!([]),
        json!({"sprints": [{"id": "S", "state": "active", "goal": "ship it", "release": "1.0", "due": "2026-02-01"}]}),
    );
    let lines = status_lines_of(&mut f, false);
    assert_eq!(
        lines[0],
        "S · active · release 1.0 · due 2026-02-01 · 1 of 2 done"
    );
    assert_eq!(lines[1], "  ship it");
    assert!(
        lines
            .iter()
            .any(|l| l == "  waiting for the sprint review: T-1 (/atm-close-sprint)"),
        "{lines:#?}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("T-2") && l.contains("Next one")),
        "{lines:#?}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("2 tasks: ")),
        "{lines:#?}"
    );
}

#[test]
fn the_status_says_when_no_sprint_is_active_and_warns_of_open_tasks_in_closed_ones() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo", "sprint": "Old"}]),
        json!([]),
        json!({"sprints": [{"id": "Old", "state": "closed"}]}),
    );
    let lines = status_lines_of(&mut f, false);
    assert_eq!(
        lines[0],
        "sprint: none active (plan one with /atm-plan-sprint)"
    );
    assert!(
        lines[1].contains(
            "1 open task in closed sprints, which the loop won't take: T-1 (Old) (atm sprint move <id> --to backlog or --to active)"
        ),
        "{lines:#?}"
    );
}

#[test]
fn the_status_lists_what_is_in_progress_in_review_blocked_or_waiting_with_what_follows_each() {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "in_progress", "name": "Working", "started_by": "claude:a"},
            {"id": "T-2", "status": "in_review", "name": "Reviewed", "review_since": "2026-01-01T00:00:00Z"},
            {"id": "T-3", "status": "blocked", "name": "Stuck", "waiting_on": "user"},
            {"id": "T-4", "status": "todo", "name": "Later", "dependencies": ["T-3"]}
        ]),
        json!([]),
        json!({}),
    );
    let lines = status_lines_of(&mut f, false);
    let text = lines.join("\n");
    let line_of = |id: &str| {
        lines
            .iter()
            .find(|l| l.trim_start().starts_with(id))
            .unwrap_or_else(|| panic!("no line for {id}: {text}"))
            .clone()
    };
    assert!(line_of("T-1").contains("Working"), "{text}");
    assert!(line_of("T-2").contains("Reviewed"), "{text}");
    assert!(line_of("T-3").ends_with("on user"), "{text}");
    assert!(line_of("T-4").ends_with("on T-3"), "{text}");
    assert!(
        !text.starts_with('\n'),
        "no blank line before the first section"
    );
}

#[test]
fn the_status_says_why_nothing_is_next_and_offers_the_breakdowns() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "done", "type": "feature", "labels": ["ui"]}]),
        json!([]),
        json!({}),
    );
    let lines = status_lines_of(&mut f, false);
    assert!(
        lines.iter().any(|l| l.starts_with("  none: ")),
        "{lines:#?}"
    );
    assert_eq!(
        lines.last().unwrap(),
        "`atm project status --all` adds the counts by sprint, type and label"
    );
    let all = status_lines_of(&mut f, true);
    let text = all.join("\n");
    assert!(
        text.contains("By type") && text.contains("By label"),
        "{text}"
    );
    assert!(
        !text.contains("By sprint"),
        "a project without sprints has no breakdown by sprint"
    );
}

#[test]
fn the_status_breaks_down_by_sprint_in_the_projects_order_marking_the_open_ones_and_the_backlog_last()
 {
    let mut f = folder(
        json!([
            {"id": "T-1", "status": "todo", "sprint": "B"},
            {"id": "T-2", "status": "done", "sprint": "A"},
            {"id": "T-3", "status": "todo"}
        ]),
        json!([]),
        json!({"sprints": [{"id": "A", "state": "closed"}, {"id": "B", "state": "active"}]}),
    );
    let all = status_lines_of(&mut f, true);
    let at = all.iter().position(|l| l.starts_with("By sprint")).unwrap();
    let rows: Vec<Vec<&str>> = all[at + 1..at + 4]
        .iter()
        .map(|l| l.split_whitespace().collect())
        .collect();
    assert_eq!(rows[0], ["A", "1"]);
    assert_eq!(rows[1], ["B", "1", "active"]);
    assert_eq!(rows[2][1], "1", "the backlog last: {all:#?}");
}

/// With an archive, the file line says its size; worth archiving, the status says so
#[test]
fn the_status_says_the_archives_size_and_when_to_archive() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "done", "type": "feature", "completed_at": "2025-01-01T00:00:00Z"}]),
        json!([{"id": "T-0", "status": "done", "type": "feature"}]),
        json!({"archive": {"threshold_tasks": 0, "keep_days": 0}}),
    );
    let text = status_lines_of(&mut f, false).join("\n");
    assert!(text.contains(" · archive: 1 tasks, 0 KB"), "{text}");
    assert!(text.contains("atm db archive"), "{text}");
}

/// After tasks finished at a steady pace, the status forecasts the rest; the inbox's open items are said after it
#[test]
fn the_status_forecasts_the_work_left_and_says_what_the_inbox_holds() {
    let finished = |n: u32| {
        json!({"id": format!("T-{n}"), "status": "done", "type": "feature", "started_by": "claude:a",
               "started_at": format!("2026-01-01T0{n}:00:00Z"), "completed_at": format!("2026-01-01T0{n}:30:00Z")})
    };
    let mut f = folder_with_inbox(
        json!([finished(1), finished(2), finished(3), finished(4), {"id": "T-5", "status": "todo", "type": "feature"}]),
        json!([{"id": "IN-1", "text": "x", "state": "created", "created_at": "2026-01-01T09:00:00Z",
                "created_by": "Ada", "updated_at": "2026-01-01T09:00:00Z"}]),
        json!({}),
    );
    let lines = status_lines_of(&mut f, false);
    let forecast = lines
        .iter()
        .position(|l| l.starts_with("Forecast: the backlog done in about "));
    let inbox = lines
        .iter()
        .position(|l| l == "Inbox: 1 open (/atm-triage-inbox)");
    assert!(forecast.is_some() && forecast < inbox, "{lines:#?}");
}

/// Another project of the workspace with this project's key: the status warns, and says so as JSON
#[test]
fn the_status_warns_of_a_key_another_project_uses() {
    let runtime = two_projects(
        json!({"format": 2, "key": "SHOP"}),
        json!({"format": 2, "key": "SHOP"}),
    );
    let mut f = folder_on(&runtime, "p1", AGENT);
    let lines = status_lines_of(&mut f, false);
    assert!(lines.last().unwrap().contains("SHOP"), "{lines:#?}");
    run(status(false), JSON, &mut f).unwrap();
    assert!(
        printed_json()["key_warning"]
            .as_str()
            .unwrap()
            .contains("SHOP")
    );
}

/// A question this project left in another project's inbox, waiting on it: named by that project, with its count
#[test]
fn the_status_with_json_names_the_questions_asked_of_it_elsewhere() {
    use atm_common::inbox::Inbox;
    let keyed = |key: &str, items: Value| {
        let meta = json!({"id": key.to_lowercase(), "key": key, "format": 2, "next_number": 1});
        let stored = json!({"version": 1, "next": 2, "items": items});
        atm_lib::MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap())
            .unwrap()
            .with_inbox(Inbox::read(stored).unwrap(), Inbox::empty())
    };
    let asking = json!([{"id": "IN-1", "text": "Export", "state": "created", "from_project": "LFB",
        "created_at": "2026-01-01T09:00:00Z", "created_by": "hakan", "updated_at": "2026-01-01T09:00:00Z",
        "replies": [{"id": "r1", "kind": "question", "body": "?"}]}]);
    let runtime = atm_lib::runtime::MemoryRuntime::of(keyed("LFB", json!([]))).listing(
        "default",
        "p2",
        keyed("ATM", asking),
    );
    let mut f = folder_on(&runtime, "p1", AGENT);
    run(status(false), JSON, &mut f).unwrap();
    assert_eq!(
        printed_json()["inbox_asked_elsewhere"],
        json!([{"project": "ATM", "questions": 1}])
    );
}

#[test]
fn the_status_with_json_is_the_report_with_the_forecast_and_the_inbox() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "todo"}]),
        json!([]),
        json!({}),
    );
    run(status(false), JSON, &mut f).unwrap();
    let report = printed_json();
    assert_eq!(report["tasks"], json!(1));
    assert_eq!(report["inbox_open"], json!(0));
    assert_eq!(report["inbox_questions"], json!(0));
    assert_eq!(report["inbox_asked_elsewhere"], json!([]));
    assert!(report["forecast"].is_object(), "{report}");
    assert!(
        report.get("key_warning").is_none(),
        "only when another project has the key"
    );
}

#[test]
fn the_inbox_lines_say_what_is_open_what_waits_on_you_and_what_others_ask() {
    assert_eq!(inbox_lines(0, 0, &[]), Vec::<String>::new());
    assert_eq!(
        inbox_lines(2, 0, &[]),
        ["Inbox: 2 open (/atm-triage-inbox)"]
    );
    assert_eq!(
        inbox_lines(0, 1, &[]),
        ["Inbox: 0 open, 1 question waiting on you (/atm-triage-inbox)"]
    );
    let project = |name: &str| atm_common::ProjectReference::parse(name).unwrap();
    assert_eq!(
        inbox_lines(1, 3, &[(project("WEB"), 1), (project("API"), 2)]),
        [
            "Inbox: 1 open, 3 questions waiting on you (/atm-triage-inbox)",
            "WEB's inbox has 1 question about what you left there (atm inbox list --project WEB --mine)",
            "API's inbox has 2 questions about what you left there (atm inbox list --project API --mine)",
        ]
    );
}

#[test]
fn minutes_read_as_minutes_hours_or_both() {
    for (minutes, text) in [
        (0.0, "0 m"),
        (-5.0, "0 m"),
        (44.6, "45 m"),
        (60.0, "1 h"),
        (130.0, "2 h 10 m"),
    ] {
        assert_eq!(minutes_text(minutes), text, "{minutes}");
    }
}

#[test]
fn the_summary_and_the_stats_are_printed_as_json() {
    let mut f = folder(
        json!([{"id": "T-1", "status": "done"}]),
        json!([]),
        json!({}),
    );
    run(ProjectCommand::Summary, TEXT, &mut f).unwrap();
    assert!(printed_json().is_object());
    let stats = ProjectCommand::Stats {
        tasks: vec!["T-1".into()],
        from: None,
        to: None,
    };
    run(stats, TEXT, &mut f).unwrap();
    assert!(printed_json().is_object());
}

#[test]
fn the_timeline_says_when_nothing_happened_or_lists_what_did() {
    let timeline = |from: &str, to: &str| ProjectCommand::Timeline {
        from: Some(from.into()),
        to: Some(to.into()),
        bucket: None,
    };
    let mut empty = folder(json!([]), json!([]), json!({}));
    run(timeline("2025-01-01", "2025-01-02"), TEXT, &mut empty).unwrap();
    let out = printed();
    assert!(
        out.starts_with("Nothing happened from 2025-01-01T00:00:00Z to "),
        "{out}"
    );
    assert!(out.ends_with(", and nothing is planned then.\n"), "{out}");
    let mut f = folder(
        json!([{"id": "T-1", "status": "done", "name": "Shipped", "completed_at": "2026-01-01T10:00:00Z"}]),
        json!([]),
        json!({}),
    );
    run(timeline("2025-12-31", "2026-01-02"), TEXT, &mut f).unwrap();
    let out = printed();
    assert!(out.starts_with("From 2025-12-31T00:00:00Z to "), "{out}");
    assert!(out.lines().skip(1).all(|l| l.starts_with("  ")), "{out}");
    run(timeline("2025-12-31", "2026-01-02"), JSON, &mut f).unwrap();
    assert!(printed_json().is_object());
}

#[test]
fn a_vocabulary_rename_says_what_was_renamed_or_relabeled_and_how_many_tasks_use_it() {
    let mut f = folder(
        json!([{"id": "T-1", "type": "feature"}, {"id": "T-2", "type": "feature"}]),
        json!([{"id": "T-0", "type": "feature"}]),
        json!({}),
    );
    run(rename("type", "feature", Some("story"), None), TEXT, &mut f).unwrap();
    // A new ID keeps the label it had
    assert_eq!(
        printed(),
        "Renamed the type feature to story (“Feature”): 3 tasks (1 archived) use it.\n"
    );
    assert_eq!(
        stored_tasks(f.project().unwrap())[0]["type"],
        json!("story")
    );
    run(
        rename("type", "story", None, Some("User story")),
        TEXT,
        &mut f,
    )
    .unwrap();
    assert_eq!(
        printed(),
        "Relabeled the type story “User story”: 3 tasks (1 archived) use it.\n"
    );
    run(rename("priority", "P1", Some("high"), None), JSON, &mut f).unwrap();
    let renamed = printed_json();
    assert_eq!(
        (
            &renamed["list"],
            &renamed["from"],
            &renamed["to"],
            &renamed["tasks"]
        ),
        (&json!("priority"), &json!("P1"), &json!("high"), &json!(0))
    );
}

#[test]
fn a_vocabulary_rename_s_dry_run_says_each_part_and_a_refused_one_prints_nothing() {
    run(
        rename("status", "todo", Some("open"), Some("Open")),
        DRY,
        &mut nowhere(),
    )
    .unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would rename the status todo to open (label Open)\n"
    );
    run(rename("status", "todo", None, None), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would rename the status todo\n");
    let mut f = folder(json!([]), json!([]), json!({}));
    assert!(run(rename("status", "nope", Some("x"), None), TEXT, &mut f).is_err());
    assert_eq!(printed(), "");
    // An empty new ID, and an entry whose ID can't be one of the list's, said with the IDs there are
    let refused = |f: &mut WorkingFolder, list: &str, id: &str, new: Option<&str>| {
        run(rename(list, id, new, None), TEXT, f)
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        refused(&mut f, "status", "todo", Some("  ")),
        "the new ID is empty"
    );
    for (list, field) in [
        ("status", "status"),
        ("type", "type"),
        ("priority", "priority"),
    ] {
        let refusal = refused(&mut f, list, "a b", Some("x"));
        assert!(
            refusal.starts_with(&format!("no {field} a b; the ")),
            "{refusal}"
        );
    }
    assert_eq!(printed(), "");
}

#[test]
fn the_key_shows_the_project_s_key_its_earlier_ones_or_how_to_set_one() {
    let show = || ProjectCommand::Key(KeyCommand::Show);
    let mut none = folder(json!([]), json!([]), json!({}));
    run(show(), TEXT, &mut none).unwrap();
    assert_eq!(
        printed(),
        "key: none yet (set one with atm project key set <KEY>)\n"
    );
    let mut keyed = folder(
        json!([]),
        json!([]),
        json!({"format": 2, "key": "ATM", "key_history": ["T", "OLD"]}),
    );
    run(show(), TEXT, &mut keyed).unwrap();
    assert_eq!(
        printed(),
        "key: ATM\nearlier, still finding tasks: T, OLD\n"
    );
    run(show(), JSON, &mut keyed).unwrap();
    assert_eq!(
        printed_json(),
        json!({"key": "ATM", "history": ["T", "OLD"], "format": 2})
    );
}

#[test]
fn setting_the_key_of_a_keys_project_says_the_old_one_still_finds_its_tasks() {
    let set = |key: &str| ProjectCommand::Key(KeyCommand::Set { key: key.into() });
    let mut f = folder(json!([]), json!([]), json!({"format": 2, "key": "ATM"}));
    run(set("NEW"), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "The project's key is NEW now (was ATM; ATM-<number> still finds each task).\n"
    );
    assert_eq!(meta_now(&mut f)["key"], json!("NEW"));
    run(set("TOP"), JSON, &mut f).unwrap();
    let set_json = printed_json();
    assert_eq!(set_json["from"], json!("NEW"));
    assert_eq!(set_json["to"], json!("TOP"));
    assert_eq!(set_json["migrated"], Value::Null);
    assert_eq!(set_json["also_used_by"], json!([]));
    run(set("X"), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would set the project's key to X\n");
}

/// A project of keys with none yet is given one, and says only that
#[test]
fn a_keys_project_without_one_is_given_its_first() {
    let mut f = folder(json!([]), json!([]), json!({"format": 2}));
    run(
        ProjectCommand::Key(KeyCommand::Set { key: "NEW".into() }),
        TEXT,
        &mut f,
    )
    .unwrap();
    assert_eq!(printed(), "The project's key is NEW now.\n");
}

/// A relabeled entry no archived task uses says nothing of the archive
#[test]
fn a_rename_no_archived_task_uses_says_nothing_of_the_archive() {
    let mut f = folder(
        json!([{"id": "T-1", "type": "feature"}]),
        json!([]),
        json!({}),
    );
    run(rename("type", "feature", None, Some("Story")), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Relabeled the type feature “Story”: 1 task uses it.\n"
    );
}

/// An item waiting in another worktree names its branch, or says it is detached
#[test]
fn an_item_in_another_worktree_names_its_branch() {
    use atm_lib::status::OtherCopy;
    assert_eq!(super::elsewhere(None), "");
    let branch = atm_common::BranchName::parse("dev/x").ok();
    assert_eq!(
        super::elsewhere(Some(&OtherCopy { branch })),
        " [in another worktree, dev/x]"
    );
    assert_eq!(
        super::elsewhere(Some(&OtherCopy { branch: None })),
        " [in another worktree, detached]"
    );
}

/// A project of IDs given a key gets task keys now, said by the migration; given the key it already names, it is
/// migrated alike
#[test]
fn setting_the_key_of_an_old_project_gives_its_tasks_keys() {
    let set = |key: &str| ProjectCommand::Key(KeyCommand::Set { key: key.into() });
    for meta in [json!({}), json!({"key": "SHOP"})] {
        let dir = TestDir::new();
        let mut f = project_folder_in(&dir);
        dir.with_file(
            ".agentic-task-manager/tasks.json",
            json!({"meta": meta, "tasks": [{"id": "T-1", "status": "todo", "type": "feature"}]})
                .to_string(),
        );
        run(set("SHOP"), TEXT, &mut f).unwrap();
        assert_eq!(
            printed(),
            "Task keys: 1 tasks (0 archived) are stored by UUID now and shown as SHOP-<number>, keeping their \
             numbers; T-<number> still finds each (staged, not committed).\n",
            "{meta}"
        );
        let mut again = project_folder_in(&dir);
        assert_eq!(meta_now(&mut again)["key"], json!("SHOP"));
    }
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"meta": {}, "tasks": []}"#,
    );
    run(set("SHOP"), JSON, &mut f).unwrap();
    assert!(printed_json()["migrated"].is_object());
}

/// A key another project of a workspace uses is set, with a warning naming it
#[test]
fn a_key_another_project_uses_is_set_with_a_warning() {
    let runtime = two_projects(
        json!({"format": 2, "key": "OLD"}),
        json!({"format": 2, "key": "SHOP"}),
    );
    let mut f = folder_on(&runtime, "p1", AGENT);
    run(
        ProjectCommand::Key(KeyCommand::Set { key: "SHOP".into() }),
        TEXT,
        &mut f,
    )
    .unwrap();
    assert_eq!(
        crate::output::printed(),
        (
            "The project's key is SHOP now (was OLD; OLD-<number> still finds each task).\n".to_owned(),
            "warning: p2 (workspace default) uses the key SHOP too: its keys and this project's would read the same \
             across the workspace; give one another key\n"
                .to_owned()
        )
    );
}

/// In a folder: the config is where its task files are; a logo is found in the usual places, and one set is kept
/// relative to the project
#[test]
fn a_folders_config_and_logo() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"meta": {}, "tasks": []}"#,
    );
    run(ProjectCommand::Config, TEXT, &mut f).unwrap();
    assert!(printed().contains("tasks.json"));
    run(ProjectCommand::Config, JSON, &mut f).unwrap();
    assert!(printed_json().is_object());
    dir.with_file("logo.svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"/>");
    run(logo(None, None), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "logo.svg (found; set one with `atm project logo set <path>`)\n"
    );
    dir.with_file(
        "art/mark.svg",
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    );
    run(logo(Some("set"), Some("art/mark.svg")), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Logo set: art/mark.svg\n");
    run(logo(None, None), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "art/mark.svg\n");
    run(logo(Some("set"), Some("logo.svg")), JSON, &mut f).unwrap();
    assert_eq!(printed_json(), json!({"logo": "logo.svg"}));
}

#[test]
fn the_workflow_says_none_is_set_or_describes_it() {
    let mut f = folder(json!([]), json!([]), json!({}));
    run(ProjectCommand::Workflow(workflow(None, None)), TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "No workflow set: /atm-push asks for one, or run `atm project workflow set direct|pull-request`.\n"
    );
    run(ProjectCommand::Workflow(workflow(None, None)), JSON, &mut f).unwrap();
    assert_eq!(printed_json(), json!({"type": null}));
    let mut set = folder(
        json!([]),
        json!([]),
        json!({"workflow": {"type": "pull-request", "base": "dev", "verify": true, "max_rounds": 3,
                            "commit_template": "feat({id}): {name}", "trailers": {"require": ["A: b"]}}}),
    );
    run(
        ProjectCommand::Workflow(workflow(None, None)),
        TEXT,
        &mut set,
    )
    .unwrap();
    assert_eq!(
        printed(),
        "workflow: pull-request\n  base: dev\n  verify before pushing: yes\n  CI fix rounds: 3\n  \
         commit message: feat({id}): {name}\n  trailers: required: A: b\n  shared branch: no\n  \
         branches: shared (each task's commits on one branch)\n"
    );
}

#[test]
fn a_workflow_without_a_base_uses_the_remote_s_default_branch_and_forbidden_trailers_say_so() {
    let mut f = folder(
        json!([]),
        json!([]),
        json!({"workflow": {"type": "direct", "trailers": "forbid", "verify": false}}),
    );
    run(ProjectCommand::Workflow(workflow(None, None)), TEXT, &mut f).unwrap();
    let out = printed();
    assert!(
        out.contains("  base: main (the remote's default branch)\n"),
        "{out}"
    );
    assert!(out.contains("  verify before pushing: no\n"), "{out}");
    assert!(
        out.contains("  trailers: none (Co-Authored-By lines are removed)\n"),
        "{out}"
    );
}

/// Without a trailer rule, trailers are the agent's; a bad trailer choice or a base that can't be a branch is refused
/// before anything is written
#[test]
fn a_workflows_trailers_and_base_are_checked() {
    let mut f = folder(
        json!([]),
        json!([]),
        json!({"workflow": {"type": "direct"}}),
    );
    run(ProjectCommand::Workflow(workflow(None, None)), TEXT, &mut f).unwrap();
    assert!(printed().contains("  trailers: as the agent writes them\n"));
    let trailers = WorkflowArgs {
        trailers: Some("sometimes".into()),
        ..workflow(Some("set"), Some("direct"))
    };
    assert_eq!(
        run(ProjectCommand::Workflow(trailers), TEXT, &mut nowhere())
            .unwrap_err()
            .to_string(),
        "--trailers: invalid choice 'sometimes' (choose from forbid, require, none)"
    );
    let base = WorkflowArgs {
        base: Some("no..branch".into()),
        ..workflow(Some("set"), Some("pull-request"))
    };
    assert_eq!(
        run(ProjectCommand::Workflow(base), TEXT, &mut f).unwrap_err(),
        atm_common::project_info::base_refusal()
    );
    assert_eq!(meta_now(&mut f)["workflow"], json!({"type": "direct"}));
}

#[test]
fn setting_the_workflow_writes_it_and_a_bad_choice_is_refused_first() {
    let mut f = folder(json!([]), json!([]), json!({}));
    run(
        ProjectCommand::Workflow(workflow(Some("set"), Some("direct"))),
        JSON,
        &mut f,
    )
    .unwrap();
    assert_eq!(printed_json()["type"], json!("direct"));
    assert_eq!(meta_now(&mut f)["workflow"]["type"], json!("direct"));
    let bad = WorkflowArgs {
        verify: Some("maybe".into()),
        ..workflow(Some("set"), Some("direct"))
    };
    assert_eq!(
        run(ProjectCommand::Workflow(bad), TEXT, &mut nowhere())
            .unwrap_err()
            .to_string(),
        "--verify: invalid choice 'maybe' (choose from true, false)"
    );
    // ATM-900: a shared branch
    let shared = WorkflowArgs {
        shared: Some("true".into()),
        ..workflow(Some("set"), Some("direct"))
    };
    run(ProjectCommand::Workflow(shared), TEXT, &mut f).unwrap();
    assert!(printed().contains("  shared branch: yes\n"));
    assert_eq!(meta_now(&mut f)["workflow"]["shared"], json!(true));
    let odd = WorkflowArgs {
        shared: Some("often".into()),
        ..workflow(Some("set"), Some("direct"))
    };
    assert_eq!(
        run(ProjectCommand::Workflow(odd), TEXT, &mut nowhere())
            .unwrap_err()
            .to_string(),
        "--shared: invalid choice 'often' (choose from true, false)"
    );
    // ADR-018 §5.1: a branch per task, and an unknown way refused before anything is written
    let task = WorkflowArgs {
        branches: Some("task".into()),
        ..workflow(Some("set"), Some("direct"))
    };
    run(ProjectCommand::Workflow(task), TEXT, &mut f).unwrap();
    assert!(
        printed()
            .ends_with("  branches: task (a branch per task, atm/<KEY>, merged on approval)\n")
    );
    assert_eq!(meta_now(&mut f)["workflow"]["branches"], json!("task"));
    let unknown = WorkflowArgs {
        branches: Some("feature".into()),
        ..workflow(Some("set"), Some("direct"))
    };
    assert_eq!(
        run(ProjectCommand::Workflow(unknown), TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "--branches: invalid choice 'feature' (choose from shared, task)"
    );
    assert_eq!(meta_now(&mut f)["workflow"]["branches"], json!("task"));
    let mut g = folder(json!([]), json!([]), json!({}));
    run(
        ProjectCommand::Workflow(workflow(Some("set"), Some("direct"))),
        DRY,
        &mut g,
    )
    .unwrap();
    assert_eq!(printed(), "[dry-run] would set the workflow to direct\n");
    assert_eq!(meta_now(&mut g).get("workflow"), None);
}

#[test]
fn the_logo_says_none_is_set_or_that_the_one_set_isnt_usable() {
    let mut none = folder(json!([]), json!([]), json!({}));
    run(logo(None, None), TEXT, &mut none).unwrap();
    assert_eq!(
        printed(),
        "No logo. Set one with `atm project logo set <path>` (SVG, PNG, WebP or ICO, inside the project).\n"
    );
    run(logo(None, None), JSON, &mut none).unwrap();
    assert_eq!(
        printed_json(),
        json!({"logo": null, "source": null, "set": null})
    );
    let mut broken = folder(json!([]), json!([]), json!({"logo": "gone.svg"}));
    run(logo(None, None), TEXT, &mut broken).unwrap();
    assert_eq!(
        printed(),
        "meta.logo is gone.svg, which isn't a usable logo (missing, too large, or outside the project).\n"
    );
}

#[test]
fn the_config_is_where_the_task_files_are_and_a_store_without_files_says_so() {
    let mut f = folder(json!([]), json!([]), json!({}));
    assert_eq!(
        run(ProjectCommand::Config, TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "this project's store has no task files to maintain"
    );
}

#[test]
fn unsetting_the_logo_says_whether_one_was_set() {
    let mut f = folder(json!([]), json!([]), json!({"logo": "a.svg"}));
    run(logo(Some("unset"), None), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "Logo unset.\n");
    run(logo(Some("unset"), None), TEXT, &mut f).unwrap();
    assert_eq!(printed(), "No logo was set.\n");
    run(logo(Some("unset"), None), JSON, &mut f).unwrap();
    assert_eq!(printed_json(), json!({"logo": null}));
}

#[test]
fn the_logo_refuses_a_bad_action_a_stray_path_or_set_without_one() {
    let mut f = folder(json!([]), json!([]), json!({}));
    assert_eq!(
        run(logo(Some("show"), None), TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "action: invalid choice 'show' (choose from set, unset)"
    );
    assert_eq!(
        run(logo(None, Some("a.svg")), TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "unexpected argument 'a.svg' (atm project logo set PATH)"
    );
    assert_eq!(
        run(logo(Some("set"), None), TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "atm project logo set needs a path"
    );
    run(logo(Some("set"), Some("a.svg")), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would set the logo\n");
}
