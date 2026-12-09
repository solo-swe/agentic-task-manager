//! The registry's unit tests: its rules on a workspace's record, and the registry through its files (`folders`). With
//! the folder watcher, its tests are `integration_tests`.

mod folders;

use super::*;

/// A project that stores these settings of itself
fn project(meta: Value) -> ProjectRecord {
    match meta {
        Value::Object(settings) => ProjectRecord::of(settings, Vec::new()),
        other => panic!("not an object: {other}"),
    }
}

/// The workspace a stored value is
fn workspace(stored: Value) -> WorkspaceRecord {
    WorkspaceRecord::from_value(stored).expect("a workspace's record")
}

#[test]
fn ids_are_meta_id_unless_taken_or_invalid_then_from_the_path() {
    let path = "/w/a";
    let hash = &sha1_hex(path.as_bytes())[..7];
    assert_eq!(project_id(&project(json!({})), path), format!("p{hash}"));
    let registry = workspace(json!({"projects": [{"id": "x", "path": "/w/b"}]}));
    assert_eq!(unique_id(&registry, path, "y"), "y");
    assert_eq!(unique_id(&registry, path, "x"), format!("x-{hash}"));
    assert_eq!(unique_id(&registry, path, "a b"), format!("p-{hash}"));
}

#[test]
fn an_entry_is_added_kept_and_removed_when_the_project_opts_out() {
    let mut registry = WorkspaceRecord::empty();
    let path = Path::new("/w/proj");
    let m = project(json!({"id": "proj", "project": "Proj"}));
    assert_eq!(update_entry(&mut registry, path, &m), Registration::Added);
    assert_eq!(
        update_entry(&mut registry, path, &m),
        Registration::Unchanged
    );
    assert_eq!(registry.projects()[0].name(), Some("Proj"));
    let renamed = project(json!({"id": "proj", "project": "New"}));
    assert_eq!(
        update_entry(&mut registry, path, &renamed),
        Registration::Updated
    );
    assert_eq!(registry.projects()[0].name(), Some("New"));
    let out = project(json!({"id": "proj", "dashboard": {"listed": false}}));
    assert_eq!(
        update_entry(&mut registry, path, &out),
        Registration::Removed
    );
    assert_eq!(
        update_entry(&mut registry, path, &out),
        Registration::Unlisted
    );
    assert_eq!(registry.projects(), []);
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
    let registry = workspace(
        json!({"projects": [{"id": "x", "path": path}, {"id": &"y".repeat(57), "path": "/w/b"}]}),
    );
    assert_eq!(unique_id(&registry, path, "x"), "x");
    assert_eq!(
        unique_id(&registry, path, &"y".repeat(57)),
        format!("p-{hash}")
    );
    assert_eq!(
        project_id(&project(json!({"id": ""})), path),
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
        assert_eq!(project_name(&project(m.clone()), path), name, "{m}");
    }
}

#[test]
fn an_unchanged_entry_last_seen_a_day_ago_or_at_an_unreadable_time_is_refreshed() {
    let path = Path::new("/w/proj");
    let m = project(json!({"id": "proj", "project": "Proj"}));
    for seen in [
        json!("2000-01-01T00:00:00Z"),
        json!("yesterday"),
        json!(null),
    ] {
        let mut registry = workspace(json!({"version": 1, "projects": [
            {"id": "proj", "name": "Proj", "path": "/w/proj", "added_at": "2000-01-01T00:00:00Z", "seen_at": seen}
        ]}));
        assert_eq!(
            update_entry(&mut registry, path, &m),
            Registration::Updated,
            "{seen}"
        );
        let entry = registry.projects()[0].to_value();
        assert_ne!(entry["seen_at"], seen);
        assert_eq!(
            entry["added_at"],
            json!("2000-01-01T00:00:00Z"),
            "added_at stays"
        );
    }
}
