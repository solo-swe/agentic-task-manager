//! What was opened last is read from what the file holds, whatever else it holds, and written back with it.

use serde_json::json;

use super::RecentRecord;

#[test]
fn nothing_was_opened_in_an_empty_or_unusable_file() {
    for stored in [
        json!(null),
        json!([]),
        json!({}),
        json!({"workspace": 7, "projects": "all"}),
    ] {
        let recent = RecentRecord::from_value(stored.clone());
        assert_eq!(recent.workspace(), None, "{stored}");
        assert_eq!(recent.project_in("default"), None, "{stored}");
    }
}

#[test]
fn the_workspace_and_each_ones_project_are_what_was_opened_last() {
    let mut recent = RecentRecord::from_value(json!({"workspace": "home", "extra": [1]}));
    assert_eq!(recent.workspace(), Some("home"));
    recent.open("work", None);
    assert_eq!(
        (recent.workspace(), recent.project_in("work")),
        (Some("work"), None)
    );
    recent.open("work", Some("p1"));
    recent.open("home", Some("p2"));
    assert_eq!(recent.workspace(), Some("home"));
    assert_eq!(
        (recent.project_in("work"), recent.project_in("home")),
        (Some("p1"), Some("p2"))
    );
    // What atm doesn't know stays, in its place
    assert_eq!(
        serde_json::to_string(&recent).unwrap(),
        r#"{"workspace":"home","extra":[1],"projects":{"work":"p1","home":"p2"}}"#
    );
}

#[test]
fn projects_that_arent_an_object_are_replaced_when_one_is_opened() {
    let mut recent = RecentRecord::from_value(json!({"projects": ["x"]}));
    recent.open("home", Some("p"));
    assert_eq!(
        json!(recent),
        json!({"projects": {"home": "p"}, "workspace": "home"})
    );
}
