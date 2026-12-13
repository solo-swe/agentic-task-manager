//! The user's workspaces, kept in memory: `default` always there, others made, renamed and deleted (an ID that isn't
//! one refused as the caller needs), the last opened following a rename, and the summary of them all.

use atm_common::{Error, WorkspaceId};
use serde_json::json;

use super::test_support::{a_project, in_memory, workspace_named};
use super::workspace_id;
use atm_common::test_dir::TestDir;

#[test]
fn default_is_always_there_and_others_once_made() {
    let workspaces = in_memory();
    let work = workspace_named("work");
    assert_eq!(workspaces.ids(), vec!["default".to_string()]);
    assert!(
        workspaces.get(&WorkspaceId::default_workspace()).is_some()
            && workspaces.get(&work).is_none()
    );
    assert!(workspaces.create(&work).unwrap());
    assert!(!workspaces.create(&work).unwrap(), "there already");
    assert!(
        !workspaces
            .create(&WorkspaceId::default_workspace())
            .unwrap(),
        "always there"
    );
    assert!(matches!(WorkspaceId::parse("../x"), Err(Error::Invalid(_))));
    assert_eq!(workspaces.ids(), vec!["default".to_string(), "work".into()]);
    assert_eq!(workspaces.get(&work).unwrap().id(), "work");
    assert!(matches!(workspace_id(".."), Err(Error::NotFound(_))));
    assert_eq!(workspaces.default_workspace().id(), "default");
    // Opened once and kept: the same workspace each time
    assert!(std::sync::Arc::ptr_eq(
        &workspaces.get(&work).unwrap(),
        &workspaces.get(&work).unwrap()
    ));
}

#[test]
fn workspaces_are_renamed_and_deleted_but_default_stays() {
    let workspaces = in_memory();
    let work = workspace_named("work");
    let client = workspace_named("client");
    assert!(workspaces.create(&work).unwrap());
    workspaces.opened(&work).unwrap();
    let before = workspaces.get(&work).unwrap();
    workspaces.rename(&work, &client).unwrap();
    assert_eq!(
        workspaces.ids(),
        vec!["default".to_string(), "client".into()]
    );
    assert_eq!(workspaces.recent(), "client", "the last opened follows it");
    assert!(
        workspaces.get(&work).is_none(),
        "forgotten under its old ID"
    );
    assert!(!std::sync::Arc::ptr_eq(
        &before,
        &workspaces.get(&client).unwrap()
    ));
    // (the rename, what it is refused with)
    for (from, to, refused) in [
        ("client", "default", "Refused"),
        ("default", "x", "Refused"),
        ("nope", "x", "NotFound"),
    ] {
        let error = workspaces
            .rename(&workspace_named(from), &workspace_named(to))
            .unwrap_err();
        assert!(
            format!("{error:?}").starts_with(refused),
            "{from} → {to}: {error:?}"
        );
    }
    // An ID that isn't one: no workspace to rename from, no ID to rename to
    assert!(matches!(workspace_id("../x"), Err(Error::NotFound(_))));
    assert!(matches!(WorkspaceId::parse("../x"), Err(Error::Invalid(_))));
    let other = workspace_named("other");
    assert!(workspaces.create(&other).unwrap());
    assert!(matches!(
        workspaces.rename(&client, &other),
        Err(Error::Invalid(_))
    ));
    // Renaming one that wasn't the last opened leaves the last opened as it is
    workspaces
        .rename(&other, &workspace_named("elsewhere"))
        .unwrap();
    assert_eq!(workspaces.recent(), "client");
    assert!(matches!(
        workspaces.delete(&WorkspaceId::default_workspace()),
        Err(Error::Refused(_))
    ));
    workspaces.delete(&client).unwrap();
    assert!(workspaces.get(&client).is_none());
    assert!(
        matches!(workspaces.delete(&client), Err(Error::NotFound(_))),
        "client"
    );
    assert!(matches!(workspace_id("../x"), Err(Error::NotFound(_))));
    assert_eq!(workspaces.recent(), "default");
}

#[test]
fn the_summary_lists_each_workspace_in_order_with_its_projects_and_look() {
    let folders = TestDir::new();
    let workspaces = in_memory();
    let app = a_project(folders.path(), "app");
    workspaces
        .default_workspace()
        .add_project(Some(&app.to_string_lossy()), folders.path())
        .unwrap();
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    workspaces
        .edit(&work, Some("Work"), None, Some("green"))
        .unwrap();
    // Served in this order, the look after the count and only what is set
    assert_eq!(
        json!(workspaces.summary()).to_string(),
        r#"{"workspaces":[{"id":"default","projects":1},{"id":"work","projects":0,"name":"Work","color":"green"}],"recent":"default"}"#
    );
}
