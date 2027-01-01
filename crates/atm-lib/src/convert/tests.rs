use atm_common::{
    Actor, ClockedRecord, Collection, ObjectId, ProjectConfig, ProjectRecord, StatusId, Task,
};
use atm_db::{MemoryStore, Query, SharedMemoryStore, StoreRegistry, TaskStore};
use atm_review::memory::MemoryStore as Reviews;
use atm_review::open::DEFAULT_REVIEW_STORE;
use atm_review::records::new_live_review;
use atm_review::store::UnreadableReview;
use atm_review::{ReviewFilter, ReviewStore};
use serde_json::{Map, Value, json};

use super::{
    BATCH, ConversionProgress, ConvertedPart, carry_reviews, carry_tasks, everything, present,
    refuse_unreadable, resolved, settings_of, target_of,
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
    let items = target_of("items", &tasks).unwrap();
    assert_eq!(
        (items.store.as_str(), items.reviews.as_str()),
        ("items", DEFAULT_REVIEW_STORE)
    );
    assert_eq!(target_of(shared, &tasks).unwrap().reviews.as_str(), shared);
    let refused = target_of("cloud", &tasks).unwrap_err().to_string();
    assert!(refused.contains("atm converts to items or"), "{refused}");
}

#[test]
fn a_target_configured_names_its_stores_keeping_the_other_keys() {
    let config = ProjectConfig::default()
        .with("vcs", "git")
        .with("store", "files");
    let target = target_of("items", &registry(&["items"])).unwrap();
    let configured = target.applied_to(&config);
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
fn everything_should_hold_a_deleted_task_but_an_archived_copy_over_its_deletion() {
    let mut archived_then_deleted = task(1, "One", "2026-12-01T00:00:00Z");
    let after_every_change = atm_common::hlc::Hlc::parse("1900000000000.0@aa");
    archived_then_deleted.set_deleted(after_every_change.clone());
    let mut deleted = task(3, "Three", "2026-12-01T00:00:00Z");
    deleted.set_deleted(after_every_change);
    let held = store(
        vec![
            archived_then_deleted,
            task(2, "Two", "2026-12-01T00:00:00Z"),
            deleted,
        ],
        vec![task(1, "One", "2026-12-01T00:00:00Z")],
    );
    let all = everything(&held, &ProjectConfig::default()).unwrap();
    let shown: Vec<(String, bool)> = all
        .tasks()
        .iter()
        .map(|t| (t.name().unwrap_or_default().to_owned(), t.is_deleted()))
        .collect();
    assert_eq!(
        shown,
        [
            ("Two".to_owned(), false),
            ("Three".to_owned(), true),
            ("One".to_owned(), false)
        ]
    );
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

fn carried_source() -> ProjectRecord {
    record(vec![
        task(1, "One, later", "2026-12-03T00:00:00Z"),
        task(2, "Two, earlier", "2026-12-01T00:00:00Z"),
        task(3, "Three", "2026-12-01T00:00:00Z"),
        item(4, "A note"),
    ])
}

#[test]
fn into_a_store_with_no_data_the_tasks_and_settings_should_be_written_in_batches_each_told() {
    let source = carried_source();
    let config = ProjectConfig::default();
    let mut empty = SharedMemoryStore::new(MemoryStore::without_data()).open();
    let mut told = Vec::new();
    assert_eq!(
        carry_tasks(&source, (&mut empty, &config), &mut |p| told.push(p)).unwrap(),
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
}

#[test]
fn into_a_store_with_data_each_task_should_be_resolved_with_its_own_and_none_removed() {
    let source = carried_source();
    let config = ProjectConfig::default();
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
        carry_tasks(&source, (&mut held, &config), &mut |p| told.push(p)).unwrap(),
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
}

fn clocked(name: &str, status: &str, name_at: u64, status_at: u64) -> Task {
    let replica = "01a00000-0000-7000-8000-0000000000aa";
    serde_json::from_value(json!({
        "id": "01a00000-0000-7000-8000-000000000001",
        "name": name,
        "status": status,
        "clocks": {
            "name": format!("{name_at}.0@{replica}"),
            "status": format!("{status_at}.0@{replica}"),
        },
    }))
    .unwrap()
}

#[test]
fn a_task_changed_in_both_should_keep_each_fields_later_value_with_its_clock() {
    let source = record(vec![clocked("Renamed in the source", "todo", 3000, 1000)]);
    let mut held = store(vec![clocked("Alpha", "done", 2000, 2000)], Vec::new());
    carry_tasks(&source, (&mut held, &ProjectConfig::default()), &mut |_| ()).unwrap();
    let kept = &listed(&held)[0];
    assert_eq!(kept.name(), Some("Renamed in the source"));
    assert_eq!(kept.status().map(StatusId::as_str), Some("done"));
    let expected = clocked("", "", 3000, 2000);
    for field in ["name", "status"] {
        assert_eq!(
            kept.clocks().and_then(|c| c.of(field)),
            expected.clocks().and_then(|c| c.of(field)),
            "{field}"
        );
    }
}

#[test]
fn into_a_store_with_data_the_sprints_and_releases_it_lacks_should_be_added_and_its_own_kept() {
    let mut source_meta = meta();
    source_meta.insert(
        "sprints".into(),
        json!([{"id": "S1", "goal": "From the source"}, {"id": "S2"}]),
    );
    source_meta.insert("releases".into(), json!([{"id": "2.0"}]));
    let source_store =
        SharedMemoryStore::new(MemoryStore::new(Vec::new(), Vec::new(), &source_meta).unwrap())
            .open();
    let source = settings_of(&source_store, &ProjectConfig::default()).unwrap();
    let mut held_meta = meta();
    held_meta.insert("sprints".into(), json!([{"id": "S1", "goal": "Held"}]));
    held_meta.insert("releases".into(), json!([{"id": "1.0"}]));
    let mut held = SharedMemoryStore::new(
        MemoryStore::new(
            vec![task(5, "Five", "2026-12-02T00:00:00Z")],
            Vec::new(),
            &held_meta,
        )
        .unwrap(),
    )
    .open();
    carry_tasks(&source, (&mut held, &ProjectConfig::default()), &mut |_| ()).unwrap();
    let settings = settings_of(&held, &ProjectConfig::default()).unwrap();
    let sprints: Vec<_> = settings
        .sprint_entries()
        .map(|s| (s.id().as_str().to_owned(), s.goal().map(str::to_owned)))
        .collect();
    assert_eq!(
        sprints,
        [
            ("S1".to_owned(), Some("Held".to_owned())),
            ("S2".to_owned(), None)
        ]
    );
    let releases: Vec<_> = settings
        .release_entries()
        .map(|r| r.id().to_string())
        .collect();
    assert_eq!(releases, ["1.0", "2.0"]);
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
        carry_tasks(&source, (&mut empty, &ProjectConfig::default()), &mut |p| {
            told.push(p);
        })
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
fn a_task_without_an_id_should_be_added_resolving() {
    let no_id: Task = serde_json::from_value(json!({"name": "No ID"})).unwrap();
    let both = resolved(&[task(1, "One", "2026-12-01T00:00:00Z")], &[no_id]);
    assert_eq!(both.len(), 2);
}

#[test]
fn reviews_should_be_carried_whole_and_one_held_the_same_already_left() {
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
        carry_reviews(&source, &mut target, &|_| None, &mut |p| told.push(p)).unwrap(),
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
        carry_reviews(&source, &mut target, &|_| None, &mut |p| told.push(p)).unwrap(),
        (0, 0),
        "it holds them as updated already"
    );
    assert!(told.is_empty(), "nothing to move, nothing told");
}
