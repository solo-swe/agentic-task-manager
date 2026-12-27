use std::cell::Cell;

use atm_common::{Error, Task};
use atm_db::{Dao, MemoryStore};
use serde_json::{Value, json};

use super::*;
use crate::runtime::MemoryRuntime;

fn task(value: Value) -> Task {
    serde_json::from_value(value).expect("a task")
}

fn fixture() -> MemoryRuntime {
    MemoryRuntime::of(
        MemoryStore::new(
            vec![task(json!({"id": "T-1", "number": 1, "status": "todo"}))],
            Vec::new(),
            json!({"key": "ATM", "format": 2}).as_object().unwrap(),
        )
        .unwrap(),
    )
}

fn key(role: ProjectRole) -> PoolKey {
    PoolKey {
        address: ProjectAddress::parse("memory:default.p1").unwrap(),
        collection: None,
        role,
    }
}

fn ids(project: &Project) -> Vec<String> {
    project
        .stored_tasks(&atm_db::Query::default())
        .unwrap()
        .iter()
        .filter_map(|t| t.id().map(ToString::to_string))
        .collect()
}

#[test]
fn a_project_given_back_is_taken_again_opening_none_and_reads_what_was_written_since() {
    let fixture = fixture();
    let pool = ProjectPool::default();
    let opened = Cell::new(0);
    let open = || {
        opened.set(opened.get() + 1);
        Ok(fixture.open("p1"))
    };
    let first = pool.take(key(ProjectRole::Atm), open).unwrap();
    assert_eq!(ids(&first), ["T-1"]);
    drop(first);
    let writer = fixture.open("p1");
    let mut dao = writer.data().view().task_dao().unwrap();
    dao.create(&task(json!({"id": "T-2", "number": 2, "status": "todo"})))
        .unwrap();
    drop(dao);
    let again = pool.take(key(ProjectRole::Atm), open).unwrap();
    assert_eq!(opened.get(), 1, "the one kept");
    assert!(matches!(again, HeldProject::Kept(_)));
    assert_eq!(ids(&again), ["T-1", "T-2"], "read again, as the data is");
}

#[test]
fn projects_taken_at_once_are_each_their_own_and_all_kept_up_to_the_limit() {
    let fixture = fixture();
    let pool = ProjectPool::default();
    let opened = Cell::new(0);
    let open = || {
        opened.set(opened.get() + 1);
        Ok(fixture.open("p1"))
    };
    let held: Vec<HeldProject> = (0..KEPT_PER_KEY + 2)
        .map(|_| pool.take(key(ProjectRole::Atm), open).unwrap())
        .collect();
    assert_eq!(
        opened.get(),
        KEPT_PER_KEY + 2,
        "none free to take: each opened"
    );
    assert_eq!(
        held.iter()
            .filter(|h| matches!(h, HeldProject::Own(_)))
            .count(),
        2,
        "past the limit, a request's own"
    );
    drop(held);
    assert_eq!(pool.kept(&key(ProjectRole::Atm)), KEPT_PER_KEY);
}

#[test]
fn each_key_has_projects_of_its_own() {
    let fixture = fixture();
    let pool = ProjectPool::default();
    let opened = Cell::new(0);
    let open = || {
        opened.set(opened.get() + 1);
        Ok(fixture.open("p1"))
    };
    drop(pool.take(key(ProjectRole::Atm), open).unwrap());
    drop(pool.take(key(ProjectRole::User), open).unwrap());
    let inbox = PoolKey {
        collection: Some(Collection::Inbox),
        ..key(ProjectRole::Atm)
    };
    drop(pool.take(inbox.clone(), open).unwrap());
    assert_eq!(opened.get(), 3);
    assert_eq!(pool.kept(&key(ProjectRole::Atm)), 1);
    assert_eq!(pool.kept(&key(ProjectRole::User)), 1);
    assert_eq!(pool.kept(&inbox), 1);
}

#[test]
fn a_project_that_cant_be_opened_is_the_refusal_and_nothing_is_kept() {
    let pool = ProjectPool::default();
    let refused = pool
        .take(key(ProjectRole::Atm), || {
            Err(Error::NotFound("no such project".into()))
        })
        .err()
        .unwrap();
    assert_eq!(
        refused.to_string(),
        Error::NotFound("no such project".into()).to_string()
    );
    assert_eq!(pool.kept(&key(ProjectRole::Atm)), 0);
}

#[cfg(unix)]
#[test]
fn a_kept_project_whose_folder_fails_its_checks_now_is_refused_as_a_new_one_would_be() {
    let dir = atm_common::test_dir::TestDir::new();
    let folder = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("tasks.json"), r#"{"tasks": []}"#).unwrap();
    let runtime = fixture()
        .listing_folder("default", "p2", dir.path())
        .runtime()
        .keeping_projects();
    let key = PoolKey {
        address: ProjectAddress::of_folder(dir.path()),
        collection: None,
        role: ProjectRole::Atm,
    };
    drop(runtime.held_project(&key).unwrap());
    let secret = dir.path().join("secret.json");
    std::fs::write(&secret, r#"{"tasks": []}"#).unwrap();
    std::os::unix::fs::symlink(&secret, folder.join("tasks-archive.json")).unwrap();
    let refused = runtime.held_project(&key).err().unwrap().to_string();
    assert!(refused.contains("is a symlink"), "{refused}");
}

#[test]
fn a_runtime_keeps_projects_only_once_it_is_told_to() {
    let fixture = fixture();
    let command = fixture.runtime();
    drop(command.held_project(&key(ProjectRole::Atm)).unwrap());
    let own = command.held_project(&key(ProjectRole::Atm)).unwrap();
    assert!(
        matches!(own, HeldProject::Own(_)),
        "a command's runtime opens each"
    );
    let service = fixture.runtime().keeping_projects();
    drop(service.held_project(&key(ProjectRole::Atm)).unwrap());
    let kept = service.held_project(&key(ProjectRole::Atm)).unwrap();
    assert!(
        matches!(kept, HeldProject::Kept(_)),
        "the service's keeps the one it opened"
    );
}

#[test]
fn a_key_opens_its_project_on_its_collection_working_as_its_role() {
    let runtime = fixture().runtime();
    let inbox = PoolKey {
        collection: Some(Collection::Inbox),
        ..key(ProjectRole::Atm)
    };
    assert_eq!(
        inbox.opened(&runtime).unwrap().collection(),
        Collection::Inbox
    );
    assert_eq!(
        key(ProjectRole::Atm).opened(&runtime).unwrap().collection(),
        Collection::Tasks
    );
    let user = key(ProjectRole::User).opened(&runtime).unwrap();
    assert!(
        user.actor().is_some_and(|a| !a.is_agent()),
        "{:?}",
        user.actor()
    );
}
