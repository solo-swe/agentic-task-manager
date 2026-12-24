//! Carrying a project's data from one store to another (ATM-1086), on stores in memory: every item, each collection,
//! the archive's too, replacing or merging with what the target holds; every review whole, merging by its update; the
//! rewrites once. What `convert` does with the files, the configuration and the commit runs in the CLI suite.

use atm_common::{Actor, Collection, ObjectId, ProjectRecord, Task};
use atm_db::{MemoryStore, Store};
use atm_review::memory::MemoryStore as Reviews;
use atm_review::records::new_live_review;
use atm_review::store::UnreadableReview;
use atm_review::{ReviewFilter, ReviewStore};
use serde_json::{Map, Value, json};

use super::{
    Carrying, StoreTarget, carry_reviews, carry_tasks, everything, merged, refuse_unreadable,
    store_files,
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

/// A store holding these working tasks and archived ones
fn store(tasks: Vec<Task>, archive: Vec<Task>) -> MemoryStore {
    MemoryStore::new(tasks, archive, &meta()).unwrap()
}

/// What a store holding these tasks has as its record
fn record(tasks: Vec<Task>) -> ProjectRecord {
    store(tasks, Vec::new()).record().unwrap().clone()
}

#[test]
fn a_target_is_named_by_its_stores_key() {
    assert_eq!(StoreTarget::parse("sidedb").unwrap(), StoreTarget::Sidedb);
    assert_eq!(
        StoreTarget::parse("json-git").unwrap(),
        StoreTarget::JsonGit
    );
    let refused = StoreTarget::parse("cloud").unwrap_err().to_string();
    assert!(refused.contains("sidedb or json-git"), "{refused}");
    assert_eq!(StoreTarget::Sidedb.reviews().name(), "sidedb");
    assert_eq!(StoreTarget::JsonGit.reviews().name(), "folder");
}

#[test]
fn a_target_configured_names_its_store_and_reviews_keeping_the_other_keys() {
    let config = atm_common::ProjectConfig::default()
        .with("vcs", "git")
        .with("store", "json-git");
    for target in [StoreTarget::Sidedb, StoreTarget::JsonGit] {
        let configured = target.configured(&config);
        assert_eq!(configured.get("store"), Some(target.name()));
        assert_eq!(configured.get("reviews"), Some(target.reviews().name()));
        assert_eq!(configured.get("vcs"), Some("git"));
    }
}

#[test]
fn the_store_files_are_those_of_the_fixed_list_the_task_folder_has() {
    let dir = atm_common::test_dir::TestDir::new();
    assert_eq!(store_files(dir.path()), Vec::<String>::new());
    let folder = dir.path().join(".agentic-task-manager");
    std::fs::create_dir_all(folder.join("reviews")).unwrap();
    for file in ["tasks.json", "inbox-archive.json", "notes.md"] {
        std::fs::write(folder.join(file), "{}").unwrap();
    }
    assert_eq!(
        store_files(dir.path()),
        [
            ".agentic-task-manager/tasks.json",
            ".agentic-task-manager/inbox-archive.json",
            ".agentic-task-manager/reviews"
        ]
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

/// Everything a store holds: its working items of each collection, then its archive's, with its settings
#[test]
fn everything_a_store_holds_is_its_items_and_its_archive() {
    let held = store(
        vec![item(2, "Note")],
        vec![task(1, "One", "2026-12-01T00:00:00Z")],
    );
    let all = everything(&held).unwrap();
    assert_eq!(
        names(&all.tasks().iter().collect::<Vec<_>>()),
        ["Note", "One"]
    );
    assert_eq!(all.info(), held.record().unwrap().info());
}

/// Replacing, the target ends holding exactly the source's items and settings, made first when it has none; merging,
/// a task it hasn't is added, one it holds older replaced, one it holds newer kept, its own others kept
#[test]
fn tasks_are_carried_replacing_or_merging() {
    let source = record(vec![
        task(1, "One, later", "2026-12-03T00:00:00Z"),
        task(2, "Two, earlier", "2026-12-01T00:00:00Z"),
        task(3, "Three", "2026-12-01T00:00:00Z"),
        item(4, "A note"),
    ]);
    let mut empty = MemoryStore::without_data();
    assert_eq!(
        carry_tasks(&source, &mut empty, Carrying::Replace).unwrap(),
        (3, 1)
    );
    assert_eq!(
        names(&empty.list_tasks().unwrap()),
        ["One, later", "Two, earlier", "Three", "A note"]
    );
    assert_eq!(empty.record().unwrap().info(), source.info());

    let mut held = store(
        vec![
            task(1, "One", "2026-12-02T00:00:00Z"),
            task(2, "Two, later", "2026-12-02T00:00:00Z"),
            task(5, "Five, only here", "2026-12-02T00:00:00Z"),
        ],
        Vec::new(),
    );
    assert_eq!(
        carry_tasks(&source, &mut held, Carrying::Merge).unwrap(),
        (4, 1)
    );
    assert_eq!(
        names(&held.list_tasks().unwrap()),
        [
            "One, later",
            "Two, later",
            "Five, only here",
            "Three",
            "A note"
        ]
    );
    carry_tasks(&source, &mut held, Carrying::Replace).unwrap();
    assert_eq!(
        names(&held.list_tasks().unwrap()),
        ["One, later", "Two, earlier", "Three", "A note"],
        "replacing, its own others go"
    );
}

/// A task without an ID is carried as it is, never matched
#[test]
fn a_task_without_an_id_is_added_merging() {
    let no_id: Task = serde_json::from_value(json!({"name": "No ID"})).unwrap();
    let both = merged(&[task(1, "One", "2026-12-01T00:00:00Z")], &[no_id]);
    assert_eq!(both.len(), 2);
}

/// Every review is kept whole; merging, one the target holds as updated or later stays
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
    assert_eq!(
        carry_reviews(&source, &mut target, Carrying::Replace).unwrap(),
        (2, 0)
    );
    assert_eq!(
        target.list(&ReviewFilter::default()).unwrap(),
        source.list(&ReviewFilter::default()).unwrap()
    );
    assert_eq!(
        carry_reviews(&source, &mut target, Carrying::Merge).unwrap(),
        (0, 0),
        "it holds them as updated already"
    );
}
