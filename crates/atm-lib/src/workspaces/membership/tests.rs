//! The projects a workspace lists (ATM-840): a known project joining by its ID, a picked folder joining (set up first
//! when it has none), what a picked folder can't be, and a project removed by its ID.

use std::path::PathBuf;

use atm_common::{Error, ProjectId};
use serde_json::{Value, json};

use super::super::test_support::{a_project, ids_in, in_folder, project_named, workspace_named};
use super::ProjectAddition;
use atm_common::test_dir::TestDir;

#[test]
fn a_known_project_joins_another_workspace_by_its_id() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let app = a_project(home.path(), "app");
    workspaces
        .default_workspace()
        .add_project(Some(&app.to_string_lossy()), home.path())
        .unwrap();
    let (work, default, app_id) = (
        workspace_named("work"),
        workspace_named("default"),
        project_named("app-id"),
    );
    workspaces.create(&work).unwrap();
    let added = json!(
        workspaces
            .add_known_project(&work, &default, &app_id)
            .unwrap()
    );
    assert_eq!(added["result"], json!("added"), "{added}");
    assert_eq!(ids_in(&workspaces.get(&work).unwrap()), vec!["app-id"]);
    let again = json!(
        workspaces
            .add_known_project(&work, &default, &app_id)
            .unwrap()
    );
    assert_ne!(again["result"], json!("added"), "{again}");
    assert_eq!(ids_in(&workspaces.get(&work).unwrap()), vec!["app-id"]);
    // A path for a project is never taken (ATM-841): it can't be a project's ID
    for path in ["/Users/ana/app", "../app", "~/app", "C:\\app"] {
        assert!(
            matches!(ProjectId::parse(path), Err(Error::Invalid(_))),
            "{path}"
        );
    }
    for (to, from, project) in [
        ("nope", "default", "app-id"),
        ("work", "nope", "app-id"),
        ("work", "default", "nope"),
    ] {
        assert!(
            matches!(
                workspaces.add_known_project(
                    &workspace_named(to),
                    &workspace_named(from),
                    &project_named(project)
                ),
                Err(Error::NotFound(_))
            ),
            "{to} {from} {project}"
        );
    }
}

#[test]
fn a_listed_project_is_removed_from_one_workspace_by_its_id() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let home_id = workspace_named("home");
    workspaces.create(&home_id).unwrap();
    let app = a_project(home.path(), "app");
    workspaces.add_folder(&home_id, &app).unwrap();
    workspaces
        .default_workspace()
        .add_project(Some(&app.to_string_lossy()), home.path())
        .unwrap();
    let removed = workspaces
        .remove_listed_project(&home_id, &project_named("app-id"))
        .unwrap();
    assert_eq!(removed.removed.id(), Some(&project_named("app-id")));
    assert_eq!(
        ids_in(&workspaces.get(&home_id).unwrap()),
        Vec::<String>::new()
    );
    assert_eq!(
        ids_in(&workspaces.default_workspace()),
        vec!["app-id"],
        "the other workspace keeps it"
    );
    assert!(
        app.join(atm_common::TASK_DIR).join("tasks.json").is_file(),
        "its folder stays"
    );
    for (w, p) in [("home", "app-id"), ("nope", "app-id")] {
        assert!(matches!(
            workspaces.remove_listed_project(&workspace_named(w), &project_named(p)),
            Err(Error::NotFound(_))
        ));
    }
}

/// ATM-904: a project moves in its workspace's order, before another or last, the order after given; the other
/// workspaces keep theirs; a move of or before a project it doesn't list, before itself, or in a workspace that isn't
/// there is refused
#[test]
fn a_listed_project_moves_in_its_workspaces_order() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    for name in ["app", "lib", "web"] {
        let folder = a_project(home.path(), name);
        workspaces.add_folder(&work, &folder).unwrap();
        workspaces
            .default_workspace()
            .add_project(Some(&folder.to_string_lossy()), home.path())
            .unwrap();
    }
    let place = |before: Option<&str>| super::ProjectPlace {
        before: before.map(project_named),
    };
    let moved = workspaces
        .move_listed_project(&work, &project_named("web-id"), &place(Some("app-id")))
        .unwrap();
    assert_eq!(
        json!(moved),
        json!({"workspace": "work", "projects": ["web-id", "app-id", "lib-id"]})
    );
    assert_eq!(
        ids_in(&workspaces.get(&work).unwrap()),
        vec!["web-id", "app-id", "lib-id"]
    );
    let last = workspaces
        .move_listed_project(&work, &project_named("web-id"), &place(None))
        .unwrap();
    assert_eq!(
        json!(last)["projects"],
        json!(["app-id", "lib-id", "web-id"])
    );
    assert_eq!(
        ids_in(&workspaces.default_workspace()),
        vec!["app-id", "lib-id", "web-id"],
        "the other workspace keeps its order"
    );
    for (w, p, before) in [
        ("nope", "app-id", None),
        ("work", "nope", None),
        ("work", "app-id", Some("nope")),
    ] {
        assert!(
            matches!(
                workspaces.move_listed_project(
                    &workspace_named(w),
                    &project_named(p),
                    &place(before)
                ),
                Err(Error::NotFound(_))
            ),
            "{w} {p} {before:?}"
        );
    }
    assert!(matches!(
        workspaces.move_listed_project(&work, &project_named("app-id"), &place(Some("app-id"))),
        Err(Error::Invalid(_))
    ));
}

#[test]
fn a_picked_folder_joins_with_its_project_a_folder_in_it_too() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let app = a_project(home.path(), "app");
    assert_eq!(
        json!(workspaces.add_folder(&work, &app).unwrap())["result"],
        json!("added")
    );
    std::fs::create_dir_all(app.join("src")).unwrap();
    assert!(matches!(
        workspaces.add_folder(&work, &app.join("src")).unwrap(),
        ProjectAddition::Added(_)
    ));
    assert_eq!(ids_in(&workspaces.get(&work).unwrap()), vec!["app-id"]);
}

#[test]
fn a_folder_without_a_project_says_so_and_joins_once_set_up_there_only() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let plain = home.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let none = workspaces.add_folder(&work, &plain).unwrap();
    assert!(matches!(none, ProjectAddition::NoProject(_)), "{none:?}");
    // Served in this order, the folder as atm shows a path, `/` between every part (T-480, ATM-995)
    assert_eq!(
        json!(none).to_string(),
        format!(
            r#"{{"result":"no_project","folder":{}}}"#,
            json!(atm_common::PathText::shown(&plain))
        )
    );
    assert!(
        !plain.join(atm_common::TASK_DIR).exists(),
        "nothing written"
    );
    let set = json!(workspaces.set_up_folder(&work, &plain).unwrap());
    assert_eq!(
        (&set["result"], &set["set_up"]),
        (&json!("added"), &json!(true)),
        "{set}"
    );
    let data: Value = serde_json::from_str(
        &std::fs::read_to_string(plain.join(atm_common::TASK_DIR).join("tasks.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        (&data["meta"]["project"], &data["meta"]["key"]),
        (&json!("plain"), &json!("PLAIN")),
        "{data}"
    );
    let id = data["meta"]["id"].as_str().unwrap().to_string();
    assert!(ids_in(&workspaces.get(&work).unwrap()).contains(&id));
    assert!(
        !ids_in(&workspaces.default_workspace()).contains(&id),
        "not default too"
    );
}

#[test]
fn a_folder_set_up_already_is_only_added_its_data_untouched() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let app = a_project(home.path(), "app");
    let file = app.join(atm_common::TASK_DIR).join("tasks.json");
    let before = std::fs::read_to_string(&file).unwrap();
    let again = workspaces.set_up_folder(&work, &app).unwrap();
    assert_eq!(again.set_up, Some(false), "{again:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
}

#[test]
fn a_picked_folder_that_isnt_one_or_links_its_task_folder_is_refused() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let file = home.path().join("file.txt");
    std::fs::write(&file, "text").unwrap();
    let app = a_project(home.path(), "app");
    for folder in [
        PathBuf::from("relative/app"),
        file.clone(),
        home.path().join("gone"),
    ] {
        for result in [
            workspaces.add_folder(&work, &folder).map(|a| json!(a)),
            workspaces.set_up_folder(&work, &folder).map(|a| json!(a)),
        ] {
            // Named as atm shows a path (ATM-995)
            assert_eq!(
                result.unwrap_err(),
                Error::Invalid(format!(
                    "{}: not a folder",
                    atm_common::PathText::shown(&folder)
                )),
                "{folder:?}"
            );
        }
    }
    #[cfg(unix)]
    {
        let linked = home.path().join("linked");
        std::fs::create_dir_all(&linked).unwrap();
        std::os::unix::fs::symlink(
            app.join(atm_common::TASK_DIR),
            linked.join(atm_common::TASK_DIR),
        )
        .unwrap();
        for result in [
            workspaces.add_folder(&work, &linked).map(|a| json!(a)),
            workspaces.set_up_folder(&work, &linked).map(|a| json!(a)),
        ] {
            let message = format!("{result:?}");
            assert!(result.is_err() && message.contains("symlink"), "{message}");
        }
    }
    assert!(matches!(
        workspaces.add_folder(&workspace_named("nope"), &app),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(
        workspaces.set_up_folder(&workspace_named("nope"), &app),
        Err(Error::NotFound(_))
    ));
    assert_eq!(
        ids_in(&workspaces.get(&work).unwrap()),
        Vec::<String>::new()
    );
}
