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
    assert!(matches!(workspace_id("../x"), Err(Error::NotFound(_))));
    assert!(matches!(WorkspaceId::parse("../x"), Err(Error::Invalid(_))));
    let other = workspace_named("other");
    assert!(workspaces.create(&other).unwrap());
    assert!(matches!(
        workspaces.rename(&client, &other),
        Err(Error::Invalid(_))
    ));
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
fn a_due_sync_goes_to_each_project_default_lists_and_each_store_answers() {
    let folders = TestDir::new();
    let workspaces = in_memory();
    assert!(workspaces.sync_due().is_empty(), "no project, no sync");
    for name in ["app", "lib"] {
        let project = a_project(folders.path(), name);
        workspaces
            .default_workspace()
            .add_project(Some(&project.to_string_lossy()), folders.path())
            .unwrap();
    }
    let synced = workspaces.sync_due();
    assert_eq!(synced.len(), 2);
    for report in synced {
        let report = report.unwrap();
        assert!(matches!(
            (report.tasks, report.reviews),
            (
                atm_common::sync_status::SyncOutcome::NothingToSync(_),
                atm_common::sync_status::SyncOutcome::NothingToSync(_)
            )
        ));
    }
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
    assert_eq!(
        json!(workspaces.summary()).to_string(),
        r#"{"workspaces":[{"id":"default","projects":1},{"id":"work","projects":0,"name":"Work","color":"green"}],"recent":"default"}"#
    );
}
