//! `atm db` on a project in memory: what the archive moves, keeps and says, what comes back from it, the merge driver
//! on files of the test's own, and what each refuses or would do; `init` and `migrate` on a project in a test folder
//! outside git (what they do in git is the CLI suite's, what `init` says of it [`init_lines`]'s).

use atm_common::Result;
use atm_common::test_dir::TestDir;
use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, archived_tasks, command, folder, folder_in, folder_with_inbox, meta_now,
    nowhere, printed, printed_err, project_folder_in, stored_tasks,
};
use super::{DbCommand, describe_ids, init_lines, plan_lines, run};
use crate::commands::{Context, WorkingFolder};
use atm_lib::maintenance::ReadmeState;
use atm_lib::settings::{ProjectSetup, ProjectSetupPlan};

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
fn sync_on_the_task_files_says_git_carries_them_and_its_dry_run_does_nothing() {
    let mut f = finished();
    super::sync(TEXT, &mut f).unwrap();
    assert_eq!(
        printed(),
        "Nothing to sync: this project's data is in its files, which git pushes and pulls.\n"
    );
    super::sync(JSON, &mut f).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&printed()).unwrap(),
        json!({"carrier": "git"})
    );
    super::sync(DRY, &mut f).unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would sync this project's data with its remote\n"
    );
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
    // One finished too recently for the archive to take it again: nothing more to say
    let mut recent = folder(
        json!([]),
        json!([{"id": "T-5", "status": "done", "type": "feature", "completed_at": "2099-01-01T00:00:00Z"}]),
        json!({}),
    );
    assert_eq!(
        db(&mut recent, &["unarchive", "T-5"], TEXT).unwrap(),
        "Brought back T-5 from the archive.\n"
    );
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

/// A sprint whose name can't be one is none to archive, as is one the project doesn't have
#[test]
fn a_sprint_that_cant_be_one_is_refused() {
    for name in ["../x", " padded "] {
        assert_eq!(
            db(&mut finished(), &["archive", "--sprint", name], TEXT)
                .unwrap_err()
                .to_string(),
            format!("no sprint {}", atm_common::quote::quoted(name))
        );
    }
}

/// A task in both files (a move cut short) stays in tasks.json and loses its archived copy, said; finished tasks kept
/// for one reason are said together
#[test]
fn an_interrupted_moves_copy_is_dropped_and_tasks_kept_alike_are_said_together() {
    let recent = |id: &str| json!({"id": id, "status": "done", "type": "feature", "completed_at": "2026-01-01T00:00:00Z"});
    let mut f = folder(
        json!([recent("T-2"), recent("T-4"), {"id": "T-5", "status": "todo", "type": "feature"}]),
        json!([{"id": "T-5", "status": "todo", "type": "feature"}]),
        json!({}),
    );
    assert_eq!(
        db(&mut f, &["archive"], TEXT).unwrap(),
        "Kept T-5 in tasks.json and dropped the archive's copy (an interrupted move).\nNothing to archive.\n\
         Kept 2 finished: T-2, T-4 (finished in the last 14 days).\n"
    );
    assert_eq!(archived_tasks(f.project().unwrap()), json!([]));
}

/// `db init` in a folder outside git: the project gets an ID and joins the default workspace, nothing set up for git
#[test]
fn init_gives_a_folders_project_an_id_and_lists_it() {
    let dir = TestDir::new();
    dir.with_file("meta.json", r#"{"project": "Shop"}"#);
    let mut f = project_folder_in(&dir);
    let out = db(&mut f, &["init", "--meta-file", "meta.json"], TEXT).unwrap();
    let id = meta_now(&mut f)["id"].as_str().unwrap().to_owned();
    assert_eq!(
        out,
        format!(
            "Created tasks.json; meta: project, review\nGave this project an id ({id}) in tasks.json meta, for the \
             dashboard's saved view.\nWrote .agentic-task-manager/README.md, which tells agents to use atm through its \
             skills.\nNot in a git repository: there is no merge driver to set up.\n"
        )
    );
    // A new user's review mode for new projects (ATM-1119): none, their Review being off
    assert_eq!(meta_now(&mut f)["review"], "none");
    let listed = f.workspaces().unwrap().default_workspace().entries().len();
    assert_eq!(listed, 1);
    // Again, as JSON: the meta file updates it, the ID is kept
    let again: Value =
        serde_json::from_str(&db(&mut f, &["init", "--meta-file", "meta.json"], JSON).unwrap())
            .unwrap();
    assert_eq!(
        again,
        json!({"meta": {"created": false, "keys": ["project"]}, "project_id": null,
               "repository": null, "git": false, "driver_registered": false, "gitattributes_added": false,
               "readme": "current", "rewrite_hook": null})
    );
}

/// `db init --dry-run` announces exactly the steps the real run then takes, and writes nothing (ATM-971), for each
/// starting state outside git (in git, the CLI suite's `init.test.mjs`)
#[test]
fn inits_dry_run_announces_the_steps_the_real_run_takes() {
    let tasks = |meta: Value| json!({"meta": meta, "tasks": []}).to_string();
    // (case, tasks.json, a meta file, what the dry run says)
    let cases = [
        (
            "fresh, no meta file",
            None,
            false,
            "[dry-run] nothing to do\n",
        ),
        (
            "fresh, a meta file",
            None,
            true,
            "[dry-run] would create tasks.json with the meta keys project, review\n\
             [dry-run] would give this project a meta.id in tasks.json\n\
             [dry-run] would write .agentic-task-manager/README.md\n",
        ),
        (
            "task data without a meta.id",
            Some(tasks(json!({"project": "Shop"}))),
            false,
            "[dry-run] would give this project a meta.id in tasks.json\n\
             [dry-run] would write .agentic-task-manager/README.md\n",
        ),
        (
            "task data with a meta.id",
            Some(tasks(json!({"project": "Shop", "id": "0123abcd"}))),
            true,
            "[dry-run] would update the tasks.json meta keys project\n\
             [dry-run] would write .agentic-task-manager/README.md\n\
             [dry-run] already in place: the project's meta.id (0123abcd)\n",
        ),
    ];
    let outside_git = "[dry-run] not in a git repository: there is no merge driver to set up\n";
    for (case, data, with_meta, said) in cases {
        let dir = TestDir::new();
        let file = dir.path().join(atm_common::TASK_DIR).join("tasks.json");
        if let Some(data) = &data {
            dir.with_file(".agentic-task-manager/tasks.json", data);
        }
        let mut words = vec!["init"];
        if with_meta {
            dir.with_file("meta.json", r#"{"project": "Shop", "id": "ignored"}"#);
            words.extend(["--meta-file", "meta.json"]);
        }
        let before = std::fs::read_to_string(&file).ok();
        let out = db(&mut project_folder_in(&dir), &words, DRY).unwrap();
        assert_eq!(out, format!("{said}{outside_git}"), "{case}");
        let dry = Context { json: true, ..DRY };
        let plan: Value =
            serde_json::from_str(&db(&mut project_folder_in(&dir), &words, dry).unwrap()).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).ok(),
            before,
            "{case}: wrote nothing"
        );
        let readme = dir.path().join(atm_common::TASK_DIR).join("README.md");
        assert!(!readme.exists(), "{case}: wrote no README");
        let done: Value =
            serde_json::from_str(&db(&mut project_folder_in(&dir), &words, JSON).unwrap()).unwrap();
        assert_eq!(plan["meta"], done["meta"], "{case}");
        assert_eq!(
            plan["gives_id"],
            json!(done["project_id"].is_string()),
            "{case}"
        );
        for key in [
            "repository",
            "git",
            "driver_registered",
            "gitattributes_added",
            "readme",
            "rewrite_hook",
        ] {
            assert_eq!(plan[key], done[key], "{case}: {key}");
        }
    }
}

/// What `db init` says, for each part of its work
#[test]
fn init_says_what_it_did() {
    let setup = |meta: Option<(bool, Vec<String>)>, added: bool, readme: Option<ReadmeState>| {
        init_lines(&ProjectSetup {
            meta,
            project_id: None,
            repository: Some("https://example.com/shop".to_owned()),
            git: true,
            driver_registered: added,
            gitattributes_added: added,
            readme,
            rewrite_hook: None,
        })
    };
    assert_eq!(
        setup(Some((false, Vec::new())), true, Some(ReadmeState::Missing)),
        [
            "Updated tasks.json meta: -",
            "Recorded the repository address (https://example.com/shop), for commit and PR links on the dashboard.",
            "Wrote .agentic-task-manager/README.md, which tells agents to use atm through its skills.",
            "Registered the tasks.json merge driver (git config merge.atm) and added \
             .agentic-task-manager/.gitattributes (staged).",
        ]
    );
    assert_eq!(
        setup(None, false, Some(ReadmeState::Stale))[1..],
        [
            "Brought .agentic-task-manager/README.md up to date, which tells agents to use atm through its skills.",
            "Already registered the tasks.json merge driver (git config merge.atm); .gitattributes already set.",
        ]
    );
    // A current README isn't said
    assert_eq!(setup(None, false, Some(ReadmeState::Current)).len(), 2);
}

/// What `db init --dry-run` says in git: each step it would take, then what is in place, for each part of the work
#[test]
fn inits_dry_run_says_what_it_would_do_in_git() {
    let plan = |project_id: Option<&str>, added: bool, readme: ReadmeState| {
        plan_lines(&ProjectSetupPlan {
            meta: None,
            gives_id: project_id.is_none(),
            project_id: project_id.map(|id| atm_common::ProjectUid::parse(id).unwrap()),
            repository: Some("https://example.com/shop".to_owned()),
            store: atm_lib::maintenance::StoreSetup {
                git: true,
                driver_registered: true,
                gitattributes_added: added,
                readme: Some(readme),
                rewrite_hook: None,
            },
        })
    };
    assert_eq!(
        plan(None, true, ReadmeState::Missing),
        [
            "[dry-run] would give this project a meta.id in tasks.json",
            "[dry-run] would record the repository address (https://example.com/shop)",
            "[dry-run] would write .agentic-task-manager/README.md",
            "[dry-run] would register the tasks.json merge driver (git config merge.atm)",
            "[dry-run] would add .agentic-task-manager/.gitattributes (staged)",
        ]
    );
    // FIG's fresh clone (ATM-971): its meta.id and .gitattributes committed, the driver not yet in its config
    assert_eq!(
        plan(Some("0123abcd"), false, ReadmeState::Stale)[1..],
        [
            "[dry-run] would bring .agentic-task-manager/README.md up to date",
            "[dry-run] would register the tasks.json merge driver (git config merge.atm)",
            "[dry-run] already in place: the project's meta.id (0123abcd), .gitattributes",
        ]
    );
    assert_eq!(
        plan(Some("0123abcd"), false, ReadmeState::Current)[2],
        "[dry-run] already in place: the project's meta.id (0123abcd), .agentic-task-manager/README.md, \
         .gitattributes"
    );
}

/// ATM-1131: what init says of the rewrite hook, and its dry run, for each state it found the hook in
#[test]
fn init_and_its_dry_run_say_what_the_rewrite_hook_needed() {
    use atm_lib::maintenance::{HookState, RewriteHook, StoreSetup};
    let hook = |state, committed| RewriteHook {
        folder: std::path::PathBuf::from("/shop/.git/hooks"),
        committed,
        state,
    };
    let said = |hook: RewriteHook| {
        let lines = init_lines(&ProjectSetup {
            meta: None,
            project_id: None,
            repository: None,
            git: true,
            driver_registered: false,
            gitattributes_added: false,
            readme: None,
            rewrite_hook: Some(hook),
        });
        lines[1..].to_vec()
    };
    // As the platform joins it: a `\` before the file's name on Windows
    let path =
        atm_common::PathText::shown(&hook(HookState::Current, false).folder.join("post-rewrite"));
    assert_eq!(
        said(hook(HookState::Missing, false)),
        [format!(
            "Installed the rewrite hook ({path}): review comments follow amends and rebases."
        )]
    );
    assert!(
        said(hook(HookState::Missing, true))[0]
            .ends_with("commit it for everyone, or leave it out."),
        "a committed hooks folder is the project's to commit"
    );
    assert!(said(hook(HookState::Other, false))[0].contains("kept as post-rewrite.before-atm"));
    assert!(
        said(hook(HookState::Outdated, false))[0]
            .starts_with("Brought the rewrite hook up to date")
    );
    assert!(
        said(hook(HookState::OtherWithPrevious, false))[0]
            .contains("atm vcs hooks install rewrite")
    );
    assert!(
        said(hook(HookState::Current, false)).is_empty(),
        "current: not said"
    );
    let planned = |state| {
        plan_lines(&ProjectSetupPlan {
            meta: None,
            gives_id: false,
            project_id: None,
            repository: None,
            store: StoreSetup {
                git: true,
                driver_registered: false,
                gitattributes_added: false,
                readme: None,
                rewrite_hook: Some(hook(state, false)),
            },
        })
    };
    assert_eq!(
        planned(HookState::Missing)[0],
        "[dry-run] would install the rewrite hook (git post-rewrite)"
    );
    assert!(
        planned(HookState::Other)[0].ends_with("keeping the hook there as post-rewrite.before-atm")
    );
    assert_eq!(
        planned(HookState::Outdated)[0],
        "[dry-run] would bring the rewrite hook up to date"
    );
    assert_eq!(
        planned(HookState::Current),
        [
            "[dry-run] nothing to do",
            "[dry-run] already in place: the merge driver in git config, .gitattributes, the rewrite hook"
        ]
    );
}

/// The meta keys it would write (none named: `-`), and a merge driver already in git config, in place
#[test]
fn inits_dry_run_names_the_meta_keys_and_a_driver_already_registered() {
    let plan = |meta: (bool, Vec<String>)| {
        plan_lines(&ProjectSetupPlan {
            meta: Some(meta),
            gives_id: false,
            project_id: None,
            repository: None,
            store: atm_lib::maintenance::StoreSetup {
                git: true,
                driver_registered: false,
                gitattributes_added: false,
                readme: None,
                rewrite_hook: None,
            },
        })
    };
    assert_eq!(
        plan((true, Vec::new())),
        [
            "[dry-run] would create tasks.json with the meta keys -",
            "[dry-run] already in place: the merge driver in git config, .gitattributes",
        ]
    );
    assert_eq!(
        plan((false, vec!["key".to_owned(), "review".to_owned()]))[0],
        "[dry-run] would update the tasks.json meta keys key, review"
    );
}

/// `db migrate` in a folder whose task file an older atm left in `docs/`: moved into the task folder, said, as text
/// or JSON
#[test]
fn migrate_moves_a_folders_old_task_file_in_and_says_so() {
    let dir = TestDir::new();
    dir.with_file("docs/tasks.json", r#"{"meta": {}, "tasks": []}"#);
    let mut f = project_folder_in(&dir);
    let out = db(&mut f, &["migrate"], TEXT).unwrap();
    assert!(out.contains("tasks.json"), "{out}");
    assert!(
        dir.path()
            .join(atm_common::TASK_DIR)
            .join("tasks.json")
            .is_file()
    );
    assert!(!dir.path().join("docs/tasks.json").exists());
    let again: Value =
        serde_json::from_str(&db(&mut project_folder_in(&dir), &["migrate"], JSON).unwrap())
            .unwrap();
    // Not in git: none of an older atm's reviews to convert, said as such
    assert_eq!(
        again["reviews"],
        json!({"converted": [], "refused": []}),
        "{again}"
    );
}

/// What `db migrate` says of each review it converted or left, as text and as JSON
#[test]
fn migrate_names_each_review_it_converted_and_each_it_left_with_why() {
    use atm_lib::reviews::ReviewConversion;
    let reviews = [
        ReviewConversion::Converted("CR-1-abcd".into()),
        ReviewConversion::Refused {
            review: "CR-2-beef".into(),
            reason: "round 1's diff is missing".into(),
        },
    ];
    assert_eq!(
        super::conversion_lines(&reviews),
        [
            "converted review CR-1-abcd to this atm's format",
            "left review CR-2-beef as it was: round 1's diff is missing",
        ]
    );
    assert_eq!(
        serde_json::to_value(super::ConversionReport::of(&reviews)).unwrap(),
        json!({
            "converted": ["CR-1-abcd"],
            "refused": [{"review": "CR-2-beef", "reason": "round 1's diff is missing"}],
        })
    );
    assert_eq!(super::conversion_lines(&[]), Vec::<String>::new());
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
        "[dry-run] would move tasks.json into .agentic-task-manager/, set up the folder and convert an older atm's code reviews\n"
    );
}

#[test]
fn init_refuses_a_meta_file_that_isnt_an_object_and_so_does_its_dry_run() {
    let dir = TestDir::new();
    dir.with_file("meta.json", "[1]");
    for ctx in [TEXT, DRY] {
        assert_eq!(
            db(
                &mut folder_in(&dir, json!([])),
                &["init", "--meta-file", "meta.json"],
                ctx
            )
            .unwrap_err()
            .to_string(),
            "meta.json must hold a JSON object: the meta keys to set"
        );
    }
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

/// `db init` without a meta file, where there is no task file, writes none and says so; the merge driver refuses
/// versions it can't read
#[test]
fn init_without_a_meta_file_and_a_merge_of_missing_versions() {
    let dir = TestDir::new();
    let mut f = project_folder_in(&dir);
    assert_eq!(
        db(&mut f, &["init"], TEXT).unwrap(),
        "Not in a git repository: there is no merge driver to set up.\n"
    );
    let merged = run(
        command(&["merge-driver", "base", "ours", "theirs"]),
        TEXT,
        &mut f,
    );
    assert!(merged.is_err());
}

/// Finished tasks brought back together are said to go again together
#[test]
fn finished_tasks_brought_back_together_are_said_in_the_plural() {
    let mut f = folder(
        json!([]),
        json!([{"id": "T-0", "status": "done"}, {"id": "T-9", "status": "done"}]),
        json!({}),
    );
    let out = db(&mut f, &["unarchive", "T-0", "T-9"], TEXT).unwrap();
    assert!(
        out.ends_with("T-0, T-9 are finished: the next `atm db archive` moves them back, unless reopened (`atm task state <id> todo --reason …`).\n"),
        "{out}"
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
