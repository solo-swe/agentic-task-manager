use std::path::Path;
use std::process::Command;

use atm_common::project_config::STORE_KEY;
use atm_common::test_dir::TestDir;
use atm_common::{Actor, ConfigValues, Error, ProjectConfig, ProjectRecord, Task, TaskId};
use atm_db::{Dao, Query, TaskStore};
use serde_json::{Value, json};

use super::{FieldChanges, RecordWrite, write_records};
use crate::project::ProjectRuntime as _;
use crate::runtime::MemoryRuntime;

const ONE: &str = "01a00000-0000-7000-8000-000000000001";
const TWO: &str = "01a00000-0000-7000-8000-000000000002";
const NEW: &str = "01a00000-0000-7000-8000-000000000003";

fn id(text: &str) -> TaskId {
    TaskId::parse(text).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let ran = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(ran.status.success(), "git {args:?}: {ran:?}");
}

fn store_on_disk(key: &str) -> (TestDir, TaskStore) {
    let dir = TestDir::new();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["config", "user.name", "Ada"]);
    git(dir.path(), &["config", "user.email", "ada@example.invalid"]);
    git(
        dir.path(),
        &["commit", "-q", "--allow-empty", "-m", "start"],
    );
    let config = ProjectConfig::of(ConfigValues::of(&[(STORE_KEY, key)]).unwrap()).at(dir.path());
    let runtime = MemoryRuntime::default().runtime();
    let mut store = runtime
        .stores()
        .open_store(key, &config, Some(&Actor::named("Ada")))
        .unwrap();
    let record: ProjectRecord = serde_json::from_value(json!({
        "meta": {"id": "p1", "key": "REF", "sprints": [{"id": "A"}]},
        "tasks": [
            {"id": ONE, "name": "One", "status": "todo"},
            {"id": TWO, "name": "Two", "status": "todo"}
        ]
    }))
    .unwrap();
    store.store_mut().create(&record).unwrap();
    (dir, store)
}

fn task(store: &TaskStore, at: &str) -> Task {
    store.task_dao().unwrap().read(&id(at)).unwrap().unwrap()
}

fn with(held: &Task, fields: &[(&str, Value)]) -> Task {
    let mut value = serde_json::to_value(held).unwrap();
    for (field, set) in fields {
        value[*field] = set.clone();
    }
    serde_json::from_value(value).unwrap()
}

fn update(store: &TaskStore, at: &str, fields: &[(&str, Value)]) -> RecordWrite {
    let read = task(store, at);
    RecordWrite::UpdateTask(
        atm_db::TaskPlace::Working,
        id(at),
        FieldChanges::between(&read, &with(&read, fields)),
    )
}

fn written_elsewhere(store: &TaskStore, at: &str, fields: &[(&str, Value)]) {
    write_records(store, &[update(store, at, fields)]).unwrap();
}

fn names(store: &TaskStore) -> Vec<String> {
    let mut names: Vec<String> = crate::pages::every(&store.task_dao().unwrap(), &Query::new())
        .unwrap()
        .iter()
        .filter_map(|t| t.name().map(String::from))
        .collect();
    names.sort();
    names
}

fn status(store: &TaskStore, at: &str) -> Option<String> {
    task(store, at).status().map(|s| s.as_str().to_owned())
}

#[test]
fn on_each_store_a_batch_stopped_halfway_is_finished_by_writing_it_again_with_no_duplicates() {
    for key in ["json-git", "sidedb"] {
        let (_dir, store) = store_on_disk(key);
        let writes = [
            RecordWrite::CreateTask(
                atm_db::TaskPlace::Working,
                serde_json::from_value(json!({"id": NEW, "name": "New"})).unwrap(),
            ),
            update(&store, ONE, &[("status", json!("done"))]),
            RecordWrite::RemoveTask(atm_db::TaskPlace::Working, id(TWO)),
            RecordWrite::CreateSprint(serde_json::from_value(json!({"id": "B"})).unwrap()),
        ];
        write_records(&store, &writes[..2]).unwrap();
        write_records(&store, &writes).unwrap();
        write_records(&store, &writes).unwrap();
        assert_eq!(names(&store), ["New", "One"], "{key}");
        assert_eq!(status(&store, ONE).as_deref(), Some("done"), "{key}");
        let sprints = crate::pages::every(&store.sprint_dao().unwrap(), &Query::new()).unwrap();
        assert_eq!(
            sprints.iter().map(|s| s.id().as_str()).collect::<Vec<_>>(),
            ["A", "B"],
            "{key}"
        );
    }
}

#[test]
fn on_each_store_an_update_keeps_what_another_write_changed_and_refuses_a_field_it_set() {
    for key in ["json-git", "sidedb"] {
        let (_dir, store) = store_on_disk(key);
        let rename = update(&store, ONE, &[("name", json!("Renamed"))]);
        let finish = update(&store, TWO, &[("status", json!("done"))]);
        written_elsewhere(&store, ONE, &[("status", json!("in_progress"))]);
        written_elsewhere(&store, TWO, &[("status", json!("blocked"))]);
        write_records(&store, &[rename]).unwrap();
        assert_eq!(task(&store, ONE).name(), Some("Renamed"), "{key}");
        assert_eq!(status(&store, ONE).as_deref(), Some("in_progress"), "{key}");
        let refused = write_records(&store, &[finish]).unwrap_err();
        assert!(matches!(refused, Error::Conflict(_)), "{key}: {refused}");
        assert_eq!(status(&store, TWO).as_deref(), Some("blocked"), "{key}");
    }
}

#[test]
fn on_each_store_a_task_is_archived_through_the_writer_where_it_keeps_an_archive_and_refused_elsewhere()
 {
    use atm_db::TaskPlace::{Archive, Working};
    for key in ["json-git", "sidedb"] {
        let (_dir, store) = store_on_disk(key);
        let writes = [
            RecordWrite::CreateTask(Archive, Box::new(task(&store, TWO))),
            RecordWrite::RemoveTask(Working, id(TWO)),
        ];
        match store.store().capabilities().archive {
            atm_db::ArchiveSupport::Kept => {
                write_records(&store, &writes).unwrap();
                write_records(&store, &writes).unwrap();
                assert_eq!(names(&store), ["One"], "{key}");
                let archived = store.archive_dao().unwrap().read(&id(TWO)).unwrap();
                assert_eq!(
                    archived.and_then(|t| t.name().map(String::from)),
                    Some("Two".into()),
                    "{key}"
                );
            }
            atm_db::ArchiveSupport::NotNeeded(_) => {
                let refused = write_records(&store, &writes).unwrap_err();
                assert!(matches!(refused, Error::Failed { .. }), "{key}: {refused}");
                assert_eq!(names(&store), ["One", "Two"], "{key}: nothing removed");
            }
        }
    }
}
