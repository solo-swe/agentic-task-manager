//! What was opened last, on workspaces in memory: the workspace the dashboard and the app open on.

use atm_common::{Error, WorkspaceId};

use super::super::test_support::{in_memory, workspace_named};
use super::super::workspace_id;

#[test]
fn the_recent_workspace_is_the_one_opened_last_else_the_first_in_order() {
    let workspaces = in_memory();
    let work = workspace_named("work");
    let default = WorkspaceId::default_workspace();
    assert_eq!(workspaces.recent(), "default", "none opened");
    workspaces.create(&work).unwrap();
    workspaces.move_before(&work, Some(&default)).unwrap();
    assert_eq!(
        workspaces.recent(),
        "work",
        "none opened: the first in the user's order"
    );
    workspaces.opened(&default).unwrap();
    assert_eq!(workspaces.recent(), "default");
    workspaces.opened(&work).unwrap();
    assert_eq!(workspaces.recent(), "work");
}

#[test]
fn opening_a_workspace_that_isnt_there_is_refused() {
    let workspaces = in_memory();
    assert!(matches!(
        workspaces.opened(&workspace_named("gone")),
        Err(Error::NotFound(_))
    ));
    // One that can't be an ID names no workspace
    assert!(matches!(workspace_id("../x"), Err(Error::NotFound(_))));
    assert_eq!(workspaces.recent(), "default");
}
