//! A workspace made with its look (none left behind when the look is refused, a taken ID a conflict), changed in
//! look and place, and what is refused (ATM-839, ATM-840, ATM-841).

use atm_common::{Error, WorkspaceId};
use serde_json::json;

use super::super::Workspaces;
use super::super::test_support::workspace_named;
use super::{NewWorkspace, WorkspaceChange, WorkspaceOrder};
use atm_common::test_dir::TestDir;

fn new(id: &str, color: Option<&str>) -> NewWorkspace {
    NewWorkspace {
        id: workspace_named(id),
        name: Some("Home".into()),
        icon: Some("house".into()),
        color: color.map(String::from),
    }
}

#[test]
fn a_workspace_is_made_with_its_look_or_without_one() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    // Served in this order
    assert_eq!(
        json!(workspaces.create_with(&new("home", Some("green"))).unwrap()).to_string(),
        r#"{"workspace":"home","created":true,"name":"Home","icon":"house","color":"green"}"#
    );
    let plain = NewWorkspace {
        id: workspace_named("plain"),
        name: None,
        icon: None,
        color: None,
    };
    assert_eq!(
        json!(workspaces.create_with(&plain).unwrap()),
        json!({"workspace": "plain", "created": true})
    );
}

#[test]
fn a_taken_id_is_a_conflict_and_a_refused_look_leaves_no_workspace() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    workspaces.create_with(&new("home", None)).unwrap();
    assert!(matches!(
        workspaces.create_with(&new("home", None)),
        Err(Error::Conflict(_))
    ));
    assert!(workspaces.create_with(&new("odd", Some("teal"))).is_err());
    assert!(
        workspaces.get(&workspace_named("odd")).is_none(),
        "no workspace left behind"
    );
}

#[test]
fn a_workspace_s_look_is_set_or_cleared_and_its_place_moved() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    workspaces.create_with(&new("home", Some("green"))).unwrap();
    let home_id = workspace_named("home");
    let moved = workspaces
        .change(
            &home_id,
            &WorkspaceChange {
                color: Some(String::new()),
                order: Some(WorkspaceOrder {
                    before: Some(WorkspaceId::default_workspace()),
                }),
                ..WorkspaceChange::default()
            },
        )
        .unwrap();
    // Not made here: no `created`; the order last
    assert_eq!(
        json!(moved).to_string(),
        r#"{"workspace":"home","name":"Home","icon":"house","order":["home","default"]}"#
    );
    assert_eq!(
        workspaces
            .ids()
            .iter()
            .map(WorkspaceId::as_str)
            .collect::<Vec<_>>(),
        ["home", "default"]
    );
    // Only its place: to the end
    let place_only = WorkspaceChange {
        order: Some(WorkspaceOrder::default()),
        ..WorkspaceChange::default()
    };
    // Its look untouched: none given
    assert_eq!(
        json!(workspaces.change(&home_id, &place_only).unwrap()),
        json!({"workspace": "home", "order": ["default", "home"]})
    );
}

#[test]
fn nothing_to_change_or_an_unknown_workspace_is_refused() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    let home_id = workspace_named("home");
    let nope = workspace_named("nope");
    workspaces.create(&home_id).unwrap();
    assert_eq!(
        workspaces
            .change(&home_id, &WorkspaceChange::default())
            .unwrap_err()
            .to_string(),
        "say what to change: its name, icon, color or order"
    );
    let named = WorkspaceChange {
        name: Some("N".into()),
        ..WorkspaceChange::default()
    };
    assert_eq!(
        workspaces.change(&nope, &named).unwrap_err(),
        Error::NotFound("unknown workspace".into())
    );
    assert!(workspaces.edit(&nope, Some("N"), None, None).is_err());
    // Its look alone: renamed, its place kept; a look that isn't one refused
    let renamed = workspaces.change(&home_id, &named).unwrap();
    assert_eq!(json!(renamed)["name"], "N");
    assert_eq!(json!(renamed).get("order"), None);
    let colored = WorkspaceChange {
        color: Some("not a color".into()),
        ..WorkspaceChange::default()
    };
    assert!(workspaces.change(&home_id, &colored).is_err());
}

#[test]
fn the_bodies_take_their_defaults_and_nothing_else() {
    let change: WorkspaceChange = serde_json::from_value(json!({"order": {}})).unwrap();
    assert_eq!(change.order, Some(WorkspaceOrder::default()));
    assert!(serde_json::from_value::<NewWorkspace>(json!({"id": "x", "extra": 1})).is_err());
    assert!(serde_json::from_value::<WorkspaceChange>(json!({"move": "x"})).is_err());
}
