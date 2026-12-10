//! The projects a workspace lists (ATM-840): a known project joining by its ID, a picked folder joining (set up first
//! when it has none), what a picked folder can't be, a project removed by its ID, and projects sharing a short name.

use std::path::PathBuf;

use atm_common::{Error, ProjectAddress, ProjectId, WorkspaceId};
use serde_json::{Value, json};

use super::super::Workspaces;
use super::super::test_support::{a_project, ids_in, project_named, workspace_named};
use super::FolderAddition;
use atm_common::test_dir::TestDir;

#[test]
fn a_known_project_joins_another_workspace_by_its_id() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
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
    let added = workspaces
        .add_known_project(&work, &default, &app_id)
        .unwrap()
        .to_value();
    assert_eq!(added["result"], json!("added"), "{added}");
    assert_eq!(ids_in(&workspaces.get(&work).unwrap()), vec!["app-id"]);
    let again = workspaces
        .add_known_project(&work, &default, &app_id)
        .unwrap()
        .to_value();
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
    let workspaces = Workspaces::at(home.path());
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

#[test]
fn a_picked_folder_joins_with_its_project_a_folder_in_it_too() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let app = a_project(home.path(), "app");
    assert_eq!(
        workspaces.add_folder(&work, &app).unwrap().to_value()["result"],
        json!("added")
    );
    std::fs::create_dir_all(app.join("src")).unwrap();
    assert!(matches!(
        workspaces.add_folder(&work, &app.join("src")).unwrap(),
        FolderAddition::Added(_)
    ));
    assert_eq!(ids_in(&workspaces.get(&work).unwrap()), vec!["app-id"]);
}

#[test]
fn a_folder_without_a_project_says_so_and_joins_once_set_up_there_only() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let plain = home.path().join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let none = workspaces.add_folder(&work, &plain).unwrap();
    assert!(matches!(none, FolderAddition::NoProject(_)), "{none:?}");
    // Served in this order
    assert_eq!(
        none.to_value().to_string(),
        format!(
            r#"{{"result":"no_project","folder":{}}}"#,
            json!(plain.to_string_lossy())
        )
    );
    assert!(
        !plain.join(atm_common::TASK_DIR).exists(),
        "nothing written"
    );
    let set = workspaces.set_up_folder(&work, &plain).unwrap().to_value();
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
    let workspaces = Workspaces::at(home.path());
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
    let workspaces = Workspaces::at(home.path());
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
            workspaces.add_folder(&work, &folder).map(|a| a.to_value()),
            workspaces
                .set_up_folder(&work, &folder)
                .map(|a| a.to_value()),
        ] {
            assert!(
                matches!(result, Err(Error::Invalid(_))),
                "{folder:?}: {result:?}"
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
            workspaces.add_folder(&work, &linked).map(|a| a.to_value()),
            workspaces
                .set_up_folder(&work, &linked)
                .map(|a| a.to_value()),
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

#[test]
fn the_projects_sharing_a_short_name_are_found_in_every_workspace_but_the_one_asking() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    let keyed = |name: &str, key: &str| {
        let folder = home.path().join(name);
        let file = folder.join(atm_common::TASK_DIR).join("tasks.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let meta = json!({"id": format!("{name}-id"), "project": name, "format": 2, "key": key, "next_number": 1});
        std::fs::write(&file, json!({"meta": meta, "tasks": []}).to_string()).unwrap();
        folder
    };
    let (mine, other, unrelated) = (
        keyed("mine", "ATM"),
        keyed("other", "atm"),
        keyed("unrelated", "XYZ"),
    );
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    for folder in [&mine, &other, &unrelated] {
        workspaces
            .default_workspace()
            .add_project(Some(&folder.to_string_lossy()), home.path())
            .unwrap();
    }
    workspaces.add_folder(&work, &other).unwrap();
    let mine = ProjectAddress::of_folder(&mine);
    assert_eq!(
        workspaces.key_users("ATM", Some(&mine)),
        [
            (workspace_named("default"), "other".to_string()),
            (work, "other".to_string())
        ]
    );
    assert_eq!(
        workspaces.key_users("NONE", Some(&mine)),
        Vec::<(WorkspaceId, String)>::new()
    );
}
