//! A workspace's projects in a test's own folders, outside git, each opened through the test runtime's file scheme: a
//! project added by a folder in it (its root, as version control names it), what can't be added, a project removed by
//! its ID or a path, and the missing ones listed and pruned, judged by opening them.

use std::path::Path;

use atm_common::{Error, PathText, ProjectId, TASK_DIR};
use serde_json::{Value, json};

use super::super::test_support::{
    a_project, a_project_with, ids_in, in_folder, listing_in_default,
};
use super::expand_home_in;
use atm_common::test_dir::TestDir;

/// Adding a project from a folder inside it lists it once, by its root
#[test]
fn a_project_is_added_by_a_folder_in_it_once() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let app = a_project(home.path(), "app");
    let default = workspaces.default_workspace();
    let added = json!(default.add_project(Some("app"), home.path()).unwrap());
    assert_eq!(
        (&added["result"], &added["project"]["path"]),
        (&json!("added"), &json!(app.shown())),
        "{added}"
    );
    let again = json!(default.add_project(None, &app.join(TASK_DIR)).unwrap());
    assert_eq!(again["result"], json!("unchanged"), "{again}");
    assert_eq!(ids_in(&default), vec!["app-id"]);
}

/// Not a folder, a folder with no task data, and a project that opted out of the dashboard are refused, nothing
/// written
#[test]
fn what_isnt_a_listed_project_is_refused_and_nothing_written() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    std::fs::create_dir_all(home.path().join("empty")).unwrap();
    let out = home.path().join("out");
    std::fs::create_dir_all(out.join(TASK_DIR)).unwrap();
    std::fs::write(
        out.join(TASK_DIR).join("tasks.json"),
        json!({"meta": {"dashboard": {"listed": false}}, "tasks": []}).to_string(),
    )
    .unwrap();
    let default = workspaces.default_workspace();
    // (the target, what the message says, the exit code)
    for (target, says, code) in [
        ("nowhere", "nowhere: not a directory", 2),
        ("empty", "no task data in ", 1),
        ("out", "opts out of the dashboard", 1),
    ] {
        let error = default.add_project(Some(target), home.path()).unwrap_err();
        assert!(error.to_string().contains(says), "{target}: {error}");
        assert_eq!(error.code(), code, "{target}");
    }
    assert_eq!(
        ids_in(&default),
        Vec::<String>::new(),
        "nothing was written"
    );
}

/// A project is removed by its ID, by its path (`~` the runtime's home folder), or by a folder inside it; an unknown
/// one is an error
#[test]
fn a_project_is_removed_by_its_id_a_path_or_a_folder_in_it() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let default = workspaces.default_workspace();
    for name in ["one", "two", "three"] {
        a_project(home.path(), name);
        default.add_project(Some(name), home.path()).unwrap();
    }
    let removed = |target: &str, cwd: &Path| {
        default
            .remove_project(target, cwd)
            .unwrap()
            .removed
            .id()
            .map(ProjectId::to_string)
    };
    assert_eq!(removed("one-id", home.path()), Some("one-id".into()));
    assert_eq!(removed("two", home.path()), Some("two-id".into()));
    assert_eq!(
        removed(TASK_DIR, &home.path().join("three")),
        Some("three-id".into())
    );
    assert_eq!(ids_in(&default), Vec::<String>::new());
    let error = default.remove_project("one", home.path()).unwrap_err();
    assert_eq!(
        error.to_string(),
        "no project one in the workspace default (see `atm workspace projects`)"
    );
    assert!(matches!(
        default.remove_project("", home.path()),
        Err(Error::Invalid(_))
    ));
}

/// A project is missing when it can't be opened at its address or its store holds no task data, whichever scheme it
/// is of: listed so, and pruned
#[test]
fn the_missing_projects_are_listed_so_and_pruned() {
    let home = TestDir::new();
    let here = a_project_with(home.path(), "here", &json!([]));
    let broken = a_project_with(home.path(), "broken", &json!(["not a task"]));
    let emptied = home.path().join("emptied");
    std::fs::create_dir_all(emptied.join(TASK_DIR)).unwrap();
    let entry = |id: &str, path: &str| json!({"id": id, "name": id, "path": path});
    listing_in_default(
        home.path(),
        &json!([
            entry("here", &here.shown()),
            entry("broken", &broken.shown()),
            entry("gone", &home.path().join("gone").shown()),
            entry("emptied", &emptied.shown()),
            entry("elsewhere", "nowhere:app"),
        ]),
    );
    let workspaces = in_folder(home.path());
    let default = workspaces.default_workspace();
    let list = json!(default.list_projects().unwrap());
    let missing: Vec<(&Value, &Value)> = list["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (&p["id"], &p["missing"]))
        .collect();
    assert_eq!(
        missing,
        [
            (&json!("here"), &json!(false)),
            (&json!("broken"), &json!(false)),
            (&json!("gone"), &json!(true)),
            (&json!("emptied"), &json!(true)),
            (&json!("elsewhere"), &json!(true)),
        ]
    );
    let pruned = default.prune().unwrap();
    assert_eq!(pruned.removed.len(), 3);
    assert_eq!(ids_in(&default), vec!["here", "broken"]);
}

/// A project whose task data is malformed is added all the same, so the dashboard can say what is wrong with it
#[test]
fn a_project_with_malformed_task_data_is_added() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    a_project_with(home.path(), "broken", &json!(["not a task"]));
    let default = workspaces.default_workspace();
    default.add_project(Some("broken"), home.path()).unwrap();
    assert_eq!(ids_in(&default), vec!["broken-id"]);
}

/// `~` and `~/…` are in the home folder; another path, or one without a home folder, as it is
#[test]
fn a_tilde_is_the_home_folder() {
    let home = || Some(Path::new("/home/ana"));
    assert_eq!(expand_home_in("~", home()), Path::new("/home/ana"));
    assert_eq!(expand_home_in("~/p", home()), Path::new("/home/ana/p"));
    assert_eq!(expand_home_in("~ana/p", home()), Path::new("~ana/p"));
    assert_eq!(expand_home_in("~/p", None), Path::new("~/p"));
    assert_eq!(expand_home_in("/abs", home()), Path::new("/abs"));
}
