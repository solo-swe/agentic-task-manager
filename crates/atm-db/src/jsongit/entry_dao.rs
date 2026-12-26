use std::marker::PhantomData;

use atm_common::task_page::ListCount;
use atm_common::{ProjectRecord, Result};

use super::JsonGitStore;
use super::paths::Paths;
use crate::change_set::ChangeSet;
use crate::interface::{Dao, Store};
use crate::listing::{entry_value, page_of};
use crate::record_query::{Page, Query};
use crate::settings_entry::{self, SettingsEntry};

pub struct JsonGitEntryDao<T> {
    store: JsonGitStore,
    entry: PhantomData<T>,
}

impl<T: SettingsEntry> JsonGitEntryDao<T> {
    #[must_use]
    pub fn new(paths: Paths) -> Self {
        Self {
            store: JsonGitStore::new(paths),
            entry: PhantomData,
        }
    }

    fn settings(&self) -> Result<ProjectRecord> {
        Ok(self.store.loaded()?.record.with_tasks(Vec::new()))
    }

    fn held(&self) -> Result<Vec<T>> {
        if !self.store.exists() {
            return Ok(Vec::new());
        }
        Ok(T::held(&self.settings()?))
    }

    fn keep(&mut self, entries: &[T]) -> Result<()> {
        let held = self.settings()?;
        let mut after = held.clone();
        T::put(&mut after, entries);
        let mut changes = ChangeSet::default();
        changes.change_settings(held, after);
        self.store.write_change_set(changes)
    }

    fn written(&mut self, entries: &[T], id: &T::Id) -> Result<T> {
        self.keep(entries)?;
        settings_entry::written(&self.held()?, id)
    }
}

impl<T: SettingsEntry> Dao<T> for JsonGitEntryDao<T> {
    type Id = T::Id;
    type Position = ListCount;

    fn create(&mut self, record: &T) -> Result<T> {
        let entries = settings_entry::with_created(self.held()?, record)?;
        self.written(&entries, record.entry_id())
    }

    fn read(&self, id: &T::Id) -> Result<Option<T>> {
        Ok(settings_entry::find(&self.held()?, id).cloned())
    }

    fn update(&mut self, record: &T) -> Result<T> {
        let entries = settings_entry::with_updated(self.held()?, record)?;
        self.written(&entries, record.entry_id())
    }

    fn delete(&mut self, id: &T::Id) -> Result<()> {
        let entries = settings_entry::without(self.held()?, id)?;
        self.keep(&entries)
    }

    fn list(&self, query: &Query, after: Option<&ListCount>) -> Result<Page<T, ListCount>> {
        Ok(page_of(&self.held()?, entry_value, query, after))
    }
}
