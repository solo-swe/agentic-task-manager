use std::marker::PhantomData;

use atm_common::task_page::ListCount;
use atm_common::{ChangeCursor, Collection, Release, Result, Sprint};
use sidedb::Database;

use super::changes::changes_of;
use super::record::{ProjectItem, decode_item};
use super::{failed, lazy, schema, updates};
use crate::change_set::ChangeSet;
use crate::interface::Dao;
use crate::listing::{count_of, entry_value, page_of};
use crate::record_query::{ChangeBatch, Field, FieldCounts, Page, Query};
use crate::settings_entry::{self, SettingsEntry};

pub trait StoredEntry: SettingsEntry {
    const KIND: &'static str;

    fn of_item(item: ProjectItem) -> Option<(i64, Self)>;
}

impl StoredEntry for Sprint {
    const KIND: &'static str = schema::SPRINT;

    fn of_item(item: ProjectItem) -> Option<(i64, Self)> {
        match item {
            ProjectItem::Sprint(held) => Some((held.place, held.entry)),
            _ => None,
        }
    }
}

impl StoredEntry for Release {
    const KIND: &'static str = schema::RELEASE;

    fn of_item(item: ProjectItem) -> Option<(i64, Self)> {
        match item {
            ProjectItem::Release(held) => Some((held.place, held.entry)),
            _ => None,
        }
    }
}

pub struct SidedbEntryDao<'a, T> {
    db: &'a Database,
    entry: PhantomData<T>,
}

impl<'a, T: StoredEntry> SidedbEntryDao<'a, T> {
    #[must_use]
    pub fn new(db: &'a Database) -> Self {
        Self {
            db,
            entry: PhantomData,
        }
    }

    fn held(&self) -> Result<Vec<T>> {
        let items = self
            .db
            .items()
            .list(&sidedb::Query::kind(T::KIND))
            .map_err(|e| failed(&e))?
            .entries;
        let mut placed: Vec<(i64, T)> = items
            .iter()
            .filter_map(|item| match decode_item(item) {
                (Collection::Tasks, Some(decoded)) => T::of_item(decoded),
                _ => None,
            })
            .collect();
        placed.sort_by_key(|(place, _)| *place);
        Ok(placed.into_iter().map(|(_, entry)| entry).collect())
    }

    fn keep(&self, entries: &[T]) -> Result<()> {
        let held = lazy::settings_record(self.db)?;
        let mut after = held.clone();
        T::put(&mut after, entries);
        let mut changes = ChangeSet::default();
        changes.change_settings(&held, &after);
        updates::write(self.db, &changes)
    }

    fn written(&self, entries: &[T], id: &T::Id) -> Result<T> {
        self.keep(entries)?;
        settings_entry::written(&self.held()?, id)
    }
}

impl<T: StoredEntry> Dao<T> for SidedbEntryDao<'_, T> {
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

    fn count(&self, query: &Query, by: Option<Field>) -> Result<FieldCounts> {
        Ok(count_of(&self.held()?, entry_value, query, by))
    }

    fn changes(&self, since: &ChangeCursor) -> Result<ChangeBatch<T, T::Id>> {
        changes_of(
            self.db,
            &[T::KIND],
            since,
            |item| match decode_item(item) {
                (Collection::Tasks, Some(decoded)) => T::of_item(decoded).map(|(_, entry)| entry),
                _ => None,
            },
            |entry| Some(entry.entry_id().clone()),
        )
    }
}
