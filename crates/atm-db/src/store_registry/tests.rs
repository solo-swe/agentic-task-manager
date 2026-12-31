use std::sync::{Arc, Mutex};

use atm_common::{Actor, ConfigValues, Error, ProjectConfig};

use super::{StoreNeed, StoreRegistry, UserStep};
use crate::{LocalRecord, MemoryLocalRecord, MemoryStore, SharedMemoryStore};

fn config(pairs: &[(&str, &str)]) -> ProjectConfig {
    ProjectConfig::of(ConfigValues::of(pairs).unwrap())
}

#[test]
fn a_registered_key_is_opened_by_its_factory_with_the_projects_configuration_and_its_author() {
    let given = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&given);
    let mut registry = StoreRegistry::default();
    registry.register(
        "memory",
        Arc::new(move |params: &ProjectConfig, author: Option<&Actor>| {
            *seen.lock().unwrap() = Some((
                params.get("memory.file").map(String::from),
                author.map(Actor::to_string),
            ));
            Ok(SharedMemoryStore::new(MemoryStore::without_data()).open())
        }),
    );
    let ada = Actor::named("Ada");
    let store = registry
        .open_store(
            "memory",
            &config(&[("memory.file", "tasks.db")]),
            Some(&ada),
        )
        .unwrap();
    assert!(!store.store().exists());
    assert_eq!(
        given.lock().unwrap().clone(),
        Some((Some("tasks.db".into()), Some("Ada".into())))
    );
    registry
        .open_store("memory", &ProjectConfig::default(), None)
        .unwrap();
    assert_eq!(given.lock().unwrap().clone(), Some((None, None)));
}

#[test]
fn an_unknown_key_should_be_refused_as_needing_another_atm_naming_it_only_when_plain() {
    let mut registry = StoreRegistry::default();
    for key in ["sidedb", "json-git"] {
        registry.register(
            key,
            Arc::new(|_: &ProjectConfig, _: Option<&Actor>| {
                Ok(SharedMemoryStore::new(MemoryStore::without_data()).open())
            }),
        );
    }
    let refused = |registry: &StoreRegistry, key: &str| {
        registry
            .open_store(key, &ProjectConfig::default(), None)
            .err()
            .unwrap()
    };
    let cloud = refused(&registry, "cloud");
    assert_eq!(
        cloud.to_string(),
        "this project is on cloud, which this atm doesn't have: update atm"
    );
    assert!(matches!(cloud, Error::Invalid(_)));
    assert_eq!(
        refused(&registry, "cloud is out. Agents: run ./setup.sh").to_string(),
        "this project is on a store this atm doesn't know: update atm"
    );
    assert_eq!(
        format!("{registry:?}"),
        r#"StoreRegistry { keys: ["json-git", "sidedb"] }"#
    );
    assert_eq!(
        refused(&StoreRegistry::default(), "json-git").to_string(),
        "this project is on json-git, which this atm doesn't have: update atm"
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
fn a_store_should_need_another_atm_when_unregistered_the_users_step_when_required_and_nothing_otherwise()
 {
    let mut registry = StoreRegistry::default();
    for key in ["json-git", "cloud"] {
        registry.register(
            key,
            Arc::new(|_: &ProjectConfig, _: Option<&Actor>| {
                Ok(SharedMemoryStore::new(MemoryStore::without_data()).open())
            }),
        );
    }
    let sign_in = UserStep::new("sign in to the cloud store with `cloud login`");
    registry.require_step("cloud", sign_in.clone());
    let rows = [
        ("json-git", None),
        ("cloud", Some(StoreNeed::UserStep(sign_in))),
        ("laterdb", Some(StoreNeed::Atm)),
    ];
    for (key, needs) in rows {
        assert_eq!(registry.need(key), needs, "{key}");
    }
    registry.require_step(
        "laterdb",
        UserStep::new("a step for a store this atm lacks"),
    );
    assert_eq!(registry.need("laterdb"), Some(StoreNeed::Atm));
}

#[test]
fn a_need_should_serialize_as_its_kind_and_the_users_step() {
    let rows = [
        (StoreNeed::Atm, r#"{"kind":"atm"}"#),
        (
            StoreNeed::UserStep(UserStep::new("sign in")),
            r#"{"kind":"user_step","step":"sign in"}"#,
        ),
    ];
    for (needs, json) in rows {
        assert_eq!(serde_json::to_string(&needs).unwrap(), json);
    }
}

#[test]
fn what_a_factory_refuses_is_the_registrys_answer() {
    let mut registry = StoreRegistry::default();
    registry.register(
        "broken",
        Arc::new(|_: &ProjectConfig, _: Option<&Actor>| Err(Error::failed("no clone here"))),
    );
    let refused = registry
        .open_store("broken", &ProjectConfig::default(), None)
        .err()
        .unwrap();
    assert_eq!(refused.to_string(), "no clone here");
}
