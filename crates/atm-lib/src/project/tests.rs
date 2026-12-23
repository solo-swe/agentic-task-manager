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

/// A project's task store is the one its configuration names, opened through its runtime's registry (ATM-1181):
/// the default store when it names none, holding both collections (ADR-020), a view of each; another by its key; a
/// key no implementation is registered under refused, naming the project's config file
#[test]
fn a_projects_store_is_the_one_its_configuration_names() {
    use atm_common::{Collection, ConfigValues, ProjectConfig};
    use atm_db::{Store, StoreRegistry};
    let with = |ids: &'static [&'static str]| {
        Arc::new(move |_: &ProjectConfig| {
            let tasks = ids
                .iter()
                .map(|id| serde_json::from_value::<atm_common::Task>(json!({ "id": id })).unwrap())
                .collect();
            Ok(Box::new(MemoryStore::new(tasks, vec![], &Map::new()).unwrap()) as Box<dyn Store>)
        })
    };
    let mut stores = StoreRegistry::default();
    stores.register(crate::stores::DEFAULT_STORE, with(&["T-1"]));
    stores.register("other", with(&["T-1", "T-2"]));
    let dir = atm_common::test_dir::TestDir::new();
    let of =
        |pairs: &[(&str, &str)]| ProjectConfig::of(ConfigValues::of(pairs).unwrap()).at(dir.path());

    let (tasks, inbox) = super::collection_views(super::open_store(&of(&[]), &stores).unwrap());
    assert_eq!(tasks.list_tasks().unwrap().len(), 1);
    assert_eq!(inbox.list_tasks().unwrap().len(), 0);
    assert_eq!(inbox.vocabulary().unwrap().collection, Collection::Inbox);
    let other = super::open_store(&of(&[(STORE_KEY, "other")]), &stores).unwrap();
    assert_eq!(other.list_tasks().unwrap().len(), 2);
    let refused = super::open_store(&of(&[(STORE_KEY, "cloud")]), &stores)
        .err()
        .unwrap()
        .to_string();
    assert!(
        refused.ends_with("config: the store \"cloud\" isn't one atm knows (json-git, other)"),
        "{refused}"
    );
    // Nowhere on disk: the refusal as the registry says it
    let nowhere = ProjectConfig::of(ConfigValues::of(&[(STORE_KEY, "cloud")]).unwrap());
    assert_eq!(
        super::open_store(&nowhere, &stores)
            .err()
            .unwrap()
            .to_string(),
        "the store \"cloud\" isn't one atm knows (json-git, other)"
    );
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
