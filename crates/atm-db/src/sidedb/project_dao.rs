use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Error, Project, ProjectUid, Result};
use sidedb::Database;

use super::changes::changes_of;
use super::{lazy, schema, updates};
use crate::change_set::ChangeSet;
use crate::interface::Dao;
use crate::listing::{count_of, page_of, project_value};
use crate::record_query::{Change, ChangeBatch, Field, FieldCounts, Page, Query};

pub struct SidedbProjectDao<'a> {
    db: &'a Database,
}

impl<'a> SidedbProjectDao<'a> {
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self { db }
    }

    fn written(&self, project: &Project) -> Result<Project> {
        let held = lazy::settings_record(self.db)?;
        let mut after = held.clone();
        after.set_info(project.clone());
        let mut changes = ChangeSet::default();
        changes.change_settings(&held, &after);
        updates::write(self.db, &changes)?;
        lazy::stored_project(self.db)?
            .ok_or_else(|| Error::failed("the project's settings weren't kept"))
    }
}

fn id_of(project: &Project) -> Result<&ProjectUid> {
    project
        .id()
        .ok_or_else(|| Error::Invalid("a project without an ID can't be kept".into()))
}

impl Dao<Project> for SidedbProjectDao<'_> {
    type Id = ProjectUid;
    type Position = ListCount;

    fn create(&mut self, record: &Project) -> Result<Project> {
        let id = id_of(record)?;
        if lazy::stored_project(self.db)?.is_some() {
            return Err(Error::Conflict(format!(
                "a project is kept already: {id} can't be made"
            )));
        }
        self.written(record)
    }

    fn read(&self, id: &ProjectUid) -> Result<Option<Project>> {
        Ok(lazy::stored_project(self.db)?.filter(|project| project.id() == Some(id)))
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
        Ok(page_of(
            &lazy::stored_project(self.db)?,
            project_value,
            query,
            after,
        ))
    }

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        Ok(count_of(
            &lazy::stored_project(self.db)?,
            project_value,
            query,
            by,
        ))
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<Project, ProjectUid>> {
        let touched = changes_of(
            self.db,
            &[schema::PROJECT, schema::STATUS],
            since,
            |_| Some(()),
            |()| None::<ProjectUid>,
        )?;
        let changes = if touched.changes.is_empty() {
            Vec::new()
        } else if touched.changes.contains(&Change::Reset) {
            vec![Change::Reset]
        } else {
            vec![lazy::stored_project(self.db)?.map_or(Change::Reset, Change::Kept)]
        };
        Ok(ChangeBatch {
            changes,
            cursor: touched.cursor,
        })
    }
}
