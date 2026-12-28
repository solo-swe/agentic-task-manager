use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Error, Project, ProjectRecord, ProjectUid, Result};

use super::task_files::TaskFiles;
use crate::change_set::ChangeSet;
use crate::interface::Dao;
use crate::listing::{count_of, page_of, project_value};
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};

pub struct JsonGitProjectDao<'a> {
    files: &'a TaskFiles,
}

impl<'a> JsonGitProjectDao<'a> {
    #[must_use]
    pub fn new(files: &'a TaskFiles) -> Self {
        Self { files }
    }

    fn settings(&self) -> Result<ProjectRecord> {
        Ok(self.files.snapshot()?.file.record.with_tasks(Vec::new()))
    }

    fn stored(&self) -> Result<Option<Project>> {
        if !self.files.exists() {
            return Ok(None);
        }
        let held = self.settings()?;
        Ok((!held.info().is_empty()).then(|| held.info().clone()))
    }

    fn written(&self, project: &Project) -> Result<Project> {
        let exists = self.files.exists();
        let held = if exists {
            self.settings()?
        } else {
            ProjectRecord::new()
        };
        let mut after = held.clone();
        after.set_info(project.clone());
        if exists {
            let mut changes = ChangeSet::default();
            changes.change_settings(&held, &after);
            self.files.write_change_set(changes)?;
        } else {
            self.files.create(&after)?;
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

impl Dao<Project> for JsonGitProjectDao<'_> {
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
        if !self
            .stored()?
            .is_some_and(|project| crate::listing::named(&project, id))
        {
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
        page_of(&self.stored()?, project_value, query, after)
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        count_of(&self.stored()?, project_value, query, by)
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Project, ProjectUid>> {
        Ok(ChangeBatch::of_whole_data(since, self.files.cursor()))
    }
}
