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

/// A project's task store is the one its configuration names, opened by that store's own opener: the JSON-in-git
/// store's files for both collections by default; with `store = sidedb`, sidedb's for its tasks (refused outside a
/// clone) and the inbox's files beside (ATM-1164); a store atm doesn't know, or a configuration with no root, refused,
/// for the store and the local record alike
#[test]
fn a_projects_store_is_the_one_its_configuration_names() {
    use atm_common::{Collection, ConfigValues, ProjectConfig};
    let of = |pairs: &[(&str, &str)]| ProjectConfig::of(ConfigValues::of(pairs).unwrap());
    let git = atm_fs::git::Git::of(
        std::sync::Arc::new(atm_fs::git::scripted::ScriptedGit::new())
            as Arc<dyn atm_fs::git::GitCommands>,
    );
    let dir = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("tasks.json"), r#"{"tasks": [{"id": "T-1"}]}"#).unwrap();
    let files = ProjectConfig::default().at(dir.path());
    let tasks = super::open_store(&files, Collection::Tasks, false, &git).unwrap();
    assert_eq!(tasks.list_tasks().unwrap().len(), 1);
    let inbox = super::open_store(&files, Collection::Inbox, true, &git).unwrap();
    assert_eq!(inbox.vocabulary().unwrap().collection, Collection::Inbox);
    assert!(super::open_local_record(&files, &git).is_ok());
    let sidedb = of(&[(STORE_KEY, "sidedb")]).at(dir.path());
    let outside = super::open_store(&sidedb, Collection::Tasks, false, &git)
        .err()
        .unwrap()
        .to_string();
    assert!(outside.contains("the sidedb store"), "{outside}");
    let beside = super::open_store(&sidedb, Collection::Inbox, true, &git).unwrap();
    assert_eq!(
        beside.list_tasks().unwrap().len(),
        0,
        "the inbox's own file, none yet"
    );
    assert!(super::open_local_record(&sidedb, &git).is_ok());
    let unknown = of(&[(STORE_KEY, "cloud")]).at(dir.path());
    let known = "the store \"cloud\" isn't one atm knows (json-git, sidedb)";
    assert_eq!(
        super::open_store(&unknown, Collection::Tasks, false, &git)
            .err()
            .unwrap()
            .to_string(),
        known
    );
    assert_eq!(
        super::open_local_record(&unknown, &git)
            .err()
            .unwrap()
            .to_string(),
        known
    );
    let nowhere = ProjectConfig::default();
    assert_eq!(
        super::open_store(&nowhere, Collection::Tasks, false, &git)
            .err()
            .unwrap()
            .to_string(),
        "the configuration of a store `json-git` says no root"
    );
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

/// ATM-1079: a change writes the local record with the task data, its claims moving the project's stamp; a failed
/// change writes neither, and an error the change deferred comes back once both are written
#[test]
fn a_change_writes_the_local_record_with_the_tasks_or_neither() {
    let mut project = bare();
    let id = |text: &str| atm_common::TaskId::parse(text).unwrap();
    let task =
        |text: &str| serde_json::from_value::<atm_common::Task>(json!({"id": text})).unwrap();
    let before = project.stamp();
    project
        .change(|work| {
            work.tasks().push(task("T-1"));
            work.coordination
                .set_claim(&id("T-1"), &atm_common::Claim::default());
            Ok(())
        })
        .unwrap();
    assert!(project.local_record().read().claim(&id("T-1")).is_some());
    assert!(project.store().get_task(&id("T-1")).unwrap().is_some());
    let claimed = project.stamp();
    assert_ne!(claimed.claims, before.claims, "a claim moves the claims");
    let refused = project.change(|work| -> atm_common::Result<()> {
        work.tasks().push(task("T-2"));
        work.coordination
            .set_claim(&id("T-2"), &atm_common::Claim::default());
        Err(Error::Invalid("no".into()))
    });
    assert_eq!(refused, Err(Error::Invalid("no".into())));
    assert!(project.local_record().read().claim(&id("T-2")).is_none());
    assert_eq!(project.stamp(), claimed, "nothing written");
    let deferred = project.change(|work| {
        work.tasks().push(task("T-3"));
        work.coordination
            .set_claim(&id("T-3"), &atm_common::Claim::default());
        work.defer(Error::Invalid("later".into()));
        Ok(())
    });
    assert_eq!(deferred, Err(Error::Invalid("later".into())));
    assert!(project.store().get_task(&id("T-3")).unwrap().is_some());
    assert!(project.local_record().read().claim(&id("T-3")).is_some());
}

/// ATM-674: a local record that is there and can't be read stops a change before anything is written
#[test]
fn a_change_with_an_unreadable_local_record_writes_nothing() {
    let dir = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    let tasks = "{\"tasks\": [{\"id\": \"T-1\"}]}";
    std::fs::write(task_dir.join("tasks.json"), tasks).unwrap();
    // Outside git, the claims store is in the task folder
    std::fs::write(task_dir.join("claims-store.json"), "[]").unwrap();
    let runtime = Arc::new(MemoryRuntime::default().runtime());
    let config = atm_common::ProjectConfig::default().at(dir.path());
    let mut project = Project::open(config, runtime, None, false).unwrap();
    let mut ran = false;
    let refused = project.change(|work| {
        ran = true;
        work.tasks()
            .push(serde_json::from_value::<atm_common::Task>(json!({"id": "T-2"})).unwrap());
        Ok(())
    });
    assert!(refused.unwrap_err().to_string().contains("can't be read"));
    assert!(!ran, "the change never ran");
    assert_eq!(
        std::fs::read_to_string(task_dir.join("tasks.json")).unwrap(),
        tasks
    );
}

/// A project's subscription is told of its local record's changes as of its tasks', until dropped
#[test]
fn a_projects_subscription_is_told_of_its_local_records_changes() {
    let mut project = bare();
    let told = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = Arc::clone(&told);
    let subscription = project
        .subscribe(Arc::new(move || {
            counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }))
        .unwrap();
    let id = atm_common::TaskId::parse("T-1").unwrap();
    project
        .change(|work| {
            work.coordination
                .set_claim(&id, &atm_common::Claim::default());
            Ok(())
        })
        .unwrap();
    assert!(told.load(std::sync::atomic::Ordering::Relaxed) >= 1);
    drop(subscription);
}

/// A project holds both collections (ADR-019), each a store of its own, and works on one at a time: a change on the
/// inbox is the inbox's alone, it goes back to its tasks as they were, and a copy of the project on another working
/// copy's tasks has no other collection
#[test]
fn a_project_works_on_one_collection_at_a_time_and_a_copy_on_other_tasks_has_only_its_own() {
    use atm_common::Collection;
    let project = bare();
    assert_eq!(project.collection(), Collection::Tasks);
    let id = atm_common::TaskId::parse("T-1").unwrap();
    let mut inbox = project.on_collection(Collection::Inbox).unwrap();
    assert_eq!(inbox.collection(), Collection::Inbox);
    inbox
        .change(|work| {
            work.tasks()
                .push(serde_json::from_value::<atm_common::Task>(json!({"id": "T-1"})).unwrap());
            Ok(())
        })
        .unwrap();
    assert_eq!(
        inbox.store().vocabulary().unwrap().collection,
        Collection::Inbox
    );
    assert!(inbox.store().get_task(&id).unwrap().is_some());
    let same = inbox.on_collection(Collection::Inbox).unwrap();
    assert!(same.store().get_task(&id).unwrap().is_some());
    let tasks_again = same.on_collection(Collection::Tasks).unwrap();
    assert!(tasks_again.store().get_task(&id).unwrap().is_none());
    assert_eq!(
        tasks_again.store().vocabulary().unwrap().collection,
        Collection::Tasks
    );
    let copy = tasks_again.on_store(Box::new(tasks()));
    assert_eq!(
        copy.on_collection(Collection::Inbox).err(),
        Some(Error::Refused(super::NO_OTHER_COLLECTION.into()))
    );
}
