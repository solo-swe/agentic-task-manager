//! The release commands on a project in memory: what each prints, as text and as JSON, for each case it has; what a
//! refusal or a dry run leaves. The rules themselves (who may be marked, what a rename moves) are atm-lib's tests.

use serde_json::{Value, json};

use super::super::test_project::{
    DRY, JSON, TEXT, folder as in_memory, meta_now, nowhere, printed, printed_json, stored_tasks,
};
use super::{ReleaseCommand, run, version_key};
use crate::commands::WorkingFolder;

fn releases(folder: &mut WorkingFolder) -> Value {
    meta_now(folder)["releases"].clone()
}

/// `atm release edit`'s options.
#[derive(Default)]
struct Edit {
    name: Option<&'static str>,
    target: Option<&'static str>,
    released: Option<&'static str>,
    planned: bool,
    force: bool,
}

impl Edit {
    fn of(self, release_id: &str) -> ReleaseCommand {
        ReleaseCommand::Edit {
            release_id: release_id.into(),
            name: self.name.map(String::from),
            target: self.target.map(String::from),
            released: self.released.map(String::from),
            planned: self.planned,
            force: self.force,
        }
    }
}

fn edit(release_id: &str) -> ReleaseCommand {
    Edit::default().of(release_id)
}

#[test]
fn the_list_says_how_to_add_a_release_or_list_the_archived_ones_when_none_is_open() {
    let mut empty = in_memory(json!([]), json!([]), json!({}));
    run(ReleaseCommand::List { all: false }, TEXT, &mut empty).unwrap();
    assert_eq!(printed(), "No releases yet: atm release add <R>.\n");
    let mut archived = in_memory(
        json!([]),
        json!([]),
        json!({"releases": [{"id": "1.0", "state": "archived"}]}),
    );
    run(ReleaseCommand::List { all: false }, TEXT, &mut archived).unwrap();
    assert_eq!(
        printed(),
        "No open releases (--all lists the archived ones).\n"
    );
}

#[test]
fn the_list_shows_the_released_ones_by_version_then_the_planned_with_their_counts() {
    let mut folder = in_memory(
        json!([
            {"id": "T-1", "status": "done", "release": "0.10.0", "pr": {"number": 7}},
            {"id": "T-2", "status": "todo", "release": "0.10.0"},
            {"id": "T-3", "status": "done", "release": "0.9.0"}
        ]),
        json!([]),
        json!({"releases": [
            {"id": "0.10.0", "name": "Ten", "target": "2026-03-01"},
            {"id": "0.9.0", "state": "released", "released_at": "2026-02-01T10:00:00Z", "pr": {"number": 5}},
            {"id": "0.2.0", "state": "released", "released_at": "2026-01-01T10:00:00Z"}
        ]}),
    );
    run(ReleaseCommand::List { all: false }, TEXT, &mut folder).unwrap();
    let out = printed();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[0].starts_with("0.2.0"), "{out}");
    assert!(lines[0].contains("released 2026-01-01") && lines[0].contains("0 tasks"));
    assert!(lines[1].starts_with("0.9.0"), "{out}");
    assert!(lines[1].contains("PR #5") && lines[1].contains("1 task "));
    assert!(lines[1].contains("done 1 · 1 not merged"), "{out}");
    assert!(lines[2].starts_with("0.10.0") && lines[2].contains("“Ten”"));
    assert!(lines[2].contains("planned (target 2026-03-01)"), "{out}");
    assert!(lines[2].contains("done 1 · todo 1 · 1 in a PR"), "{out}");
}

#[test]
fn the_list_with_json_is_the_releases_with_their_counts() {
    let mut folder = in_memory(
        json!([]),
        json!([]),
        json!({"releases": [{"id": "1.0"}, {"id": "0.9", "state": "archived"}]}),
    );
    run(ReleaseCommand::List { all: true }, JSON, &mut folder).unwrap();
    let listed = printed_json();
    assert_eq!(
        listed.as_array().unwrap().len(),
        2,
        "--all lists the archived one"
    );
    assert_eq!(
        listed[0],
        json!({"id": "1.0", "state": "planned", "tasks": 0, "by_kind": {}, "by_stage": {}})
    );
}

#[test]
fn a_version_orders_by_its_numbers_and_an_id_that_isnt_one_after_them() {
    let mut ids = ["v1.2", "0.24.0", "next", "0.5.0", "0.5.0-rc"];
    ids.sort_by_key(|id| version_key(id));
    assert_eq!(ids, ["0.5.0", "0.5.0-rc", "0.24.0", "v1.2", "next"]);
}

#[test]
fn adding_a_release_says_its_state_and_the_tasks_of_its_prs() {
    let mut folder = in_memory(
        json!([
            {"id": "T-1", "status": "done", "pr": {"number": 3}},
            {"id": "T-2", "status": "done", "pr": {"number": 4}}
        ]),
        json!([]),
        json!({}),
    );
    let add = |id: &str, pr: Vec<i64>| ReleaseCommand::Add {
        release_id: id.into(),
        name: None,
        target: None,
        pr,
        released_at: None,
    };
    run(add("1.0", vec![]), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "Added the release “1.0” (planned).\n");
    run(add("1.1", vec![3]), TEXT, &mut folder).unwrap();
    assert_eq!(
        printed(),
        "Added the release “1.1” (planned), with the 1 task of PR #3.\n"
    );
    run(add("1.2", vec![3, 4]), TEXT, &mut folder).unwrap();
    assert_eq!(
        printed(),
        "Added the release “1.2” (planned), with the 2 tasks of PRs #3, #4.\n"
    );
    assert_eq!(
        stored_tasks(folder.project().unwrap())[1]["release"],
        json!("1.2")
    );
}

#[test]
fn adding_with_json_prints_the_release_and_its_tasks() {
    let mut folder = in_memory(json!([]), json!([]), json!({}));
    let add = ReleaseCommand::Add {
        release_id: "1.0".into(),
        name: Some("One".into()),
        target: None,
        pr: vec![],
        released_at: None,
    };
    run(add, JSON, &mut folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"release": {"id": "1.0", "name": "One", "state": "planned"}, "tasks": []})
    );
}

/// A release shipped already: at the time given, written as atm writes a time; one that isn't a time is refused and
/// nothing is added
#[test]
fn adding_a_shipped_release_takes_a_time_only() {
    let add = |released_at: &str| ReleaseCommand::Add {
        release_id: "1.0".into(),
        name: None,
        target: None,
        pr: vec![],
        released_at: Some(released_at.into()),
    };
    let mut folder = in_memory(json!([]), json!([]), json!({}));
    for text in ["yesterday", "", "2026-02-01"] {
        assert_eq!(
            run(add(text), TEXT, &mut folder).unwrap_err().to_string(),
            format!("--released-at needs a time like 2026-10-24T18:00:00Z, not '{text}'"),
            "{text}"
        );
    }
    assert_eq!(releases(&mut folder), Value::Null);
    run(add("2026-02-01T10:00:00Z"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "Added the release “1.0” (released).\n");
    assert_eq!(
        releases(&mut folder)[0]["released_at"],
        json!("2026-02-01T10:00:00Z")
    );
}

#[test]
fn a_dry_run_says_each_option_given_and_opens_no_project() {
    let add = ReleaseCommand::Add {
        release_id: "1.0".into(),
        name: Some("One".into()),
        target: Some("2026-03-01".into()),
        pr: vec![3, 4],
        released_at: Some("2026-02-01".into()),
    };
    run(add, DRY, &mut nowhere()).unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would add release 1.0 --name One --target 2026-03-01 --pr 3 --pr 4 --released-at 2026-02-01\n"
    );
    let edited = Edit {
        released: Some(""),
        name: Some("One"),
        target: Some("2026-03-01"),
        ..Edit::default()
    };
    run(edited.of("1.0"), DRY, &mut nowhere()).unwrap();
    assert_eq!(
        printed(),
        "[dry-run] would edit release 1.0 --name One --target 2026-03-01 --released (today)\n"
    );
    let planned = Edit {
        planned: true,
        ..Edit::default()
    };
    run(planned.of("1.0"), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would edit release 1.0 --planned\n");
    for (command, line) in [
        (
            ReleaseCommand::Rename {
                release_id: "1.0".into(),
                new: "1.1".into(),
            },
            "[dry-run] would rename release 1.0 to 1.1\n",
        ),
        (
            ReleaseCommand::Archive {
                release_id: "1.0".into(),
            },
            "[dry-run] would archive release 1.0\n",
        ),
    ] {
        run(command, DRY, &mut nowhere()).unwrap();
        assert_eq!(printed(), line);
    }
}

/// What can't be a release's ID is none of the project's, said with those there are; a dry run with no option names
/// the release alone
#[test]
fn a_release_that_cant_be_one_is_said_with_those_there_are_and_a_bare_dry_run_names_it() {
    let mut f = in_memory(
        json!([]),
        json!([]),
        json!({"releases": [{"id": "1.0", "name": "First one", "state": "planned"}]}),
    );
    assert_eq!(
        run(edit("First one"), TEXT, &mut f)
            .unwrap_err()
            .to_string(),
        "no release 'First one'; the releases: 1.0"
    );
    run(edit("1.0"), DRY, &mut nowhere()).unwrap();
    assert_eq!(printed(), "[dry-run] would edit release 1.0\n");
}

#[test]
fn force_without_released_is_refused_before_the_project_is_opened() {
    let forced = Edit {
        force: true,
        ..Edit::default()
    };
    assert_eq!(
        run(forced.of("1.0"), TEXT, &mut nowhere())
            .unwrap_err()
            .to_string(),
        "--force goes with --released"
    );
}

#[test]
fn an_edit_says_what_changed_or_that_nothing_did() {
    let mut folder = in_memory(
        json!([]),
        json!([]),
        json!({"releases": [{"id": "1.0", "name": "One"}]}),
    );
    run(edit("1.0"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "1.0: nothing changed\n");
    let named = Edit {
        name: Some("Uno"),
        target: Some("2026-03-01"),
        ..Edit::default()
    };
    run(named.of("1.0"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "1.0: changed name, target\n");
    let named = Edit {
        name: Some("Uno"),
        ..Edit::default()
    };
    run(named.of("1.0"), JSON, &mut folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"id": "1.0", "name": "Uno", "target": "2026-03-01", "state": "planned"})
    );
}

#[test]
fn marking_it_released_says_the_day_and_what_is_unmerged_or_still_open() {
    let mut folder = in_memory(
        json!([
            {"id": "T-1", "status": "done", "release": "1.0"},
            {"id": "T-2", "status": "todo", "release": "1.0"}
        ]),
        json!([]),
        json!({"releases": [{"id": "1.0"}]}),
    );
    let released = |force| {
        Edit {
            released: Some("2026-02-03"),
            force,
            ..Edit::default()
        }
        .of("1.0")
    };
    assert!(run(released(false), TEXT, &mut folder).is_err());
    assert_eq!(printed(), "");
    assert_eq!(
        releases(&mut folder),
        json!([{"id": "1.0"}]),
        "nothing written"
    );
    run(released(true), TEXT, &mut folder).unwrap();
    assert_eq!(
        printed(),
        "1.0: released 2026-02-03\n  done but not merged in a PR: T-1\n  still open (--force): T-2\n"
    );
    let planned = Edit {
        planned: true,
        ..Edit::default()
    };
    run(planned.of("1.0"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "1.0: planned\n");
}

#[test]
fn a_mark_with_fields_says_both_and_with_json_prints_the_release_and_its_open_tasks() {
    let mut folder = in_memory(json!([]), json!([]), json!({"releases": [{"id": "1.0"}]}));
    let both = Edit {
        name: Some("One"),
        released: Some("2026-02-03"),
        ..Edit::default()
    };
    run(both.of("1.0"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "1.0: changed name\n1.0: released 2026-02-03\n");
    let planned = Edit {
        planned: true,
        ..Edit::default()
    };
    run(planned.of("1.0"), JSON, &mut folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"release": {"id": "1.0", "name": "One", "state": "planned"}, "open": [], "unmerged": []})
    );
}

#[test]
fn a_rename_says_how_many_tasks_and_sprints_follow_it() {
    let rename = |from: &str, to: &str| ReleaseCommand::Rename {
        release_id: from.into(),
        new: to.into(),
    };
    let mut folder = in_memory(
        json!([{"id": "T-1", "release": "1.0"}, {"id": "T-2", "release": "1.0"}]),
        json!([{"id": "T-0", "release": "1.0"}]),
        json!({"releases": [{"id": "1.0"}, {"id": "2.0"}], "sprints": [{"id": "S", "release": "1.0"}]}),
    );
    run(rename("1.0", "1.1"), TEXT, &mut folder).unwrap();
    assert_eq!(
        printed(),
        "Renamed the release “1.0” to “1.1”: 3 tasks (1 archived) and 1 sprint follow it.\n"
    );
    run(rename("2.0", "2.1"), TEXT, &mut folder).unwrap();
    assert_eq!(
        printed(),
        "Renamed the release “2.0” to “2.1”: 0 tasks follow it.\n"
    );
    run(rename("1.1", "1.2"), JSON, &mut folder).unwrap();
    assert_eq!(
        printed_json(),
        json!({"from": "1.1", "to": "1.2", "tasks": 2, "archived": 1, "sprints": 1})
    );
}

#[test]
fn archiving_says_so_or_prints_the_release() {
    let archive = |id: &str| ReleaseCommand::Archive {
        release_id: id.into(),
    };
    let mut folder = in_memory(
        json!([]),
        json!([]),
        json!({"releases": [{"id": "1.0"}, {"id": "2.0"}]}),
    );
    run(archive("1.0"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "Archived the release “1.0”.\n");
    run(archive("2.0"), JSON, &mut folder).unwrap();
    assert_eq!(printed_json(), json!({"id": "2.0", "state": "archived"}));
    assert!(run(archive("3.0"), TEXT, &mut folder).is_err());
    assert_eq!(printed(), "");
}

#[test]
fn the_notes_are_markdown_by_type_with_what_isnt_done_last() {
    let notes = |id: &str| ReleaseCommand::Notes {
        release_id: id.into(),
    };
    let mut folder = in_memory(
        json!([
            {"id": "T-1", "status": "done", "type": "feature", "name": "Feat", "release": "1.0",
             "notes": [{"kind": "outcome", "text": "it works"}]},
            {"id": "T-2", "status": "done", "type": "bugfix", "name": "Fix", "release": "1.0"},
            {"id": "T-3", "status": "blocked", "name": "Wait", "release": "1.0"},
            {"id": "T-4", "status": "done", "release": "1.0"}
        ]),
        json!([]),
        json!({"releases": [{"id": "1.0", "name": "One"}, {"id": "2.0"}]}),
    );
    run(notes("1.0"), TEXT, &mut folder).unwrap();
    assert_eq!(
        printed(),
        "# 1.0 “One”\n\n## Feature\n\n- **T-1** Feat: it works\n\n## Bugfix\n\n- **T-2** Fix\n\n\
         ## None\n\n- **T-4** None\n\n## Not done yet\n\n- T-3 Wait (blocked)\n"
    );
    run(notes("2.0"), TEXT, &mut folder).unwrap();
    assert_eq!(printed(), "# 2.0\n\nNothing done in it yet.\n");
    run(notes("2.0"), JSON, &mut folder).unwrap();
    assert_eq!(
        printed_json()["release"],
        json!({"id": "2.0", "state": "planned"})
    );
}

#[test]
fn a_command_in_a_folder_without_a_project_says_so() {
    assert!(run(ReleaseCommand::List { all: false }, TEXT, &mut nowhere()).is_err());
    assert_eq!(printed(), "");
}
