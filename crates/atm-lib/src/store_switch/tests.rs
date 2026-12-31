use std::sync::Arc;

use atm_common::project_config::{DataLocation, ProjectStores};
use atm_common::{CoordinationRecord, ProjectConfig, StatusId, Task};
use atm_db::{
    LocalRecord, MemoryLocalRecord, MemoryStore, Query, SharedMemoryStore, StoreRegistry, TaskStore,
};
use serde_json::{Map, Value, json};

use super::{converted_to, follow_upstream, followed, named_stores, synced_in};
use crate::AtmRuntime;
use crate::runtime::MemoryRuntime;

const REVIEWS: &str = atm_review::open::DEFAULT_REVIEW_STORE;

fn task(status: &str, clock: &str) -> Task {
    serde_json::from_value(json!({
        "id": "01a00000-0000-7000-8000-000000000001",
        "name": "Alpha",
        "status": status,
        "clocks": {"status": clock},
    }))
    .unwrap()
}

fn meta() -> Map<String, Value> {
    json!({"project": "Demo", "key": "DEM"})
        .as_object()
        .unwrap()
        .clone()
}

fn shared(tasks: Vec<Task>) -> SharedMemoryStore {
    SharedMemoryStore::new(MemoryStore::new(tasks, Vec::new(), &meta()).unwrap())
}

struct Clone {
    files: SharedMemoryStore,
    items: SharedMemoryStore,
    local: MemoryLocalRecord,
    runtime: AtmRuntime,
}

impl Clone {
    fn with(files: Vec<Task>, items: Vec<Task>) -> Self {
        let (files, items) = (shared(files), shared(items));
        let mut stores = StoreRegistry::default();
        for (key, store) in [("files", files.clone()), ("items", items.clone())] {
            stores.register(
                key,
                Arc::new(move |_: &ProjectConfig, _: Option<&atm_common::Actor>| Ok(store.open())),
            );
        }
        Self {
            files,
            items,
            local: MemoryLocalRecord::default(),
            runtime: MemoryRuntime::default().runtime().with_stores(stores),
        }
    }

    fn recording(self, stores: &str, until_pulled: Option<&str>) -> Self {
        let mut held = self.local.hold().unwrap();
        held.record.set_data(DataLocation {
            stores: on(stores),
            until_pulled: until_pulled.map(on),
        });
        self.local.write(held).unwrap();
        self
    }

    fn followed(&self, store: &str) -> ProjectConfig {
        followed(config(store), &self.runtime, &self.local).unwrap()
    }

    fn recorded(&self) -> Option<DataLocation> {
        self.local.read().data().cloned()
    }
}

fn on(store: &str) -> ProjectStores {
    ProjectStores {
        store: store.to_owned(),
        reviews: REVIEWS.to_owned(),
    }
}

fn config(store: &str) -> ProjectConfig {
    ProjectConfig::default().with("store", store)
}

fn statuses(store: &TaskStore) -> Vec<String> {
    crate::pages::every(&store.task_dao().unwrap(), &Query::new())
        .unwrap()
        .iter()
        .filter_map(|t| t.status().map(|s| StatusId::as_str(s).to_owned()))
        .collect()
}

#[test]
fn the_stores_a_config_names_should_be_its_own_else_the_defaults() {
    let named = named_stores(&ProjectConfig::default()).unwrap();
    assert_eq!(
        (named.store.as_str(), named.reviews.as_str()),
        (atm_db::DEFAULT_STORE, REVIEWS)
    );
    assert_eq!(named_stores(&config("items")).unwrap(), on("items"));
}

#[test]
fn a_clone_that_never_synced_should_open_on_its_configs_stores_and_record_nothing() {
    let clone = Clone::with(vec![task("todo", "1000.0@aa")], Vec::new());
    assert_eq!(clone.followed("items"), config("items"));
    assert_eq!(clone.recorded(), None);
    assert!(statuses(&clone.items.open()).is_empty(), "nothing carried");
}

#[test]
fn a_record_naming_the_configs_stores_should_keep_them_and_end_a_wait_for_the_pull() {
    let clone = Clone::with(Vec::new(), Vec::new()).recording("items", None);
    assert_eq!(clone.followed("items"), config("items"));
    let waiting = Clone::with(Vec::new(), Vec::new()).recording("items", Some("files"));
    assert_eq!(waiting.followed("items"), config("items"));
    assert_eq!(
        waiting.recorded(),
        Some(DataLocation {
            stores: on("items"),
            until_pulled: None
        }),
        "the pull came"
    );
}

#[test]
fn a_clone_waiting_for_the_pull_of_a_switch_should_open_on_the_stores_it_followed_into() {
    let clone = Clone::with(Vec::new(), Vec::new()).recording("items", Some("files"));
    let opened = clone.followed("files");
    assert_eq!(opened.get("store"), Some("items"));
    assert_eq!(clone.recorded().unwrap().until_pulled, Some(on("files")));
}

#[test]
fn a_pulled_switch_should_carry_the_clones_data_by_the_merge_rule_and_record_it_last() {
    let clone = Clone::with(
        vec![task("done", "2000.0@aa")],
        vec![task("todo", "1000.0@bb")],
    )
    .recording("files", None);
    assert_eq!(clone.followed("items"), config("items"));
    assert_eq!(
        statuses(&clone.items.open()),
        ["done"],
        "the later clock kept"
    );
    assert_eq!(
        clone.recorded(),
        Some(DataLocation {
            stores: on("items"),
            until_pulled: None
        })
    );
    let older = Clone::with(
        vec![task("done", "1000.0@aa")],
        vec![task("todo", "2000.0@bb")],
    )
    .recording("files", None);
    older.followed("items");
    assert_eq!(
        statuses(&older.items.open()),
        ["todo"],
        "nothing newer lost"
    );
}

#[test]
fn a_switch_to_a_store_this_atm_hasnt_should_leave_the_clone_on_its_own() {
    let clone = Clone::with(vec![task("done", "2000.0@aa")], Vec::new()).recording("files", None);
    assert_eq!(clone.followed("laterdb").get("store"), Some("files"));
    assert_eq!(clone.recorded().unwrap().stores, on("files"));
    assert_eq!(statuses(&clone.files.open()), ["done"]);
}

#[test]
fn a_conversion_should_record_its_stores_and_end_any_wait() {
    let clone = Clone::with(Vec::new(), Vec::new()).recording("items", Some("files"));
    converted_to(&clone.local, on("files")).unwrap();
    assert_eq!(
        clone.recorded(),
        Some(DataLocation {
            stores: on("files"),
            until_pulled: None
        })
    );
}

#[test]
fn data_that_synced_should_be_recorded_where_it_is_once() {
    let runtime = MemoryRuntime::of(MemoryStore::new(Vec::new(), Vec::new(), &meta()).unwrap());
    let project = runtime.open("p1");
    synced_in(&project).unwrap();
    let recorded = project.local_record().read().data().cloned().unwrap();
    assert_eq!(recorded.stores, named_stores(project.config()).unwrap());
    let mut held = project.local_record().hold().unwrap();
    held.record.set_data(DataLocation {
        stores: on("items"),
        until_pulled: None,
    });
    project.local_record().write(held).unwrap();
    synced_in(&project).unwrap();
    assert_eq!(
        project.local_record().read().data().unwrap().stores,
        on("items"),
        "kept"
    );
}

#[test]
fn a_clone_waiting_for_the_pull_of_a_switch_should_not_be_refused_for_the_old_stores_files() {
    let dir = atm_common::test_dir::TestDir::new();
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"meta": {"project": "P"}, "tasks": []}"#,
    );
    dir.with_file(".agentic-task-manager/inbox.json", r#"{"items": []}"#);
    let project = MemoryRuntime::default()
        .listing_folder("default", "p1", dir.path())
        .open("p1");
    assert_eq!(project.problems().unwrap().file.len(), 1);
    let mut held = project.local_record().hold().unwrap();
    held.record.set_data(DataLocation {
        stores: named_stores(project.config()).unwrap(),
        until_pulled: Some(on("items")),
    });
    project.local_record().write(held).unwrap();
    assert_eq!(project.problems().unwrap().file, Vec::<String>::new());
}

#[test]
fn a_project_with_no_version_control_or_branch_should_have_no_upstream_to_follow() {
    let runtime = MemoryRuntime::of(MemoryStore::new(Vec::new(), Vec::new(), &meta()).unwrap());
    assert_eq!(follow_upstream(&runtime.open("p1")).unwrap(), None);
    assert_eq!(
        runtime.open("p1").local_record().read(),
        CoordinationRecord::default()
    );
}
