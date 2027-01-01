use std::sync::{Arc, Mutex};

use atm_common::project_config::STORE_KEY;
use atm_common::{Actor, Error, FakeEnvironment};
use atm_db::MemoryStore;
use atm_vcs::Vcs;
use serde_json::{Map, json};

use super::Project;
use crate::changes::{ClaimChange, RecordWrite};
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

#[test]
fn a_projects_store_is_the_one_its_configuration_names() {
    use atm_common::{Collection, ConfigValues, ProjectConfig};
    use atm_db::{Query, SharedMemoryStore, StoreRegistry};
    let with = |ids: &'static [&'static str]| {
        Arc::new(move |_: &ProjectConfig, _: Option<&Actor>| {
            let tasks = ids
                .iter()
                .map(|id| serde_json::from_value::<atm_common::Task>(json!({ "id": id })).unwrap())
                .collect();
            Ok(
                SharedMemoryStore::new(MemoryStore::new(tasks, vec![], &Map::new()).unwrap())
                    .open(),
            )
        })
    };
    let mut stores = StoreRegistry::default();
    stores.register(crate::stores::DEFAULT_STORE, with(&["T-1"]));
    stores.register("other", with(&["T-1", "T-2"]));
    let dir = atm_common::test_dir::TestDir::new();
    let of =
        |pairs: &[(&str, &str)]| ProjectConfig::of(ConfigValues::of(pairs).unwrap()).at(dir.path());
    let config = of(&[]);
    let vocabularies = super::VocabularyCache::default();
    let listed = |store: &atm_db::TaskStore, collection: Collection| {
        super::CollectionData::new(store, collection, &config, &vocabularies)
            .tasks(&Query::new())
            .unwrap()
            .len()
    };

    let store = super::open_store(&of(&[]), &stores).unwrap();
    assert_eq!(listed(&store, Collection::Tasks), 1);
    assert_eq!(listed(&store, Collection::Inbox), 0);
    let inbox = super::CollectionData::new(&store, Collection::Inbox, &config, &vocabularies);
    assert_eq!(inbox.vocabulary().unwrap().collection, Collection::Inbox);
    let other = super::open_store(&of(&[(STORE_KEY, "other")]), &stores).unwrap();
    assert_eq!(listed(&other, Collection::Tasks), 2);
    let refused = super::open_store(&of(&[(STORE_KEY, "cloud")]), &stores)
        .err()
        .unwrap()
        .to_string();
    assert!(
        refused
            .ends_with("config: this project is on cloud, which this atm doesn't have: update atm"),
        "{refused}"
    );
    let nowhere = ProjectConfig::of(ConfigValues::of(&[(STORE_KEY, "cloud")]).unwrap());
    assert_eq!(
        super::open_store(&nowhere, &stores)
            .err()
            .unwrap()
            .to_string(),
        "this project is on cloud, which this atm doesn't have: update atm"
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
fn its_review_store_writes_as_the_projects_actor_and_none_is_given_without_one() {
    let mut store = atm_review::MockReviewStore::new();
    store
        .expect_write_as()
        .withf(|author| author == &Actor::from("claude:1"))
        .times(1)
        .return_const(());
    let reviews: Arc<Mutex<dyn atm_review::ReviewStore + Send>> = Arc::new(Mutex::new(store));
    let atm = MemoryRuntime::of(tasks()).with_reviews("p1", reviews);
    let _ = atm.open("p1").with_actor(None);
    let _ = atm.open("p1").with_actor(Some(Actor::from("claude:1")));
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

fn made(text: &str) -> RecordWrite {
    made_as(text, "made")
}

fn made_as(text: &str, name: &str) -> RecordWrite {
    RecordWrite::CreateTask(
        atm_db::TaskPlace::Working,
        Box::new(
            serde_json::from_value::<atm_common::Task>(json!({"id": text, "name": name})).unwrap(),
        ),
    )
}

fn default_priority_set(project: &mut Project, priority: &str) {
    project
        .change_settings(|settings| {
            let mut stored = json!(settings);
            stored["meta"]["default_priority"] = json!(priority);
            *settings = serde_json::from_value(stored).unwrap();
            Ok(())
        })
        .unwrap();
}

#[test]
fn its_vocabulary_is_read_once_until_it_writes_or_is_renewed() {
    let atm = MemoryRuntime::of(tasks());
    let (mut reader, mut writer) = (atm.open("p1"), atm.open("p1"));
    let priority = |project: &Project| project.data().vocabulary().unwrap().default_priority;
    assert_eq!(priority(&reader), "P2");
    default_priority_set(&mut writer, "P1");
    assert_eq!(priority(&writer), "P1", "read again after its own write");
    assert_eq!(priority(&reader), "P2", "kept");
    reader.renewed().unwrap();
    assert_eq!(priority(&reader), "P1", "read again once renewed");
    default_priority_set(&mut writer, "P3");
    reader.write_records(&[made("T-1")], &[]).unwrap();
    assert_eq!(priority(&reader), "P3", "read again after a write");
    let inbox = reader
        .collection_data(atm_common::Collection::Inbox)
        .unwrap();
    assert_eq!(
        inbox.vocabulary().unwrap().collection,
        atm_common::Collection::Inbox,
        "each collection's own"
    );
}

#[test]
fn the_records_are_written_then_the_claims_and_a_refused_write_writes_no_claim() {
    let mut project = bare();
    let id = |text: &str| atm_common::TaskId::parse(text).unwrap();
    let before = project.stamp();
    let claim = |text: &str| ClaimChange::Set(id(text), atm_common::Claim::default());
    project
        .write_records(&[made("T-1")], &[claim("T-1")])
        .unwrap();
    assert!(project.local_record().read().claim(&id("T-1")).is_some());
    assert!(project.data().task(&id("T-1")).unwrap().is_some());
    let claimed = project.stamp();
    assert_ne!(claimed.claims, before.claims, "a claim moves the claims");
    let refused = project.write_records(&[made_as("T-1", "another")], &[claim("T-2")]);
    assert!(matches!(refused, Err(Error::Conflict(_))), "{refused:?}");
    assert!(project.local_record().read().claim(&id("T-2")).is_none());
    assert_eq!(project.stamp(), claimed, "nothing written");
}

#[test]
fn a_clock_far_ahead_should_be_warned_of_by_one_command_and_a_later_one_only_of_a_later_wall_time()
{
    let atm = MemoryRuntime::of(MemoryStore::new(vec![], vec![], &serde_json::Map::new()).unwrap());
    let clocked = |id: &str, clock: &str| {
        RecordWrite::CreateTask(
            atm_db::TaskPlace::Working,
            Box::new(
                serde_json::from_value::<atm_common::Task>(
                    json!({"id": id, "clocks": {"name": clock}}),
                )
                .unwrap(),
            ),
        )
    };
    let command = |writes: &[RecordWrite]| {
        let mut project = atm.open("p1");
        project.write_records(writes, &[]).unwrap();
        project.tell_clock_ahead()
    };
    assert_eq!(command(&[made("T-1")]), None, "every clock right");
    let first = command(&[clocked("T-2", "4102444800000.0@aa")]).unwrap();
    assert!(
        first.starts_with("T-2 holds a change dated 2100-01-01T00:00:00Z, ")
            && first.contains(
                " days ahead of this computer's time. This computer's clock is slow, or another's"
            ),
        "{first}"
    );
    assert_eq!(
        command(&[clocked("T-3", "4102444800000.4@bb")]),
        None,
        "counted on from the one told, the same wall time"
    );
    assert!(
        command(&[clocked("T-4", "4102444900000.0@bb")]).is_some(),
        "a later one"
    );
}

#[test]
fn a_span_ahead_should_be_said_in_the_unit_it_is_best_read_in() {
    for (seconds, said) in [
        (61, "61 seconds"),
        (600, "10 minutes"),
        (3 * 3600, "3 hours"),
        (3 * 86_400, "3 days"),
    ] {
        assert_eq!(super::span_of(seconds), said);
    }
}

#[test]
fn its_stamp_is_its_stores_cursor_its_branch_and_each_working_copys_own_writes() {
    let without = MemoryRuntime::of(MemoryStore::without_data()).open("p1");
    assert!(!without.stamp().has_tasks(), "no data, no stamp of it");
    let other = MemoryStore::new(
        vec![serde_json::from_value(json!({"id": "T-2"})).unwrap()],
        vec![],
        &Map::new(),
    )
    .unwrap();
    let store = tasks()
        .with_here("/repo", "main")
        .with_copy("/wt/a", Some("agent-a"), other);
    let mut project = MemoryRuntime::of(store).open("p1");
    let first = project.stamp();
    assert!(first.has_tasks());
    assert_eq!(
        first.head,
        Some(atm_common::Revision::of_text("main")),
        "the branch checked out"
    );
    let copies: Vec<(String, Option<atm_common::Revision>)> = first
        .copies
        .iter()
        .map(|atm_db::CopyStamp(copy, revision)| (copy.path.clone(), revision.clone()))
        .collect();
    assert_eq!(
        copies,
        [
            ("/repo".to_owned(), Some(atm_common::Revision::counted(0))),
            ("/wt/a".to_owned(), Some(atm_common::Revision::counted(0)))
        ]
    );
    project.write_records(&[made("T-1")], &[]).unwrap();
    assert_ne!(project.stamp().tasks, first.tasks, "a write moves the data");
}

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
        .write_records(
            &[],
            &[ClaimChange::Set(id.clone(), atm_common::Claim::default())],
        )
        .unwrap();
    assert!(told.load(std::sync::atomic::Ordering::Relaxed) >= 1);
    drop(subscription);
}

struct KeptSynced(Arc<std::sync::atomic::AtomicBool>);

impl Drop for KeptSynced {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

#[test]
fn a_projects_subscription_should_keep_its_reviews_synced_until_it_is_dropped() {
    let ended = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let kept = Arc::clone(&ended);
    let mut store = atm_review::MockReviewStore::new();
    store
        .expect_keep_synced()
        .times(1)
        .return_once(move || Ok(Some(atm_db::Subscription::new(KeptSynced(kept)))));
    let project = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::new(Mutex::new(store)))
        .open("p1");
    let subscription = project.subscribe(Arc::new(|| {})).unwrap();
    assert!(!ended.load(std::sync::atomic::Ordering::SeqCst));
    drop(subscription);
    assert!(ended.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn reviews_that_cant_be_read_should_leave_the_project_watched_all_the_same() {
    let mut store = atm_review::MockReviewStore::new();
    store
        .expect_keep_synced()
        .returning(|| Err(atm_common::Error::failed("the reviews can't be read")));
    let project = MemoryRuntime::of(tasks())
        .with_reviews("p1", Arc::new(Mutex::new(store)))
        .open("p1");
    assert!(project.subscribe(Arc::new(|| {})).is_ok());
}

#[test]
fn a_project_works_on_one_collection_at_a_time_and_a_copy_on_other_tasks_has_only_its_own() {
    use atm_common::Collection;
    let project = bare();
    assert_eq!(project.collection(), Collection::Tasks);
    let id = atm_common::TaskId::parse("T-1").unwrap();
    let mut inbox = project.on_collection(Collection::Inbox).unwrap();
    assert_eq!(inbox.collection(), Collection::Inbox);
    inbox
        .decide_with_archive(Project::every_task_and_the_archive, |record, _| {
            record.tasks_mut().push(
                serde_json::from_value::<atm_common::Task>(
                    json!({"id": "T-1", "collection": "inbox"}),
                )
                .unwrap(),
            );
            Ok(())
        })
        .unwrap();
    assert_eq!(
        inbox.data().vocabulary().unwrap().collection,
        Collection::Inbox
    );
    assert!(inbox.data().task(&id).unwrap().is_some());
    let same = inbox.on_collection(Collection::Inbox).unwrap();
    assert!(same.data().task(&id).unwrap().is_some());
    let tasks_again = same.on_collection(Collection::Tasks).unwrap();
    assert!(tasks_again.data().task(&id).unwrap().is_none());
    assert_eq!(
        tasks_again.data().vocabulary().unwrap().collection,
        Collection::Tasks
    );
    let copy = tasks_again.on_store(atm_db::SharedMemoryStore::new(tasks()).open());
    assert_eq!(
        copy.collection_data(Collection::Inbox).err(),
        Some(Error::Refused(super::NO_OTHER_COLLECTION.into()))
    );
    assert_eq!(
        copy.on_collection(Collection::Inbox).err(),
        Some(Error::Refused(super::NO_OTHER_COLLECTION.into()))
    );
}

#[test]
fn a_projects_view_lists_the_collection_it_is_on_and_its_other_collection_is_at_hand() {
    use atm_common::{Collection, Task};
    use atm_db::{Dao, Query};
    let mut item: Task = serde_json::from_value(json!({"id": "I-1"})).unwrap();
    item.set_collection(Collection::Inbox);
    let task: Task = serde_json::from_value(json!({"id": "T-1"})).unwrap();
    let store = MemoryStore::new(vec![task, item], vec![], &Map::new()).unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    let listed = |data: super::CollectionData<'_>| -> Vec<String> {
        data.view()
            .task_dao()
            .unwrap()
            .list(&Query::new(), None)
            .unwrap()
            .entries
            .iter()
            .filter_map(|t| t.id().map(ToString::to_string))
            .collect()
    };
    assert_eq!(listed(project.data()), ["T-1"]);
    let inbox = project.collection_data(Collection::Inbox).unwrap();
    assert_eq!(listed(inbox), ["I-1"]);
    assert_eq!(
        project.stored_tasks(&Query::new()).unwrap().len(),
        2,
        "every collection's"
    );
    let on_inbox = project.on_collection(Collection::Inbox).unwrap();
    assert_eq!(listed(on_inbox.data()), ["I-1"]);
    assert_eq!(
        listed(on_inbox.collection_data(Collection::Tasks).unwrap()),
        ["T-1"]
    );
}
