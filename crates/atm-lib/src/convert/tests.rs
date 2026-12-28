use atm_common::{Actor, Collection, ObjectId, ProjectConfig, ProjectRecord, Task};
use atm_db::{MemoryStore, Query, SharedMemoryStore, StoreRegistry, TaskStore};
use atm_review::memory::MemoryStore as Reviews;
use atm_review::open::DEFAULT_REVIEW_STORE;
use atm_review::records::new_live_review;
use atm_review::store::UnreadableReview;
use atm_review::{ReviewFilter, ReviewStore};
use serde_json::{Map, Value, json};

use super::{
    BATCH, Carrying, ConversionProgress, ConvertedPart, StoreTarget, carry_reviews, carry_tasks,
    everything, merged, present, refuse_unreadable, settings_of,
};

fn task(id: u8, name: &str, updated: &str) -> Task {
    serde_json::from_value(json!({
        "id": format!("01a00000-0000-7000-8000-00000000000{id}"),
        "name": name,
        "status": "todo",
        "updated_at": updated,
    }))
    .unwrap()
}

fn item(id: u8, name: &str) -> Task {
    let mut item = task(id, name, "2026-12-01T00:00:00Z");
    item.set_collection(Collection::Inbox);
    item
}

fn names(tasks: &[&Task]) -> Vec<String> {
    tasks
        .iter()
        .map(|t| t.name().unwrap_or_default().to_string())
        .collect()
}

fn meta() -> Map<String, Value> {
    json!({"project": "Demo", "key": "DEM"})
        .as_object()
        .unwrap()
        .clone()
}

fn store(tasks: Vec<Task>, archive: Vec<Task>) -> TaskStore {
    SharedMemoryStore::new(MemoryStore::new(tasks, archive, &meta()).unwrap()).open()
}

fn listed(store: &TaskStore) -> Vec<Task> {
    crate::pages::every(&store.task_dao().unwrap(), &Query::new()).unwrap()
}

fn record(tasks: Vec<Task>) -> ProjectRecord {
    let held = store(tasks, Vec::new());
    settings_of(&held, &ProjectConfig::default())
        .unwrap()
        .with_tasks(listed(&held))
}

fn names_of(store: &TaskStore) -> Vec<String> {
    names(&listed(store).iter().collect::<Vec<_>>())
}

fn registry(keys: &[&str]) -> StoreRegistry {
    let mut registry = StoreRegistry::default();
    for key in keys {
        registry.register(
            key,
            std::sync::Arc::new(|_: &ProjectConfig, _: Option<&atm_common::Actor>| {
                Err(atm_common::Error::Invalid("not opened".into()))
            }),
        );
    }
    registry
}

#[test]
fn a_target_is_a_task_stores_key_with_the_review_store_of_that_key_or_the_default() {
    let review_keys = atm_review::open::review_store_keys();
    let shared = review_keys[review_keys.len() - 1];
    let tasks = registry(&["items", shared]);
    let items = StoreTarget::of("items", &tasks).unwrap();
    assert_eq!(
        (items.store.as_str(), items.reviews.as_str()),
        ("items", DEFAULT_REVIEW_STORE)
    );
    assert_eq!(StoreTarget::of(shared, &tasks).unwrap().reviews, shared);
    let refused = StoreTarget::of("cloud", &tasks).unwrap_err().to_string();
    assert!(refused.contains("atm converts to items or"), "{refused}");
}

#[test]
fn a_target_configured_names_its_stores_keeping_the_other_keys() {
    let config = ProjectConfig::default()
        .with("vcs", "git")
        .with("store", "files");
    let target = StoreTarget::of("items", &registry(&["items"])).unwrap();
    let configured = target.configured(&config);
    assert_eq!(configured.get("store"), Some("items"));
    assert_eq!(configured.get("reviews"), Some(DEFAULT_REVIEW_STORE));
    assert_eq!(configured.get("vcs"), Some("git"));
}

#[test]
fn only_the_data_files_the_working_tree_has_are_present() {
    let dir = atm_common::test_dir::TestDir::new();
    std::fs::create_dir_all(dir.path().join("data/folder")).unwrap();
    std::fs::write(dir.path().join("data/one.json"), "{}").unwrap();
    let paths = ["data/one.json", "data/two.json", "data/folder"].map(String::from);
    assert_eq!(
        present(dir.path(), paths.to_vec()),
        ["data/one.json", "data/folder"]
    );
}

#[test]
fn a_source_with_reviews_it_cant_read_is_refused_naming_the_first() {
    assert!(refuse_unreadable(&[]).is_ok());
    let unreadable = |n: u8| UnreadableReview {
        name: format!("CR-{n}-abcd"),
        reference: format!("CR-{n}"),
        problem: "written by an older atm".into(),
    };
    let refused = refuse_unreadable(&[unreadable(1), unreadable(2)])
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with("2 review(s) can't be read"),
        "{refused}"
    );
    assert!(
        refused.contains("(CR-1: written by an older atm)"),
        "{refused}"
    );
    assert!(refused.contains("atm db migrate"), "{refused}");
}

#[test]
fn everything_a_store_holds_is_its_items_and_its_archive() {
    let held = store(
        vec![item(2, "Note")],
        vec![task(1, "One", "2026-12-01T00:00:00Z")],
    );
    let all = everything(&held, &ProjectConfig::default()).unwrap();
    assert_eq!(
        names(&all.tasks().iter().collect::<Vec<_>>()),
        ["Note", "One"]
    );
    assert_eq!(all.project_name(), Some("Demo"));
}

#[test]
fn a_stores_settings_are_its_project_sprints_and_releases_from_their_daos() {
    let mut meta = meta();
    meta.insert(
        "sprints".into(),
        json!([{"id": "S1"}, {"id": "S2", "manual_order": 0.5}]),
    );
    meta.insert("releases".into(), json!([{"id": "1.0"}]));
    let held =
        SharedMemoryStore::new(MemoryStore::new(Vec::new(), Vec::new(), &meta).unwrap()).open();
    let settings = settings_of(&held, &ProjectConfig::default()).unwrap();
    let held_as_given: ProjectRecord = serde_json::from_value(json!({"meta": meta})).unwrap();
    assert_eq!(settings, held_as_given);
    let empty = SharedMemoryStore::new(MemoryStore::without_data()).open();
    assert_eq!(
        settings_of(&empty, &ProjectConfig::default()).unwrap(),
        ProjectRecord::of(atm_common::Project::default(), Vec::new()),
        "a store with no data yet: the defaults, no sprints or releases"
    );
    let named = ProjectConfig::default().with(
        atm_common::project_config::PROJECT_KEY,
        "01a00000-0000-7000-8000-0000000000ff",
    );
    assert!(
        settings_of(&held, &named).is_err(),
        "a project the configuration names that the store doesn't hold"
    );
}

#[test]
fn tasks_are_carried_replacing_or_merging() {
    let source = record(vec![
        task(1, "One, later", "2026-12-03T00:00:00Z"),
        task(2, "Two, earlier", "2026-12-01T00:00:00Z"),
        task(3, "Three", "2026-12-01T00:00:00Z"),
        item(4, "A note"),
    ]);
    let config = ProjectConfig::default();
    let mut empty = SharedMemoryStore::new(MemoryStore::without_data()).open();
    let mut told = Vec::new();
    assert_eq!(
        carry_tasks(
            &source,
            (&mut empty, &config),
            Carrying::Replace,
            &mut |p| told.push(p)
        )
        .unwrap(),
        (3, 1)
    );
    assert_eq!(
        told,
        [
            progress(ConvertedPart::Tasks, 0, 3),
            progress(ConvertedPart::Tasks, 3, 3),
            progress(ConvertedPart::InboxItems, 0, 1),
            progress(ConvertedPart::InboxItems, 1, 1),
        ]
    );
    assert_eq!(
        names_of(&empty),
        ["One, later", "Two, earlier", "Three", "A note"]
    );
    assert_eq!(settings_of(&empty, &config).unwrap().info(), source.info());

    let mut held = store(
        vec![
            task(1, "One", "2026-12-02T00:00:00Z"),
            task(2, "Two, later", "2026-12-02T00:00:00Z"),
            task(5, "Five, only here", "2026-12-02T00:00:00Z"),
        ],
        Vec::new(),
    );
    let mut told = Vec::new();
    assert_eq!(
        carry_tasks(&source, (&mut held, &config), Carrying::Merge, &mut |p| {
            told.push(p);
        })
        .unwrap(),
        (4, 1)
    );
    assert_eq!(
        told,
        [
            progress(ConvertedPart::Tasks, 0, 4),
            progress(ConvertedPart::InboxItems, 0, 1),
            progress(ConvertedPart::Tasks, 4, 4),
            progress(ConvertedPart::InboxItems, 1, 1),
        ],
        "into data there already: one write, told before and after"
    );
    assert_eq!(
        names_of(&held),
        [
            "One, later",
            "Two, later",
            "Five, only here",
            "Three",
            "A note"
        ]
    );
    carry_tasks(
        &source,
        (&mut held, &config),
        Carrying::Replace,
        &mut |_| (),
    )
    .unwrap();
    assert_eq!(
        names_of(&held),
        ["One, later", "Two, earlier", "Three", "A note"],
        "replacing, its own others go"
    );
}

fn progress(part: ConvertedPart, done: usize, total: usize) -> ConversionProgress {
    ConversionProgress { part, done, total }
}

#[test]
fn many_tasks_are_written_in_batches_each_told_and_none_lost() {
    let many = 2 * BATCH + 1;
    let source = record(
        (1..=many)
            .map(|n| {
                serde_json::from_value(json!({
                    "id": format!("01a00000-0000-7000-8000-{n:012}"),
                    "name": "A task",
                    "status": "todo",
                }))
                .unwrap()
            })
            .collect(),
    );
    let mut empty = SharedMemoryStore::new(MemoryStore::without_data()).open();
    let mut told = Vec::new();
    assert_eq!(
        carry_tasks(
            &source,
            (&mut empty, &ProjectConfig::default()),
            Carrying::Replace,
            &mut |p| told.push(p)
        )
        .unwrap(),
        (many, 0)
    );
    assert_eq!(
        told,
        [
            progress(ConvertedPart::Tasks, 0, many),
            progress(ConvertedPart::Tasks, BATCH, many),
            progress(ConvertedPart::Tasks, 2 * BATCH, many),
            progress(ConvertedPart::Tasks, many, many),
        ]
    );
    assert_eq!(names_of(&empty).len(), many);
}

#[test]
fn a_task_without_an_id_is_added_merging() {
    let no_id: Task = serde_json::from_value(json!({"name": "No ID"})).unwrap();
    let both = merged(&[task(1, "One", "2026-12-01T00:00:00Z")], &[no_id]);
    assert_eq!(both.len(), 2);
}

#[test]
fn reviews_are_carried_whole_and_merged_by_their_update() {
    let baseline = ObjectId::parse(&"a1".repeat(20)).unwrap();
    let mut source = Reviews::new();
    for title in ["One", "Two"] {
        source
            .create_live(new_live_review(
                title,
                Some(Actor::from("Ana")),
                Vec::new(),
                baseline.clone(),
            ))
            .unwrap();
    }
    let mut target = Reviews::new();
    let mut told = Vec::new();
    assert_eq!(
        carry_reviews(&source, &mut target, Carrying::Replace, &mut |p| told
            .push(p))
        .unwrap(),
        (2, 0)
    );
    assert_eq!(
        told,
        [
            progress(ConvertedPart::Reviews, 0, 2),
            progress(ConvertedPart::Reviews, 2, 2),
        ]
    );
    assert_eq!(
        target.list(&ReviewFilter::default()).unwrap(),
        source.list(&ReviewFilter::default()).unwrap()
    );
    let mut told = Vec::new();
    assert_eq!(
        carry_reviews(&source, &mut target, Carrying::Merge, &mut |p| told.push(p)).unwrap(),
        (0, 0),
        "it holds them as updated already"
    );
    assert!(told.is_empty(), "nothing to move, nothing told");
}
