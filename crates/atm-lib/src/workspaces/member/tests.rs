//! One of a workspace's projects: found by its ID with its data there, and its reads.

use atm_common::{Collection, Error, ObjectId, Revision};
use serde_json::json;

use super::super::test_support::{a_project_with, in_folder, project_named, workspace_named};
use super::super::{MAX_SERVED_BYTES, StoreStamp, too_large};
use super::Member;
use crate::query::Filters;
use crate::runtime::MemoryRuntime;
use atm_common::test_dir::TestDir;

/// A workspace listing `app`, its tasks T-1 and T-2; and the member
fn member(home: &TestDir) -> Member {
    let folder = a_project_with(
        home.path(),
        "app",
        &json!([{"id": "T-1", "name": "One", "status": "todo"}, {"id": "T-2", "name": "Two", "status": "done"}]),
    );
    let workspace = in_folder(home.path()).default_workspace();
    workspace
        .add_project(Some(&folder.to_string_lossy()), home.path())
        .unwrap();
    workspace.member(&project_named("app-id")).unwrap()
}

#[test]
fn a_member_is_found_by_its_id_with_its_data_there() {
    let home = TestDir::new();
    let found = member(&home);
    assert_eq!(found.entry.id(), Some(&project_named("app-id")));
    assert!(found.stamp.has_tasks());
    let workspace = in_folder(home.path()).default_workspace();
    assert_eq!(
        workspace.member(&project_named("nope")).err(),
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
        workspace.member(&project_named("app-id")).err(),
        Some(Error::NotFound("not found".into()))
    );
}

#[test]
fn a_members_tasks_and_stats_are_read_as_shown_and_refused_when_too_large() {
    let home = TestDir::new();
    let found = member(&home);
    let tasks = found.tasks(Collection::Tasks, &Filters::default()).unwrap();
    assert_eq!(tasks.tasks.len(), 2);
    // Its inbox, a collection of its own: empty until something is noted
    let inbox = found.tasks(Collection::Inbox, &Filters::default()).unwrap();
    assert!(inbox.tasks.is_empty());
    assert!(found.stats(&crate::stats::StatsQuery::default()).is_ok());
    assert!(found.claims().is_empty() && found.logo().is_none());
    assert!(
        found.worktrees().is_empty(),
        "outside git: no working copies listed"
    );
    let large = Member {
        entry: found.entry.clone(),
        stamp: with_tasks(Some(MAX_SERVED_BYTES.next())),
        runtime: found.runtime.clone(),
    };
    let too_large = Error::TooLarge("larger than 100 MB".into());
    assert_eq!(
        large
            .tasks(Collection::Tasks, &Filters::default())
            .unwrap_err(),
        too_large
    );
    assert_eq!(
        large
            .stats(&crate::stats::StatsQuery::default())
            .unwrap_err(),
        too_large
    );
}

/// `app`, in memory, with this version control (none: a project outside one), listed in `default`
fn in_memory(vcs: Option<atm_vcs::MockVersionControl>) -> Member {
    let store = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap();
    let mut atm = MemoryRuntime::default().listing("default", "app", store);
    if let Some(vcs) = vcs {
        atm = atm.with_vcs("app", atm_vcs::Vcs::new(std::sync::Arc::new(vcs)));
    }
    atm.member("app")
}

/// A document's version and the head are its version control's: outside one, neither
#[test]
fn a_documents_version_and_the_head_are_its_version_controls() {
    let outside = in_memory(None);
    assert_eq!(outside.head(), None);
    assert_eq!(
        outside.document_version(&atm_common::DocumentPath::parse("a.md").unwrap()),
        Err(Error::NotFound("not found".into()))
    );
    let mut vcs = atm_vcs::MockVersionControl::new();
    let head = ObjectId::parse(&"c".repeat(40)).unwrap();
    vcs.expect_head().return_const(Some(head.clone()));
    assert_eq!(in_memory(Some(vcs)).head(), Some(head));
}

/// The tasks shown from linked working copies depend on the copies and the claims; with none linked, on the copies
/// alone, so a claim moves nothing
#[test]
fn the_copies_version_holds_the_claims_only_with_a_linked_copy() {
    let copy = |path: &str, main: bool| {
        super::CopyStamp(
            crate::worktrees::WorkingCopy {
                path: path.into(),
                branch: None,
                main,
            },
            Some(Revision::counted(1)),
        )
    };
    let claims = Revision::counted(7);
    let with = |copies: Vec<super::CopyStamp>| Member {
        stamp: StoreStamp {
            copies,
            claims: Some(claims.clone()),
            ..StoreStamp::default()
        },
        ..in_memory(None)
    };
    let main = vec![copy("/main", true)];
    assert_eq!(with(vec![]).copies_version(), (&[][..], None));
    assert_eq!(with(main.clone()).copies_version(), (&main[..], None));
    let linked = vec![copy("/main", true), copy("/wt", false)];
    assert_eq!(
        with(linked.clone()).copies_version(),
        (&linked[..], Some(&claims))
    );
}

/// A store whose working tasks are `size` bytes, or that has none
fn with_tasks(size: Option<atm_common::ByteCount>) -> StoreStamp {
    StoreStamp {
        tasks: size.map(|_| Revision::counted(1)),
        size: size.unwrap_or_default(),
        ..StoreStamp::default()
    }
}

#[test]
fn task_data_is_too_large_to_show_only_past_the_limit() {
    for (size, expected) in [
        (Some(MAX_SERVED_BYTES), false),
        (Some(MAX_SERVED_BYTES.next()), true),
        (Some(atm_common::ByteCount::new(0)), false),
        (None, false),
    ] {
        assert_eq!(too_large(&with_tasks(size)), expected, "{size:?}");
    }
    // A size without task data is none to read
    let without = StoreStamp {
        size: MAX_SERVED_BYTES.next(),
        ..with_tasks(None)
    };
    assert!(!too_large(&without));
}

#[test]
fn a_logo_is_served_at_the_v1_address_in_default_and_the_v2_one_elsewhere() {
    let home = TestDir::new();
    let workspaces = in_folder(home.path());
    let work = workspace_named("work");
    workspaces.create(&work).unwrap();
    let p1 = project_named("p1");
    assert_eq!(workspaces.default_workspace().logo_route(&p1), "p/p1/logo");
    assert_eq!(
        workspaces.get(&work).unwrap().logo_route(&p1),
        "api/v2/workspaces/work/projects/p1/logo"
    );
}
