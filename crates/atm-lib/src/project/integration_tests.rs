use std::sync::Arc;

use serde_json::json;

use super::Project;
use crate::runtime::MemoryRuntime;

fn runtime() -> Arc<crate::AtmRuntime> {
    Arc::new(MemoryRuntime::default().runtime())
}

#[cfg(unix)]
#[test]
fn a_project_whose_review_store_refuses_its_folder_isnt_opened() {
    let dir = atm_common::test_dir::TestDir::new();
    let elsewhere = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::os::unix::fs::symlink(elsewhere.path(), task_dir.join("reviews")).unwrap();
    let config = atm_common::ProjectConfig::default().at(dir.path());
    let refused = Project::open(config, runtime(), None).err().unwrap();
    assert!(
        matches!(refused, atm_common::Error::Refused(_)),
        "{refused}"
    );
}

#[test]
fn a_change_with_an_unreadable_local_record_writes_nothing() {
    let dir = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    let tasks = "{\"tasks\": [{\"id\": \"T-1\"}]}";
    std::fs::write(task_dir.join("tasks.json"), tasks).unwrap();
    std::fs::write(task_dir.join("claims-store.json"), "[]").unwrap();
    let config = atm_common::ProjectConfig::default().at(dir.path());
    let mut project = Project::open(config, runtime(), None).unwrap();
    let mut ran = false;
    let refused = crate::changes::decide_named(&mut project, &[], |work| {
        ran = true;
        work.tasks()
            .push(serde_json::from_value::<atm_common::Task>(json!({"id": "T-2"})).unwrap());
        Ok(())
    });
    assert!(refused.unwrap_err().to_string().contains("can't be read"));
    assert!(!ran, "the change never ran");
    assert_eq!(
        std::fs::read_to_string(task_dir.join("tasks.json")).unwrap(),
        tasks
    );
}

#[test]
fn a_project_naming_a_store_atm_doesnt_have_isnt_opened() {
    let dir = atm_common::test_dir::TestDir::new();
    let task_dir = dir.path().join(atm_common::TASK_DIR);
    std::fs::create_dir_all(&task_dir).unwrap();
    std::fs::write(task_dir.join("config"), "store = cloud\n").unwrap();
    let config = atm_db::project_config(dir.path()).unwrap();
    let refused = Project::open(config, runtime(), None).err().unwrap();
    assert!(
        refused
            .to_string()
            .ends_with("config: this project is on cloud, which this atm doesn't have: update atm"),
        "{refused}"
    );
}
