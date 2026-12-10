//! What was opened last, on workspaces in memory: the workspace the dashboard and the app open on.

use atm_common::Error;

use super::super::test_support::in_memory;

#[test]
fn the_recent_workspace_is_the_one_opened_last_else_the_first_in_order() {
    let workspaces = in_memory();
    assert_eq!(workspaces.recent(), "default", "none opened");
    workspaces.create("work").unwrap();
    workspaces.move_before("work", Some("default")).unwrap();
    assert_eq!(
        workspaces.recent(),
        "work",
        "none opened: the first in the user's order"
    );
    workspaces.opened("default").unwrap();
    assert_eq!(workspaces.recent(), "default");
    workspaces.opened("work").unwrap();
    assert_eq!(workspaces.recent(), "work");
}

#[test]
fn opening_a_workspace_that_isnt_there_is_refused() {
    let workspaces = in_memory();
    for id in ["gone", "../x"] {
        assert!(
            matches!(workspaces.opened(id), Err(Error::NotFound(_))),
            "{id}"
        );
    }
    assert_eq!(workspaces.recent(), "default");
}
