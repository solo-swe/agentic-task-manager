//! A project of its parts, in the atm it runs in: its clock and environment (its runtime's), actor, version control
//! and reviews, and a change made through it.

use std::sync::{Arc, Mutex};

use atm_common::project_config::STORE_KEY;
use atm_common::{Actor, Error, FakeEnvironment};
use atm_db::MemoryStore;
use atm_vcs::Vcs;
use serde_json::{Map, json};

use super::Project;
use crate::runtime::MemoryRuntime;
use crate::schemes::MEMORY_SCHEME;

fn tasks() -> MemoryStore {
    MemoryStore::new(vec![], vec![], &Map::new()).unwrap()
}

fn bare() -> Project {
    MemoryRuntime::of(tasks()).open("p1")
}

#[test]
fn a_project_in_memory_has_no_folder_and_no_maintenance_and_says_its_store_is_in_memory() {
    let project = bare();
    assert!(project.root().is_none() && project.vcs().is_none());
    assert_eq!(project.config().get(STORE_KEY), Some(MEMORY_SCHEME));
    assert!(project.store_maintenance().is_none());
}

/// A project in a folder is opened with its parts, its reviews' among them: one its review store refuses (a symlinked
/// `reviews/`, I6) isn't opened
#[cfg(unix)]
#[test]
fn a_project_whose_review_store_refuses_its_folder_isnt_opened() {
    let dir = atm_common::test_dir::TestDir::new();
    let elsewhere = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), task_dir.join("reviews")).unwrap();
    let runtime = Arc::new(MemoryRuntime::default().runtime());
    let config = atm_common::ProjectConfig::default().at(dir.path());
    let refused = Project::open(config, runtime, None, true).err().unwrap();
    assert!(matches!(refused, Error::Refused(_)), "{refused}");
}

#[test]
fn a_project_tells_the_time_by_its_runtimes_clock() {
    let atm = MemoryRuntime::of(tasks()).at_iso("2026-05-01T08:00:00Z");
    let project = atm.open("p1");
    assert_eq!(project.now().to_string(), "2026-05-01T08:00:00Z");
    assert_eq!(project.now(), project.clock().now());
    atm.clock().advance(std::time::Duration::from_secs(60));
    assert_eq!(project.now().to_string(), "2026-05-01T08:01:00Z");
}

#[test]
fn a_project_works_through_the_version_control_it_was_given() {
    let mut git = atm_vcs::MockVersionControl::new();
    let head = atm_common::ObjectId::parse(&"abcd".repeat(10)).unwrap();
    git.expect_head().return_const(Some(head.clone()));
    let project = MemoryRuntime::of(tasks())
        .with_vcs("p1", Vcs::new(Arc::new(git)))
        .open("p1");
    assert_eq!(project.vcs().and_then(|v| v.head()), Some(head));
}

#[test]
fn a_project_reads_variables_from_its_runtimes_environment() {
    let project = MemoryRuntime::of(tasks())
        .in_environment(FakeEnvironment::of(&[("ATM_SEED", "7")]))
        .open("p1");
    assert_eq!(project.var("ATM_SEED").as_deref(), Some("7"));
    assert_eq!(project.var("HOME"), None);
}

#[test]
fn a_reviewer_is_the_actor_or_someone() {
    assert_eq!(bare().actor(), None);
    assert_eq!(bare().review_actor(), Actor::User("someone".into()));
    assert!(!bare().by_agent());
    let claude = Actor::from("claude:1");
    let project = bare().with_actor(Some(claude.clone()));
    assert_eq!(
        (project.actor(), project.review_actor()),
        (Some(&claude), claude.clone())
    );
    assert!(project.by_agent());
    assert!(!bare().with_actor(Some("Ana".into())).by_agent());
}

#[test]
fn a_project_keeps_the_review_store_it_was_given() {
    let reviews: Arc<Mutex<dyn atm_review::ReviewStore + Send>> =
        Arc::new(Mutex::new(atm_review::memory::MemoryStore::new()));
    let project = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::clone(&reviews))
        .open("p1");
    assert!(Arc::ptr_eq(&project.review_store(), &reviews));
}

#[test]
fn a_change_gives_back_its_value_and_a_failed_one_writes_nothing() {
    let mut project = bare();
    let added = project
        .change(|work| {
            work.tasks()
                .push(serde_json::from_value::<atm_common::Task>(json!({"id": "T-1"})).unwrap());
            Ok(7)
        })
        .unwrap();
    assert_eq!(added, 7);
    let id = |text: &str| atm_common::TaskId::parse(text).unwrap();
    assert!(project.store().get_task(&id("T-1")).unwrap().is_some());
    let refused = project.change(|work| -> atm_common::Result<()> {
        work.tasks()
            .push(serde_json::from_value::<atm_common::Task>(json!({"id": "T-2"})).unwrap());
        Err(Error::Invalid("no".into()))
    });
    assert_eq!(refused, Err(Error::Invalid("no".into())));
    assert!(project.store_mut().get_task(&id("T-2")).unwrap().is_none());
}

/// A project holds both collections (ADR-019), each a store of its own: a change to the inbox is the inbox's alone, and
/// a copy of the project on another working copy's tasks has no inbox
#[test]
fn a_projects_inbox_is_a_store_of_its_own_and_a_copy_on_other_tasks_has_none() {
    let mut project = bare();
    let id = atm_common::TaskId::parse("T-1").unwrap();
    project
        .inbox_mut()
        .unwrap()
        .change(&mut |work| {
            work.tasks()
                .push(serde_json::from_value::<atm_common::Task>(json!({"id": "T-1"})).unwrap());
            Ok(())
        })
        .unwrap();
    let inbox = project.inbox().unwrap();
    assert_eq!(
        inbox.vocabulary().unwrap().collection,
        atm_common::Collection::Inbox
    );
    assert!(inbox.get_task(&id).unwrap().is_some());
    assert!(project.store().get_task(&id).unwrap().is_none());
    assert_eq!(
        project.store().vocabulary().unwrap().collection,
        atm_common::Collection::Tasks
    );
    let copy = project.on_store(Box::new(tasks()));
    let none = Error::Refused(super::NO_INBOX.into());
    assert_eq!(copy.inbox().err(), Some(none.clone()));
    let mut copy = copy;
    assert_eq!(copy.inbox_mut().err(), Some(none));
}
