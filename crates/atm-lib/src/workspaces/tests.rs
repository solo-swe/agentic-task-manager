//! A state folder's workspaces, in a test's own folder: `default` always there, others made, renamed and deleted, the
//! last opened following a rename, and the summary of them all.

use atm_common::Error;
use atm_db::registry::FileRegistry;
use serde_json::json;

use super::Workspaces;
use super::test_support::a_project;
use crate::test_dir::TestDir;

#[test]
fn default_is_always_there_and_others_once_made() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    assert_eq!(workspaces.ids(), vec!["default".to_string()]);
    assert!(workspaces.get("default").is_some() && workspaces.get("work").is_none());
    assert!(workspaces.create("work").unwrap());
    assert!(!workspaces.create("work").unwrap(), "there already");
    assert!(workspaces.create("../x").is_err());
    assert_eq!(workspaces.ids(), vec!["default".to_string(), "work".into()]);
    assert_eq!(workspaces.get("work").unwrap().id(), "work");
    assert!(workspaces.get("..").is_none());
    assert_eq!(workspaces.default_workspace().id(), "default");
    // Opened once and kept: the same workspace each time
    assert!(std::sync::Arc::ptr_eq(
        &workspaces.get("work").unwrap(),
        &workspaces.get("work").unwrap()
    ));
}

#[test]
fn workspaces_are_renamed_and_deleted_but_default_stays() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    assert!(workspaces.create("work").unwrap());
    workspaces.opened("work").unwrap();
    workspaces.rename("work", "client").unwrap();
    assert_eq!(
        workspaces.ids(),
        vec!["default".to_string(), "client".into()]
    );
    assert_eq!(workspaces.recent(), "client", "the last opened follows it");
    assert!(workspaces.get("work").is_none());
    assert!(matches!(
        workspaces.rename("client", "default"),
        Err(Error::Refused(_))
    ));
    assert!(matches!(
        workspaces.rename("default", "x"),
        Err(Error::Refused(_))
    ));
    assert!(matches!(
        workspaces.rename("nope", "x"),
        Err(Error::NotFound(_))
    ));
    assert!(workspaces.create("other").unwrap());
    assert!(matches!(
        workspaces.rename("client", "other"),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        workspaces.rename("client", "../x"),
        Err(Error::Invalid(_))
    ));
    // Renaming one that wasn't the last opened leaves the last opened as it is
    workspaces.rename("other", "elsewhere").unwrap();
    assert_eq!(workspaces.recent(), "client");
    assert!(matches!(
        workspaces.delete("default"),
        Err(Error::Refused(_))
    ));
    workspaces.delete("client").unwrap();
    assert!(matches!(
        workspaces.delete("client"),
        Err(Error::NotFound(_))
    ));
    assert_eq!(workspaces.recent(), "default");
}

#[test]
fn the_summary_lists_each_workspace_in_order_with_its_projects_and_look() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    let app = a_project(home.path(), "app");
    workspaces
        .default_workspace()
        .add_project(Some(&app.to_string_lossy()), home.path())
        .unwrap();
    workspaces.create("work").unwrap();
    FileRegistry::workspace(home.path(), "work")
        .edit_look(Some("Work"), None, Some("green"))
        .unwrap();
    assert_eq!(
        workspaces.summary(),
        json!({
            "workspaces": [
                {"id": "default", "projects": 1},
                {"id": "work", "projects": 0, "name": "Work", "color": "green"}
            ],
            "recent": "default"
        })
    );
}
