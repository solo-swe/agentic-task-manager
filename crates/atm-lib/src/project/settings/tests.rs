use atm_common::project_config::PROJECT_KEY;
use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, ConfigValues, Error, ProjectConfig, ProjectUid, Result};
use atm_db::{ChangeBatch, Dao, MemoryStore, Page, Query};
use serde_json::json;

use super::own_project;
use crate::runtime::MemoryRuntime;

fn project(id: &str, name: &str) -> atm_common::Project {
    serde_json::from_value(json!({"id": id, "project": name})).unwrap()
}

struct HeldProjects(Vec<atm_common::Project>);

impl Dao<atm_common::Project> for HeldProjects {
    type Id = ProjectUid;
    type Position = ListCount;

    fn create(&mut self, record: &atm_common::Project) -> Result<atm_common::Project> {
        self.0.push(record.clone());
        Ok(record.clone())
    }

    fn read(&self, id: &ProjectUid) -> Result<Option<atm_common::Project>> {
        Ok(self.0.iter().find(|p| p.id() == Some(id)).cloned())
    }

    fn update(&mut self, record: &atm_common::Project) -> Result<atm_common::Project> {
        Ok(record.clone())
    }

    fn delete(&mut self, _id: &ProjectUid) -> Result<()> {
        Ok(())
    }

    fn list(
        &self,
        _query: &Query,
        _after: Option<&ListCount>,
    ) -> Result<Page<atm_common::Project, ListCount>> {
        Ok(Page {
            entries: self.0.clone(),
            next: None,
        })
    }

    fn count(&self, _query: &Query, _by: Option<atm_db::Field>) -> Result<atm_db::FieldCounts> {
        Ok(atm_db::FieldCounts::of_total(ListCount::of_len(
            self.0.len(),
        )))
    }

    fn changes(
        &self,
        since: &ChangeCursor,
    ) -> Result<ChangeBatch<atm_common::Project, ProjectUid>> {
        Ok(ChangeBatch::of_whole_data(since, since.clone()))
    }
}

fn naming(id: Option<&str>) -> ProjectConfig {
    let config = ProjectConfig::of(ConfigValues::default());
    match id {
        Some(id) => config.with(PROJECT_KEY, id),
        None => config,
    }
}

fn refusal(config: &ProjectConfig, dao: &HeldProjects) -> Error {
    own_project(config, dao).unwrap_err()
}

#[test]
fn the_only_project_a_store_holds_is_its_own_without_a_name() {
    let one = HeldProjects(vec![project("p-1", "One")]);
    assert_eq!(
        own_project(&naming(None), &one).unwrap(),
        project("p-1", "One")
    );
    assert_eq!(
        own_project(&naming(Some("p-1")), &one).unwrap(),
        project("p-1", "One")
    );
}

#[test]
fn of_several_the_configuration_names_which_and_without_a_name_none_is_taken() {
    let several = HeldProjects(vec![project("p-1", "One"), project("p-2", "Two")]);
    assert_eq!(
        own_project(&naming(Some("p-2")), &several).unwrap(),
        project("p-2", "Two")
    );
    let unnamed = refusal(&naming(None), &several);
    assert_eq!(unnamed.code(), 2);
    assert!(
        unnamed.to_string().contains("`project = <id>`"),
        "{unnamed}"
    );
}

#[test]
fn a_store_holding_none_yet_has_the_defaults_and_an_id_it_holds_none_of_is_not_found() {
    let none = HeldProjects(Vec::new());
    assert_eq!(
        own_project(&naming(None), &none).unwrap(),
        atm_common::Project::default()
    );
    let one = HeldProjects(vec![project("p-1", "One")]);
    assert_eq!(
        refusal(&naming(Some("p-9")), &one).to_string(),
        "its store holds no project p-9"
    );
    assert_eq!(
        own_project(&naming(Some("")), &one).unwrap(),
        project("p-1", "One"),
        "an empty name names none"
    );
}

#[test]
fn a_project_without_task_data_has_the_defaults_where_its_store_reads_it_as_empty() {
    let empty = MemoryRuntime::of(MemoryStore::without_data()).open("p1");
    assert_eq!(empty.settings().unwrap(), atm_common::Project::default());
}

#[test]
fn a_projects_settings_are_read_through_its_stores_project_dao() {
    let meta = json!({"id": "p-1", "project": "Demo", "key": "DEM"});
    let store = MemoryStore::new(Vec::new(), Vec::new(), meta.as_object().unwrap()).unwrap();
    let settings = MemoryRuntime::of(store).open("p1").settings().unwrap();
    let expected: atm_common::Project = serde_json::from_value(meta).unwrap();
    assert_eq!(settings, expected);
}
