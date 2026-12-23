//! `atm workspace` on the workspaces of a state folder of the test's own (its project's environment names it): each
//! command, what it prints in text and JSON, its dry run and what it refuses. A project added is a folder with a task
//! file in the test's folder.

use atm_common::Result;
use serde_json::{Value, json};

use atm_common::test_dir::TestDir;

use super::super::test_project::{DRY, JSON, TEXT, command, folder_in, printed};
use super::{WorkspaceCommand, describe_look, entry_to_remove, run};
use crate::commands::{Context, WorkingFolder};

fn workspace(f: &WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    run(command::<WorkspaceCommand>(words), ctx, f)?;
    Ok(printed())
}

fn json_of(f: &WorkingFolder, words: &[&str]) -> Value {
    serde_json::from_str(&workspace(f, words, JSON).unwrap()).unwrap()
}

const TASKS: &str = r#"{"meta": {"project": "Web"}, "tasks": []}"#;

#[test]
fn a_new_state_folder_has_only_default_with_no_projects() {
    let dir = TestDir::new();
    let f = folder_in(&dir, json!([]));
    assert_eq!(
        workspace(&f, &["list"], TEXT).unwrap(),
        "default  0 projects\n"
    );
    assert_eq!(
        workspace(&f, &["projects"], TEXT).unwrap(),
        "No projects in default. `atm workspace add-project` adds this folder's; atm adds a project when it runs there.\n"
    );
    assert!(
        workspace(&f, &["projects", "nope"], TEXT)
            .unwrap_err()
            .to_string()
            .starts_with("no workspace nope")
    );
}

#[test]
fn a_workspace_is_made_renamed_moved_and_deleted() {
    let dir = TestDir::new();
    let f = folder_in(&dir, json!([]));
    assert_eq!(
        workspace(&f, &["create", "work"], TEXT).unwrap(),
        "Made the workspace work. `atm workspace add-project work [FOLDER]` adds a project.\n"
    );
    assert_eq!(
        workspace(&f, &["create", "work"], TEXT).unwrap(),
        "There is a workspace work already.\n"
    );
    assert_eq!(
        json_of(&f, &["create", "home"]),
        json!({"workspace": "home", "created": true})
    );
    assert_eq!(
        workspace(&f, &["projects", "work"], TEXT).unwrap(),
        "No projects in work. `atm workspace add-project work [FOLDER]` adds one.\n"
    );
    assert_eq!(
        workspace(&f, &["rename", "work", "job"], TEXT).unwrap(),
        "Renamed the workspace work to job.\n"
    );
    assert_eq!(
        json_of(&f, &["rename", "job", "work"]),
        json!({"workspace": "work", "was": "job"})
    );
    assert_eq!(
        workspace(&f, &["move", "work", "--before", "home"], TEXT).unwrap(),
        "Moved the workspace work before home: default, work, home.\n"
    );
    assert_eq!(
        json_of(&f, &["move", "work"]),
        json!({"workspace": "work", "order": ["default", "home", "work"]})
    );
    assert_eq!(
        workspace(&f, &["delete", "home"], TEXT).unwrap(),
        "Deleted the workspace home; its projects are where they were.\n"
    );
    assert_eq!(
        json_of(&f, &["delete", "work"]),
        json!({"workspace": "work", "deleted": true})
    );
    assert!(workspace(&f, &["delete", "default"], TEXT).is_err());
    assert!(workspace(&f, &["rename", "default", "x"], TEXT).is_err());
}

#[test]
fn a_workspaces_look_is_changed_and_listed() {
    let dir = TestDir::new();
    let f = folder_in(&dir, json!([]));
    workspace(&f, &["create", "work"], TEXT).unwrap();
    assert_eq!(
        workspace(&f, &["edit", "work"], TEXT)
            .unwrap_err()
            .to_string(),
        "say what to change: --name, --icon or --tint (an empty value clears one)"
    );
    assert_eq!(
        workspace(
            &f,
            &[
                "edit",
                "work",
                "--name",
                "Work",
                "--icon",
                "briefcase",
                "--tint",
                "blue"
            ],
            TEXT
        )
        .unwrap(),
        "work: briefcase \"Work\", blue\n"
    );
    let listed = workspace(&f, &["list"], TEXT).unwrap();
    assert!(
        listed.contains("work     0 projects  briefcase \"Work\" blue\n"),
        "{listed}"
    );
    let edited = json_of(&f, &["edit", "work", "--tint", ""]);
    assert_eq!(edited["look"]["color"], Value::Null, "{edited}");
    let summary = json_of(&f, &["list"]);
    assert_eq!(
        summary["workspaces"].as_array().map(Vec::len),
        Some(2),
        "{summary}"
    );
}

#[test]
fn a_look_in_words_names_what_is_set() {
    use atm_common::WorkspaceLook;
    let look = |icon: Option<&str>, name: Option<&str>, color: Option<&str>| WorkspaceLook {
        icon: icon.map(String::from),
        name: name.map(String::from),
        color: color.map(String::from),
    };
    for (given, said) in [
        (look(None, None, None), "w: as its ID, no icon or color"),
        (look(None, None, Some("red")), "w: red"),
        (look(Some("house"), None, None), "w: house"),
        (look(None, Some("Home"), Some("red")), "w: \"Home\", red"),
    ] {
        assert_eq!(describe_look("w", &given), said);
    }
}

/// Box's entry of its workspace `workspace`: the project `(id, name)`, or all of that workspace's (none)
fn remote(workspace: &str, project: Option<(&str, &str)>) -> atm_lib::workspaces::RemoteListEntry {
    use atm_common::{MachineId, ProjectId, WorkspaceId};
    atm_lib::workspaces::RemoteListEntry {
        machine: MachineId::parse("box").unwrap(),
        machine_name: "Build box".into(),
        machine_os: None,
        workspace: WorkspaceId::parse(workspace).unwrap(),
        all: project.is_none(),
        id: project.map(|(id, _)| ProjectId::parse(id).unwrap()),
        name: project.map(|(_, name)| name.to_string()),
    }
}

/// The entry of `listed` `remove-project --machine` takes off for `named`, in words: `atm of work`, `all of games`
fn removed(
    listed: &[atm_lib::workspaces::RemoteListEntry],
    named: Option<&str>,
) -> Result<Option<String>> {
    Ok(entry_to_remove(listed, named)?.map(|e| match &e.id {
        Some(id) => format!("{id} of {}", e.workspace),
        None => format!("all of {}", e.workspace),
    }))
}

/// ATM-1107: the machine's entry `remove-project --machine` takes off, of those it lists (of the server workspace
/// given, or of all of them): the one found by its ID there, else its name, or all of the one workspace's
#[test]
fn the_entry_removed_is_the_one_listed_by_its_id_or_name_or_all_of_one_workspaces() {
    let atm_of_work = remote("work", Some(("atm", "ATM")));
    let lab_named_atm = remote("work", Some(("lab", "atm")));
    let web = remote("work", Some(("web", "Web site")));
    let all_of_games = remote("games", None);
    let all_of_work = remote("work", None);
    let cases = [
        ("nothing listed", vec![], Some("atm"), None),
        (
            "by its ID",
            vec![web.clone(), atm_of_work.clone()],
            Some("atm"),
            Some("atm of work"),
        ),
        (
            "by its name, any case",
            vec![web.clone(), atm_of_work.clone()],
            Some("WEB SITE"),
            Some("web of work"),
        ),
        (
            "its ID first, over another's name",
            vec![lab_named_atm, atm_of_work.clone()],
            Some("atm"),
            Some("atm of work"),
        ),
        (
            "a project not listed",
            vec![web, all_of_games.clone()],
            Some("lab"),
            None,
        ),
        (
            "never all of a workspace's for a project",
            vec![all_of_work],
            Some("work"),
            None,
        ),
        (
            "all of the one workspace's",
            vec![atm_of_work.clone(), all_of_games],
            None,
            Some("all of games"),
        ),
        ("no all of a workspace's", vec![atm_of_work], None, None),
        (
            "its workspace given: the one listed of it",
            vec![remote("default", Some(("atm", "ATM")))],
            Some("ATM"),
            Some("atm of default"),
        ),
    ];
    for (case, listed, named, expected) in cases {
        assert_eq!(
            removed(&listed, named).unwrap().as_deref(),
            expected,
            "{case}"
        );
    }
}

/// ATM-1107: several entries found are refused, each named, with what tells them apart: their IDs, their workspaces
/// there, or either
#[test]
fn several_entries_found_are_refused_saying_what_tells_them_apart() {
    let atm_of_work = remote("work", Some(("atm", "ATM")));
    let cases = [
        (
            "the project in two of its workspaces: by its workspace there",
            vec![atm_of_work.clone(), remote("default", Some(("atm", "ATM")))],
            Some("atm"),
            "the workspace lists 2 entries for atm: atm of work, atm of default; name its workspace there with --server-workspace",
        ),
        (
            "a name two of one workspace's projects have: by its ID",
            vec![
                atm_of_work.clone(),
                remote("work", Some(("lab", "atm"))),
                remote("work", Some(("web", "Web site"))),
            ],
            Some("ATM"),
            "the workspace lists 2 entries for ATM: atm of work, lab of work; name one by its ID",
        ),
        (
            "a name two projects of two workspaces have: either",
            vec![atm_of_work.clone(), remote("default", Some(("lab", "atm")))],
            Some("ATM"),
            "atm of work, lab of default; name one by its ID, or its workspace there with --server-workspace",
        ),
        (
            "all of two workspaces': by its workspace there",
            vec![remote("games", None), remote("work", None)],
            None,
            "the workspace lists 2 entries for all of a workspace's projects: all projects of games, all projects of work; name its workspace there with --server-workspace",
        ),
        (
            "the same entry twice: neither tells them apart",
            vec![atm_of_work.clone(), atm_of_work],
            Some("atm"),
            "atm of work, atm of work; name one by its ID, and its workspace there with --server-workspace",
        ),
    ];
    for (case, listed, named, message) in cases {
        let error = removed(&listed, named).unwrap_err().to_string();
        assert!(error.ends_with(message), "{case}: {error}");
    }
}

#[test]
fn a_project_is_added_listed_and_removed_and_prune_finds_none_gone() {
    let dir = TestDir::new();
    dir.with_file("web/.agentic-task-manager/tasks.json", TASKS);
    dir.with_file("old/.agentic-task-manager/tasks.json", TASKS);
    let f = folder_in(&dir, json!([]));
    // A project's ID is atm's, made from its folder: the line is its ID, its name, its folder
    let added = workspace(&f, &["add-project", "default", "web"], TEXT).unwrap();
    let id = added
        .strip_prefix("Added to default: ")
        .and_then(|rest| rest.split("  ").next())
        .unwrap_or_else(|| panic!("{added}"))
        .to_string();
    assert!(
        added.starts_with(&format!("Added to default: {id}  Web  ")),
        "{added}"
    );
    let again = workspace(&f, &["add-project", "default", "web"], TEXT).unwrap();
    assert!(
        again.starts_with(&format!("Already in default: {id}  Web  ")),
        "{again}"
    );
    let listed = workspace(&f, &["projects"], TEXT).unwrap();
    assert!(
        listed.starts_with(&format!("{id}  Web  ")) && !listed.contains("(not found)"),
        "{listed}"
    );
    assert_eq!(
        workspace(&f, &["list"], TEXT).unwrap(),
        "default  1 project\n"
    );
    let removed = workspace(&f, &["remove-project", &id], TEXT).unwrap();
    assert!(
        removed.starts_with(&format!("Removed from default: {id}  Web  ")),
        "{removed}"
    );
    assert_eq!(
        workspace(&f, &["prune"], TEXT).unwrap(),
        "Nothing to prune: every project in default is there.\n"
    );
    assert!(json_of(&f, &["add-project", "default", "old"]).is_object());
    assert!(json_of(&f, &["projects"]).is_object());
    assert!(workspace(&f, &["remove-project", "default", "nope"], TEXT).is_err());
    assert!(workspace(&f, &["add-project", "default", "nowhere"], TEXT).is_err());
}

/// A project whose folder is gone is pruned, said line by line or as JSON; removed as JSON it is the entry
#[test]
fn prune_removes_the_projects_whose_folder_is_gone() {
    let dir = TestDir::new();
    dir.with_file("web/.agentic-task-manager/tasks.json", TASKS);
    dir.with_file("old/.agentic-task-manager/tasks.json", TASKS);
    let f = folder_in(&dir, json!([]));
    workspace(&f, &["add-project", "default", "web"], TEXT).unwrap();
    json_of(&f, &["add-project", "default", "old"]);
    std::fs::remove_dir_all(dir.path().join("old")).unwrap();
    let pruned = workspace(&f, &["prune"], TEXT).unwrap();
    assert!(
        pruned.starts_with("Removed from default: ") && pruned.contains("  Web  "),
        "{pruned}"
    );
    assert_eq!(pruned.lines().count(), 1, "{pruned}");
    std::fs::remove_dir_all(dir.path().join("web")).unwrap();
    let pruned = json_of(&f, &["prune"]);
    assert_eq!(
        pruned["removed"].as_array().map(Vec::len),
        Some(1),
        "{pruned}"
    );
    dir.with_file("web/.agentic-task-manager/tasks.json", TASKS);
    let added = json_of(&f, &["add-project", "default", "web"]);
    let id = added["project"]["id"].as_str().unwrap().to_string();
    let removed = json_of(&f, &["remove-project", &id]);
    assert_eq!(removed["removed"]["id"], json!(id), "{removed}");
}

/// A workspace file atm can't read is moved aside, said, and an empty one started
#[test]
fn an_unreadable_workspace_is_moved_aside_and_said() {
    let dir = TestDir::new();
    dir.with_file("web/.agentic-task-manager/tasks.json", TASKS);
    let f = folder_in(&dir, json!([]));
    workspace(&f, &["list"], TEXT).unwrap();
    dir.with_file("state/workspaces/default.conf", "{");
    let added = workspace(&f, &["add-project", "default", "web"], TEXT).unwrap();
    assert!(
        added.starts_with(
            "The workspace default (workspaces/default.conf) was unreadable: moved it to "
        ),
        "{added}"
    );
    std::fs::remove_dir_all(dir.path().join("web")).unwrap();
    dir.with_file("state/workspaces/default.conf", "{");
    let pruned = workspace(&f, &["prune"], TEXT).unwrap();
    assert!(pruned.contains("was unreadable: moved it to "), "{pruned}");
}

#[test]
fn each_change_s_dry_run_says_it_and_changes_nothing() {
    let dir = TestDir::new();
    let f = folder_in(&dir, json!([]));
    workspace(&f, &["create", "work"], TEXT).unwrap();
    for (words, would) in [
        (vec!["create", "x"], "make the workspace x"),
        (vec!["delete", "work"], "delete the workspace work"),
        (
            vec!["rename", "work", "job"],
            "rename the workspace work to job",
        ),
        (
            vec!["edit", "work", "--name", "W"],
            "change how the workspace work looks",
        ),
        (vec!["move", "work"], "move the workspace work to the end"),
        (
            vec!["move", "work", "--before", "default"],
            "move the workspace work before default",
        ),
        (
            vec!["add-project", "work"],
            "add this folder to the workspace work",
        ),
        (
            vec!["add-project", "work", "web"],
            "add web to the workspace work",
        ),
        (
            vec!["remove-project", "work", "web"],
            "remove web from the workspace work",
        ),
        (
            vec!["prune", "work"],
            "remove the projects whose folder is gone from the workspace work",
        ),
    ] {
        assert_eq!(
            workspace(&f, &words, DRY).unwrap(),
            format!("[dry-run] would {would}\n"),
            "{words:?}"
        );
    }
    assert_eq!(
        workspace(&f, &["list"], TEXT).unwrap(),
        "default  0 projects  (opened last)\nwork     0 projects\n"
    );
}
