//! Workspaces in a state folder of their own, for real: the menus label each by its name, in the user's order.

use atm_common::WorkspaceId;

use super::*;

/// A workspace's label is its name, with an icon too (ATM-885: a line icon, which a menu can't draw); its ID
/// without a name. In the user's order, and again after a rename
#[test]
fn the_menus_label_each_workspace_by_its_name_in_the_users_order() {
    let home = std::env::temp_dir().join(format!("atm-menu-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a state folder");
    let named = |id: &str| WorkspaceId::parse(id).expect("a workspace ID");
    let (work, home_id) = (named("work"), named("home"));
    let workspaces = crate::integration_tests::in_real_runtime(&home);
    workspaces.create(&work).expect("work");
    workspaces.create(&home_id).expect("home");
    workspaces
        .edit(&work, Some("Work"), Some("briefcase"), None)
        .expect("its look");
    workspaces
        .edit(&home_id, Some("Home"), None, None)
        .expect("its name");
    workspaces
        .move_before(&home_id, Some(&WorkspaceId::default_workspace()))
        .expect("moved");
    let labels = |w: &atm_lib::Workspaces| places_of(w, None).workspaces;
    assert_eq!(
        labels(&workspaces),
        [
            (named("home"), "Home".to_string()),
            (named("default"), "default".into()),
            (named("work"), "Work".into()),
        ]
    );
    workspaces.rename(&work, &named("office")).expect("renamed");
    assert!(
        labels(&workspaces).contains(&(named("office"), "Work".into())),
        "{:?}",
        labels(&workspaces)
    );
    std::fs::remove_dir_all(&home).expect("clean up");
}
