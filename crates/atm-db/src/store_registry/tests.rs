use std::sync::{Arc, Mutex};

use atm_common::{ConfigValues, Error, ProjectConfig};

use super::StoreRegistry;
use crate::{LocalRecord, MemoryLocalRecord, MemoryStore, Store};

fn config(pairs: &[(&str, &str)]) -> ProjectConfig {
    ProjectConfig::of(ConfigValues::of(pairs).unwrap())
}

#[test]
fn a_registered_key_is_opened_by_its_factory_with_the_projects_configuration() {
    let given = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&given);
    let mut registry = StoreRegistry::default();
    registry.register(
        "memory",
        Arc::new(move |params: &ProjectConfig| {
            *seen.lock().unwrap() = params.get("memory.file").map(String::from);
            Ok(Box::new(MemoryStore::without_data()) as Box<dyn Store>)
        }),
    );
    let store = registry
        .open_store("memory", &config(&[("memory.file", "tasks.db")]))
        .unwrap();
    assert!(!store.exists());
    assert_eq!(given.lock().unwrap().as_deref(), Some("tasks.db"));
}

#[test]
fn an_unknown_key_is_refused_naming_those_registered() {
    let mut registry = StoreRegistry::default();
    for key in ["sidedb", "json-git"] {
        registry.register(
            key,
            Arc::new(|_: &ProjectConfig| {
                Ok(Box::new(MemoryStore::without_data()) as Box<dyn Store>)
            }),
        );
    }
    let refused = registry
        .open_store("cloud", &ProjectConfig::default())
        .err()
        .unwrap();
    assert_eq!(
        refused.to_string(),
        "the store \"cloud\" isn't one atm knows (json-git, sidedb)"
    );
    assert!(matches!(refused, Error::Invalid(_)));
    assert_eq!(
        format!("{registry:?}"),
        r#"StoreRegistry { keys: ["json-git", "sidedb"] }"#
    );
    let empty = StoreRegistry::default()
        .open_store("json-git", &ProjectConfig::default())
        .err()
        .unwrap();
    assert_eq!(
        empty.to_string(),
        "the store \"json-git\" isn't one atm knows ()"
    );
}

#[test]
fn the_stores_it_opens_sync_on_their_schedule_until_it_says_when_asked() {
    use atm_common::project_config::StoreSyncing;
    assert_eq!(
        StoreRegistry::default().store_syncing(),
        StoreSyncing::OnSchedule
    );
    assert_eq!(
        StoreRegistry::default()
            .syncing(StoreSyncing::WhenAsked)
            .store_syncing(),
        StoreSyncing::WhenAsked
    );
}

#[test]
fn the_local_record_is_opened_by_its_registered_factory() {
    let mut registry = StoreRegistry::default();
    let refused = registry
        .open_local_record(&ProjectConfig::default())
        .err()
        .unwrap();
    assert_eq!(
        refused.to_string(),
        "atm has no local record to open a project with"
    );
    let given = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&given);
    registry.register_local_record(Arc::new(move |params: &ProjectConfig| {
        *seen.lock().unwrap() = params.get("vcs").map(String::from);
        Ok(Arc::new(MemoryLocalRecord::default()) as Arc<dyn LocalRecord>)
    }));
    assert!(
        registry
            .open_local_record(&config(&[("vcs", "git")]))
            .is_ok()
    );
    assert_eq!(given.lock().unwrap().as_deref(), Some("git"));
}

#[test]
fn what_a_factory_refuses_is_the_registrys_answer() {
    let mut registry = StoreRegistry::default();
    registry.register(
        "broken",
        Arc::new(|_: &ProjectConfig| Err(Error::failed("no clone here"))),
    );
    let refused = registry
        .open_store("broken", &ProjectConfig::default())
        .err()
        .unwrap();
    assert_eq!(refused.to_string(), "no clone here");
}
