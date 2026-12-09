//! The registry's unit tests: its rules on values, and the registry through its files (`folders`). With the folder
//! watcher, its tests are `integration_tests`.

mod folders;

use super::*;

fn meta(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        other => panic!("not an object: {other}"),
    }
}

#[test]
fn ids_are_meta_id_unless_taken_or_invalid_then_from_the_path() {
    let path = "/w/a";
    let hash = &sha1_hex(path.as_bytes())[..7];
    assert_eq!(project_id(&meta(json!({})), path), format!("p{hash}"));
    let registry = json!({"projects": [{"id": "x", "path": "/w/b"}]});
    assert_eq!(unique_id(&registry, path, "y"), "y");
    assert_eq!(unique_id(&registry, path, "x"), format!("x-{hash}"));
    assert_eq!(unique_id(&registry, path, "a b"), format!("p-{hash}"));
}

#[test]
fn an_entry_is_added_kept_and_removed_when_the_project_opts_out() {
    let mut registry = empty_registry();
    let path = Path::new("/w/proj");
    let m = meta(json!({"id": "proj", "project": "Proj"}));
    assert_eq!(update_entry(&mut registry, path, &m), "added");
    assert_eq!(update_entry(&mut registry, path, &m), "unchanged");
    assert_eq!(registry["projects"][0]["name"], json!("Proj"));
    let renamed = meta(json!({"id": "proj", "project": "New"}));
    assert_eq!(update_entry(&mut registry, path, &renamed), "updated");
    let out = meta(json!({"id": "proj", "dashboard": {"listed": false}}));
    assert_eq!(update_entry(&mut registry, path, &out), "removed");
    assert_eq!(update_entry(&mut registry, path, &out), "unlisted");
}

#[test]
fn a_project_id_is_one_to_64_url_safe_characters_and_a_workspace_id_does_not_start_with_a_dot() {
    // (the ID, a valid project ID, a valid workspace ID)
    for (id, project, workspace) in [
        ("work", true, true),
        ("a.b_c-1", true, true),
        (".hidden", true, false),
        ("x".repeat(64).as_str(), true, true),
        ("x".repeat(65).as_str(), false, false),
        ("", false, false),
        ("a b", false, false),
        ("a/b", false, false),
        ("é", false, false),
    ] {
        assert_eq!(valid_project_id(id), project, "{id:?}");
        assert_eq!(valid_workspace_id(id), workspace, "{id:?}");
    }
}

#[test]
fn an_id_a_project_already_has_stays_its_own_and_a_long_taken_one_is_made_from_the_path() {
    let path = "/w/a";
    let hash = &sha1_hex(path.as_bytes())[..7];
    let registry =
        json!({"projects": [{"id": "x", "path": path}, {"id": &"y".repeat(57), "path": "/w/b"}]});
    assert_eq!(unique_id(&registry, path, "x"), "x");
    assert_eq!(
        unique_id(&registry, path, &"y".repeat(57)),
        format!("p-{hash}")
    );
    assert_eq!(
        project_id(&meta(json!({"id": ""})), path),
        format!("p{hash}")
    );
}

#[test]
fn a_projects_name_is_meta_project_else_its_folders_name() {
    let path = Path::new("/w/folder");
    for (m, name) in [
        (json!({"project": "Proj"}), "Proj"),
        (json!({"project": ""}), "folder"),
        (json!({}), "folder"),
    ] {
        assert_eq!(project_name(&meta(m.clone()), path), name, "{m}");
    }
}

#[test]
fn a_project_is_listed_unless_meta_dashboard_listed_is_false() {
    for (m, shown) in [
        (json!({}), true),
        (json!({"dashboard": {}}), true),
        (json!({"dashboard": {"listed": true}}), true),
        (json!({"dashboard": {"listed": "no"}}), true),
        (json!({"dashboard": {"listed": false}}), false),
    ] {
        assert_eq!(listed(&meta(m.clone())), shown, "{m}");
    }
}

#[test]
fn an_unchanged_entry_last_seen_a_day_ago_or_at_an_unreadable_time_is_refreshed() {
    let path = Path::new("/w/proj");
    let m = meta(json!({"id": "proj", "project": "Proj"}));
    for seen in [
        json!("2000-01-01T00:00:00Z"),
        json!("yesterday"),
        json!(null),
    ] {
        let mut registry = json!({"version": 1, "projects": [
            {"id": "proj", "name": "Proj", "path": "/w/proj", "added_at": "2000-01-01T00:00:00Z", "seen_at": seen}
        ]});
        assert_eq!(update_entry(&mut registry, path, &m), "updated", "{seen}");
        let entry = &registry["projects"][0];
        assert_ne!(entry["seen_at"], seen);
        assert_eq!(
            entry["added_at"],
            json!("2000-01-01T00:00:00Z"),
            "added_at stays"
        );
    }
}
