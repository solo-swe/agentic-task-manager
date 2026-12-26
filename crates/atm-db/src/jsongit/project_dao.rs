use atm_common::task_page::ListCount;
use atm_common::{Error, Project, ProjectRecord, ProjectUid, Result};

use super::JsonGitStore;
use super::paths::Paths;
use crate::change_set::ChangeSet;
use crate::interface::{Dao, Store};
use crate::listing::{page_of, project_value};
use crate::record_query::{Page, Query};

pub struct JsonGitProjectDao {
    store: JsonGitStore,
}

impl JsonGitProjectDao {
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self {
            store: JsonGitStore::new(paths),
        }
    }

    fn settings(&self) -> Result<ProjectRecord> {
        Ok(self.store.loaded()?.record.with_tasks(Vec::new()))
    }

    fn stored(&self) -> Result<Option<Project>> {
        if !self.store.exists() {
            return Ok(None);
        }
        let held = self.settings()?;
        Ok((!held.info().is_empty()).then(|| held.info().clone()))
    }

    fn written(&mut self, project: &Project) -> Result<Project> {
        let held = if self.store.exists() {
            self.settings()?
        } else {
            ProjectRecord::new()
        };
        let mut after = held.clone();
        after.set_info(project.clone());
        if self.store.exists() {
            let mut changes = ChangeSet::default();
            changes.change_settings(held, after);
            self.store.write_change_set(changes)?;
        } else {
            self.store.create(&after)?;
            self.store = JsonGitStore::new(self.store.paths.clone());
        }
        self.stored()?
            .ok_or_else(|| Error::failed("the project's settings weren't kept"))
    }
}

fn id_of(project: &Project) -> Result<&ProjectUid> {
    project
        .id()
        .ok_or_else(|| Error::Invalid("a project without an ID can't be kept".into()))
}

impl Dao<Project> for JsonGitProjectDao {
    type Id = ProjectUid;
    type Position = ListCount;

    fn create(&mut self, record: &Project) -> Result<Project> {
        let id = id_of(record)?;
        if self.stored()?.is_some() {
            return Err(Error::Conflict(format!(
                "a project is kept already: {id} can't be made"
            )));
        }
        self.written(record)
    }

    fn read(&self, id: &ProjectUid) -> Result<Option<Project>> {
        Ok(self.stored()?.filter(|project| project.id() == Some(id)))
    }

    fn update(&mut self, record: &Project) -> Result<Project> {
        let id = id_of(record)?;
        if self.read(id)?.is_none() {
            return Err(Error::NotFound(format!("no project {id}")));
        }
        self.written(record)
    }

    fn delete(&mut self, id: &ProjectUid) -> Result<()> {
        Err(Error::Invalid(format!(
            "the project {id} can't be deleted from its own task data"
        )))
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<Project, ListCount>> {
        Ok(page_of(&self.stored()?, project_value, query, after))
    }
}
