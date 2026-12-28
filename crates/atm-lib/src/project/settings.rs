use atm_common::project_config::PROJECT_KEY;
use atm_common::{Error, ProjectConfig, ProjectUid, Result};
use atm_db::{Dao, Query};

use super::Project;

impl Project {
    /// Its project's own settings, read through its store's project DAO: the project its configuration names
    /// (`project = <id>`), or, named by none, the only one its store holds; the defaults while it holds none (task
    /// data that sets nothing, or none yet where the store reads that as empty).
    ///
    /// # Errors
    /// The store can't be read (a store without task data yet, in its own words); it holds none of the ID named; it
    /// holds several and the configuration names none.
    pub fn settings(&self) -> Result<atm_common::Project> {
        if !self.store().exists() {
            self.data().view().task_dao()?.list(&Query::new(), None)?;
            return Ok(atm_common::Project::default());
        }
        own_project(self.config(), &self.data().view().project_dao()?)
    }
}

pub(crate) fn own_project(
    config: &ProjectConfig,
    dao: &impl Dao<atm_common::Project, Id = ProjectUid>,
) -> Result<atm_common::Project> {
    if let Some(named) = config.get(PROJECT_KEY) {
        let id = ProjectUid::parse(named)?;
        return dao
            .read(&id)?
            .ok_or_else(|| Error::NotFound(format!("its store holds no project {id}")));
    }
    let page = dao.list(&Query::new(), None)?;
    match (page.entries.as_slice(), page.next) {
        ([only], None) => Ok(only.clone()),
        ([], None) => Ok(atm_common::Project::default()),
        _ => Err(Error::Invalid(format!(
            "its store holds several projects: its configuration names which with `{PROJECT_KEY} = <id>`"
        ))),
    }
}

#[cfg(test)]
mod tests;
