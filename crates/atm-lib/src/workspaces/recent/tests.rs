//! What was opened last: the workspace (default when it is gone), and the project in each.

use super::super::Workspaces;
use crate::test_dir::TestDir;

#[test]
fn the_recent_workspace_falls_back_to_default_while_its_projects_are_kept() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    assert_eq!(workspaces.recent(), "default");
    workspaces.set_recent("gone", Some("p1")).unwrap();
    assert_eq!(workspaces.recent(), "default", "no such workspace any more");
    assert_eq!(workspaces.recent_project("gone").as_deref(), Some("p1"));
    assert_eq!(workspaces.recent_project("other"), None);
    workspaces.create("work").unwrap();
    workspaces.set_recent("work", None).unwrap();
    assert_eq!(workspaces.recent(), "work");
    assert_eq!(
        workspaces.recent_project("gone").as_deref(),
        Some("p1"),
        "kept beside it"
    );
}

#[test]
fn opening_the_last_opened_again_writes_nothing() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    workspaces.create("work").unwrap();
    workspaces.opened("work").unwrap();
    let file = home.path().join("recent.json");
    let before = std::fs::metadata(&file).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    workspaces.opened("work").unwrap();
    assert_eq!(
        std::fs::metadata(&file).unwrap().modified().unwrap(),
        before
    );
    workspaces.opened("default").unwrap();
    assert_eq!(workspaces.recent(), "default");
}

#[test]
fn a_recent_file_whose_projects_arent_a_map_is_mended() {
    let home = TestDir::new();
    std::fs::write(
        home.path().join("recent.json"),
        r#"{"workspace": "default", "projects": ["odd"]}"#,
    )
    .unwrap();
    let workspaces = Workspaces::at(home.path());
    workspaces.set_recent("default", Some("p1")).unwrap();
    assert_eq!(workspaces.recent_project("default").as_deref(), Some("p1"));
}
