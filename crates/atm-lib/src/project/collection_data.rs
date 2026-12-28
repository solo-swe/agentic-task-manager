use std::collections::{BTreeMap, HashSet};
use std::num::NonZeroU32;

use atm_common::ProjectConfig;
use atm_common::clash::FieldClash;
use atm_common::collection::Feature;
use atm_common::revision_history::TaskRevisions;
use atm_common::search::SearchText;
use atm_common::{
    Collection, Error, KindCounts, ProjectRecord, Release, Result, Sprint, SprintId, Task, TaskId,
    TaskReference, Vocabulary,
};
use atm_db::{Dao, HeldValue, Query, Store, StoreView, TaskIdPage, TaskPageQuery, TaskStore};

/// A project's data on one collection (ADR-020): its tasks or its inbox's items, with the settings and vocabulary that
/// collection has. Every read keeps to the collection.
#[derive(Clone, Copy)]
pub struct CollectionData<'a> {
    view: StoreView<'a>,
    config: &'a ProjectConfig,
}

impl<'a> CollectionData<'a> {
    /// The data of `collection` in `store`, of the project `config` sets up.
    #[must_use]
    pub fn new(store: &'a TaskStore, collection: Collection, config: &'a ProjectConfig) -> Self {
        Self {
            view: StoreView::new(store, collection),
            config,
        }
    }

    /// Its project's own settings, read through its store's project DAO: the project its configuration names
    /// (`project = <id>`), or, named by none, the only one its store holds; the defaults while it holds none (task
    /// data that sets nothing, or none yet where the store reads that as empty).
    ///
    /// # Errors
    /// The store can't be read (a store without task data yet, in its own words); it holds none of the ID named; it
    /// holds several and the configuration names none.
    pub fn project_settings(&self) -> Result<atm_common::Project> {
        if !self.store().exists() {
            self.view.task_dao()?.list(&Query::new(), None)?;
            return Ok(atm_common::Project::default());
        }
        super::settings::own_project(self.config, &self.view.project_dao()?)
    }

    #[must_use]
    pub fn collection(&self) -> Collection {
        self.view.collection()
    }

    /// Its store, whatever the collection: for what is the same in every collection.
    #[must_use]
    pub fn store(&self) -> &'a dyn Store {
        self.view.store()
    }

    /// Its tasks, read, written and listed on their own; a list keeps to the collection.
    #[must_use]
    pub fn view(&self) -> StoreView<'a> {
        self.view
    }

    /// Every task of the collection `query` matches, in its order, read page after page from the task DAO.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks(&self, query: &Query) -> Result<Vec<Task>> {
        crate::pages::every(&self.view.task_dao()?, query)
    }

    fn own(&self, tasks: Vec<Task>) -> Vec<Task> {
        tasks
            .into_iter()
            .filter(|task| task.collection() == self.collection())
            .collect()
    }

    fn holds(&self, id: &TaskId) -> Result<bool> {
        Ok(self.task(id)?.is_some())
    }

    /// The collection's settings, of the project's `project` ([`crate::Project::settings`]): another collection than
    /// the tasks holds its own collection and no next number (ADR-020).
    #[must_use]
    pub fn settings(&self, project: &atm_common::Project) -> atm_common::Project {
        if self.collection() == Collection::Tasks {
            return project.clone();
        }
        project
            .clone()
            .of_collection(self.collection())
            .without_next_number()
    }

    /// The project's sprints, in their order, from its sprint DAO.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn sprints(&self) -> Result<Vec<Sprint>> {
        crate::pages::every(&self.view.sprint_dao()?, &Query::new())
    }

    /// The project's releases, in their order, from its release DAO.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn releases(&self) -> Result<Vec<Release>> {
        crate::pages::every(&self.view.release_dao()?, &Query::new())
    }

    /// What a change works on: the collection's settings of the project's `project` ([`crate::Project::settings`]),
    /// the sprints and releases from their DAOs, and `tasks`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn working_record(
        &self,
        project: &atm_common::Project,
        tasks: Vec<Task>,
    ) -> Result<ProjectRecord> {
        let mut record = ProjectRecord::of(self.settings(project), tasks);
        let sprints = self.sprints()?;
        if !sprints.is_empty() {
            record.set_sprints(&sprints);
        }
        let releases = self.releases()?;
        if !releases.is_empty() {
            record.set_releases(&releases);
        }
        Ok(record)
    }

    /// The collection's vocabularies, checked.
    ///
    /// # Errors
    /// When the task data can't be read, or its vocabularies can't work.
    pub fn vocabulary(&self) -> Result<Vocabulary> {
        if self.collection() == Collection::Tasks {
            return self.store().vocabulary().cloned();
        }
        Vocabulary::of_record(&self.working_record(&self.project_settings()?, Vec::new())?)
    }

    /// The collection's working task `id`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn task(&self, id: &TaskId) -> Result<Option<Task>> {
        Ok(self
            .store()
            .get_task(id)?
            .filter(|task| task.collection() == self.collection()))
    }

    /// The collection's working tasks of `ids`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_with_ids(&self, ids: &[TaskId]) -> Result<Vec<Task>> {
        Ok(self.own(self.store().read_tasks(ids)?))
    }

    /// The working tasks the rules on `tasks`' dependencies look up: those they depend on, and the tasks those
    /// duplicate, read together.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn dependencies_of(&self, tasks: &[Task]) -> Result<Vec<Task>> {
        let mut named: Vec<TaskId> = tasks
            .iter()
            .flat_map(Task::dependencies)
            .filter_map(TaskReference::task)
            .cloned()
            .collect();
        named.sort();
        named.dedup();
        let mut held = self.tasks_with_ids(&named)?;
        let duplicated: Vec<TaskId> = held
            .iter()
            .filter_map(Task::duplicate_of)
            .filter_map(TaskReference::task)
            .filter(|id| !named.contains(id))
            .cloned()
            .collect();
        held.extend(self.tasks_with_ids(&duplicated)?);
        Ok(held)
    }

    /// The collection's working tasks that name any of `ids` (as a dependency, a related task, …).
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_naming(&self, ids: &[TaskId]) -> Result<Vec<Task>> {
        Ok(self.own(self.store().tasks_naming(ids)?))
    }

    /// The collection's working tasks numbered `number`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_numbered(&self, number: u64) -> Result<Vec<Task>> {
        Ok(self.own(self.store().tasks_numbered(number)?))
    }

    /// The collection's working tasks holding `value`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_holding(&self, value: &HeldValue) -> Result<Vec<Task>> {
        Ok(self.own(self.store().tasks_holding(value)?))
    }

    /// The collection's working tasks with the highest number.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn highest_numbered(&self) -> Result<Vec<Task>> {
        Ok(self.own(self.store().highest_numbered()?))
    }

    /// The collection's working tasks matching `text`, best first.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn search(&self, text: &SearchText) -> Result<Vec<TaskId>> {
        let searching = atm_common::timings::phase("search: the store's index");
        let found = self.store().search(text)?;
        drop(searching);
        let _own = atm_common::timings::phase("search: the collection's own kept");
        let paged = self.task_page(&TaskPageQuery {
            only: Some(found.clone()),
            ..TaskPageQuery::of(self.collection())
        });
        let own: HashSet<TaskId> = match paged {
            Some(page) => page?.ids.into_iter().collect(),
            None => self
                .tasks_with_ids(&found)?
                .into_iter()
                .filter_map(|task| task.id().cloned())
                .collect(),
        };
        Ok(found.into_iter().filter(|id| own.contains(id)).collect())
    }

    /// The collection's ready tasks, where the store works them out.
    #[must_use]
    pub fn ready_tasks(&self) -> Option<Result<Vec<TaskId>>> {
        let ready = self.store().ready_tasks()?;
        Some(ready.and_then(|ids| {
            let own: HashSet<TaskId> = self
                .tasks_with_ids(&ids)?
                .into_iter()
                .filter_map(|task| task.id().cloned())
                .collect();
            Ok(ids.into_iter().filter(|id| own.contains(id)).collect())
        }))
    }

    /// A page of the collection's task IDs, where the store pages them.
    #[must_use]
    pub fn task_page(&self, query: &TaskPageQuery) -> Option<Result<TaskIdPage>> {
        self.store().task_page(&TaskPageQuery {
            collection: self.collection(),
            ..query.clone()
        })
    }

    /// Each sprint's tasks by status kind, where the store counts them: none for a collection without sprints.
    #[must_use]
    pub fn sprint_counts(&self) -> Option<Result<BTreeMap<SprintId, KindCounts>>> {
        if !self.collection().policy().has(Feature::Sprints) {
            return None;
        }
        self.store().sprint_counts()
    }

    /// The clashes on the collection's tasks.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn clashes(&self) -> Result<Vec<FieldClash>> {
        let mut own = Vec::new();
        for clash in self.store().clashes()? {
            if self.holds(&clash.task)? {
                own.push(clash);
            }
        }
        Ok(own)
    }

    /// Task `id`'s revisions, newest first, where the store keeps them; not found for a task of another collection.
    #[must_use]
    pub fn task_history(&self, id: &TaskId, limit: NonZeroU32) -> Option<Result<TaskRevisions>> {
        let history = self.store().task_history(id, limit)?;
        Some(match self.holds(id) {
            Ok(true) => history,
            Ok(false) => Err(Error::NotFound(format!("no task {id}"))),
            Err(e) => Err(e),
        })
    }

    /// The collection's tasks in the working copy at `folder`, as its task data there holds them.
    #[must_use]
    pub fn copy_tasks(&self, folder: &str) -> Vec<Task> {
        self.own(self.store().copy_tasks(folder))
    }

    /// The collection's archived tasks.
    ///
    /// # Errors
    /// When the archive can't be read.
    pub fn archived_tasks(&self) -> Result<Vec<Task>> {
        self.tasks(&Query::new().in_places(&[atm_db::TaskPlace::Archive]))
    }

    /// The collection's archived task `id`, its latest.
    ///
    /// # Errors
    /// When the archive can't be read.
    pub fn archived_task(&self, id: &TaskId) -> Result<Option<Task>> {
        Ok(self
            .store()
            .get_archived_task(id)?
            .filter(|task| task.collection() == self.collection())
            .cloned())
    }
}

#[cfg(test)]
mod tests;
