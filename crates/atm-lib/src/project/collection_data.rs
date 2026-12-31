use std::num::NonZeroU32;
use std::sync::Mutex;

use atm_common::ProjectConfig;
use atm_common::clash::FieldClash;
use atm_common::revision_history::TaskRevisions;
use atm_common::search::SearchText;
use atm_common::{
    Collection, Error, ProjectRecord, Release, Result, Sprint, Task, TaskId, TaskReference,
    Vocabulary,
};
use atm_db::{
    Dao, HeldValue, Query, Store, StoreView, TaskIdPage, TaskPageQuery, TaskStore, task_reads,
};

#[derive(Debug, Default)]
pub(crate) struct VocabularyCache(Mutex<Vec<(Collection, Vocabulary)>>);

impl VocabularyCache {
    fn get_or_read(
        &self,
        collection: Collection,
        read: impl FnOnce() -> Result<Vocabulary>,
    ) -> Result<Vocabulary> {
        let kept = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .find(|(c, _)| *c == collection)
            .map(|(_, vocabulary)| vocabulary.clone());
        if let Some(vocabulary) = kept {
            return Ok(vocabulary);
        }
        let vocabulary = read()?;
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((collection, vocabulary.clone()));
        Ok(vocabulary)
    }

    pub(crate) fn clear(&mut self) {
        self.0
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }
}

/// A project's data on one collection (ADR-020): its tasks or its inbox's items, with the settings and vocabulary that
/// collection has. Every read keeps to the collection.
#[derive(Clone, Copy)]
pub struct CollectionData<'a> {
    view: StoreView<'a>,
    config: &'a ProjectConfig,
    vocabularies: &'a VocabularyCache,
}

impl<'a> CollectionData<'a> {
    #[must_use]
    pub(crate) fn new(
        store: &'a TaskStore,
        collection: Collection,
        config: &'a ProjectConfig,
        vocabularies: &'a VocabularyCache,
    ) -> Self {
        Self {
            view: StoreView::new(store, collection),
            config,
            vocabularies,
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
        self.vocabularies.get_or_read(self.collection(), || {
            Vocabulary::of_record(&self.working_record(&self.project_settings()?, Vec::new())?)
        })
    }

    /// The collection's working task `id`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn task(&self, id: &TaskId) -> Result<Option<Task>> {
        Ok(self
            .tasks_with_ids(std::slice::from_ref(id))?
            .into_iter()
            .next())
    }

    /// The collection's working tasks of `ids`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_with_ids(&self, ids: &[TaskId]) -> Result<Vec<Task>> {
        task_reads::tasks_with_ids(&self.view.task_dao()?, ids)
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

    /// The working tasks `tasks` reach through their dependencies, and those reach, and so on: what a dependency cycle
    /// through them is looked for in. `tasks` themselves aren't among them.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn dependency_closure(&self, tasks: &[Task]) -> Result<Vec<Task>> {
        let mut seen: std::collections::HashSet<TaskId> =
            tasks.iter().filter_map(Task::id).cloned().collect();
        let unseen = |from: &[Task], seen: &mut std::collections::HashSet<TaskId>| -> Vec<TaskId> {
            from.iter()
                .flat_map(Task::dependencies)
                .filter_map(TaskReference::task)
                .filter(|id| seen.insert((*id).clone()))
                .cloned()
                .collect()
        };
        let mut reached = Vec::new();
        let mut wanted = unseen(tasks, &mut seen);
        while !wanted.is_empty() {
            let found = self.tasks_with_ids(&wanted)?;
            wanted = unseen(&found, &mut seen);
            reached.extend(found);
        }
        Ok(reached)
    }

    /// The collection's working tasks that name any of `ids` (as a dependency, a related task, …).
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_naming(&self, ids: &[TaskId]) -> Result<Vec<Task>> {
        task_reads::tasks_naming(&self.view.task_dao()?, ids)
    }

    /// The collection's working tasks numbered `number`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_numbered(&self, number: u64) -> Result<Vec<Task>> {
        task_reads::tasks_numbered(&self.view.task_dao()?, number)
    }

    /// The collection's working tasks holding `value`.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn tasks_holding(&self, value: &HeldValue) -> Result<Vec<Task>> {
        task_reads::tasks_holding(&self.view.task_dao()?, value)
    }

    /// The collection's working task with the highest number, when one has a number.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn highest_numbered(&self) -> Result<Option<Task>> {
        task_reads::highest_numbered(&self.view.task_dao()?, self.collection())
    }

    /// The collection's working tasks matching `text`, best first.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn search(&self, text: &SearchText) -> Result<Vec<TaskId>> {
        let _searching = atm_common::timings::phase("search: the task DAO");
        Ok(self
            .view
            .task_dao()?
            .list(&Query::new().matching(text.clone()), None)?
            .entries
            .into_iter()
            .filter_map(|task| task.id().cloned())
            .collect())
    }

    /// A page of the collection's task IDs from its task DAO's lists and counts: none when the store can't answer it
    /// exactly ([`atm_db::task_page`]).
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn task_page(&self, query: &TaskPageQuery) -> Result<Option<TaskIdPage>> {
        atm_db::task_page(
            &self.view.task_dao()?,
            &self.vocabulary()?,
            &TaskPageQuery {
                collection: self.collection(),
                ..query.clone()
            },
        )
    }

    /// The clashes on the collection's tasks.
    ///
    /// # Errors
    /// When the task data can't be read.
    pub fn clashes(&self) -> Result<Vec<FieldClash>> {
        let mut own = Vec::new();
        for clash in self.store().replica().clashes()? {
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

    /// The collection's tasks in the working copy at `folder`, as its task data there holds them; None where the store
    /// keeps one task list for every working copy.
    #[must_use]
    pub fn copy_tasks(&self, folder: &str) -> Option<Vec<Task>> {
        let tasks = self.view.task_store().working_copy_tasks(folder)?;
        Some(self.own(tasks))
    }

    /// The collection's archived tasks.
    ///
    /// # Errors
    /// When the archive can't be read.
    pub fn archived_tasks(&self) -> Result<Vec<Task>> {
        task_reads::archived(&self.view.task_dao()?)
    }

    /// The collection's archived task `id`, its latest.
    ///
    /// # Errors
    /// When the archive can't be read.
    pub fn archived_task(&self, id: &TaskId) -> Result<Option<Task>> {
        task_reads::archived_task(&self.view.task_dao()?, id)
    }
}

#[cfg(test)]
mod tests;
