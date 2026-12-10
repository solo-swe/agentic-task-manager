//! One of a workspace's projects: found by its ID with its data there, its reads, and a revision a page names only by
//! a full object ID.

use atm_common::{Error, FileStamp};
use serde_json::json;

use super::super::test_support::a_project_with;
use super::super::{MAX_SERVED_BYTES, StoreStamp, Workspaces, too_large};
use super::{Member, is_object_id};
use crate::query::Filters;
use crate::test_dir::TestDir;

/// A workspace listing `app`, its tasks T-1 and T-2; and the member
fn member(home: &TestDir) -> Member {
    let folder = a_project_with(
        home.path(),
        "app",
        &json!([{"id": "T-1", "name": "One", "status": "todo"}, {"id": "T-2", "name": "Two", "status": "done"}]),
    );
    let workspace = Workspaces::at(home.path()).default_workspace();
    workspace
        .add_project(Some(&folder.to_string_lossy()), home.path())
        .unwrap();
    workspace.member("app-id").unwrap()
}

#[test]
fn a_member_is_found_by_its_id_with_its_data_there() {
    let home = TestDir::new();
    let found = member(&home);
    assert_eq!(found.entry.id(), Some("app-id"));
    assert!(found.stamp.has_tasks());
    let workspace = Workspaces::at(home.path()).default_workspace();
    assert_eq!(
        workspace.member("nope").err(),
        Some(Error::NotFound("unknown project".into()))
    );
    // Its task data gone: not found
    std::fs::remove_file(
        found
            .entry
            .folder()
            .join(atm_common::TASK_DIR)
            .join("tasks.json"),
    )
    .unwrap();
    assert_eq!(
        workspace.member("app-id").err(),
        Some(Error::NotFound("not found".into()))
    );
}

#[test]
fn a_members_tasks_and_stats_are_read_as_shown_and_refused_when_too_large() {
    let home = TestDir::new();
    let found = member(&home);
    let tasks = found.tasks(&Filters::default()).unwrap();
    assert_eq!(tasks.tasks.len(), 2);
    assert!(found.stats(&crate::stats::StatsQuery::default()).is_ok());
    assert!(found.claims().is_empty() && found.logo().is_none());
    assert!(
        found.worktrees().is_empty(),
        "outside git: no working copies listed"
    );
    let large = Member {
        entry: found.entry.clone(),
        stamp: with_tasks(Some(MAX_SERVED_BYTES + 1)),
        config: found.config.clone(),
    };
    let too_large = Error::TooLarge("larger than 100 MB".into());
    assert_eq!(large.tasks(&Filters::default()).unwrap_err(), too_large);
    assert_eq!(
        large
            .stats(&crate::stats::StatsQuery::default())
            .unwrap_err(),
        too_large
    );
}

#[test]
fn a_file_is_read_at_a_revision_only_by_its_full_object_id() {
    for id in [
        "0".repeat(40),
        "a".repeat(64),
        "0123456789abcdef0123456789abcdef01234567".into(),
    ] {
        assert!(is_object_id(&id), "{id}");
    }
    for name in [
        "HEAD",
        "main",
        "HEAD~1",
        &"A".repeat(40),
        &"0".repeat(39),
        &"0".repeat(41),
        ":/fix",
    ] {
        assert!(!is_object_id(name), "{name}");
    }
    let home = TestDir::new();
    let found = member(&home);
    for refused in [
        found.document_at("README.md", "HEAD").map(|_| json!(null)),
        found.image_at("a.png", "main").map(|_| json!(null)),
    ] {
        assert!(
            matches!(refused, Err(Error::Invalid(m)) if m.ends_with("a revision is a full object ID"))
        );
    }
}

/// A store whose task file is `size` bytes, or none
fn with_tasks(size: Option<u64>) -> StoreStamp {
    StoreStamp {
        tasks: size.map(|size| FileStamp { size, modified: 1 }),
        ..StoreStamp::default()
    }
}

#[test]
fn task_data_is_too_large_to_show_only_past_the_limit() {
    for (size, expected) in [
        (Some(MAX_SERVED_BYTES), false),
        (Some(MAX_SERVED_BYTES + 1), true),
        (Some(0), false),
        (None, false),
    ] {
        assert_eq!(too_large(&with_tasks(size)), expected, "{size:?}");
    }
    // Only the task file counts
    let archive = StoreStamp {
        archive: Some(FileStamp {
            size: MAX_SERVED_BYTES + 1,
            modified: 1,
        }),
        ..with_tasks(Some(1))
    };
    assert!(!too_large(&archive));
}

#[test]
fn a_logo_is_served_at_the_v1_address_in_default_and_the_v2_one_elsewhere() {
    let home = TestDir::new();
    let workspaces = Workspaces::at(home.path());
    workspaces.create("work").unwrap();
    assert_eq!(workspaces.default_workspace().logo_route("p1"), "p/p1/logo");
    assert_eq!(
        workspaces.get("work").unwrap().logo_route("p1"),
        "api/v2/workspaces/work/projects/p1/logo"
    );
}
