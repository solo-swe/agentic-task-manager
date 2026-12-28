use std::fmt::Display;

use atm_common::{
    Error, ProjectRecord, RecordVersion, Release, ReleaseId, Result, Sprint, SprintId,
};

/// A record kept in a list beside the project's settings, in its order: a sprint or a release.
pub trait SettingsEntry: Clone + PartialEq + serde::Serialize {
    type Id: Clone + PartialEq + Display;

    /// What the record is, as a message names it.
    const NAME: &'static str;

    fn entry_id(&self) -> &Self::Id;

    /// Where among `held` a new `entry` goes.
    fn place_for(held: &[Self], entry: &Self) -> usize;

    /// The records of its kind `record` keeps, in their order.
    fn held(record: &ProjectRecord) -> Vec<Self>;

    /// `record`, keeping `entries` as the records of its kind.
    fn put(record: &mut ProjectRecord, entries: &[Self]);

    fn version(&self) -> Option<&RecordVersion>;

    fn set_version(&mut self, version: Option<RecordVersion>);
}

impl SettingsEntry for Sprint {
    type Id = SprintId;
    const NAME: &'static str = "sprint";

    fn entry_id(&self) -> &SprintId {
        self.id()
    }

    fn place_for(held: &[Self], entry: &Self) -> usize {
        atm_common::sprint::place_for(held, entry.manual_order())
    }

    fn held(record: &ProjectRecord) -> Vec<Self> {
        record.sprint_entries().cloned().collect()
    }

    fn put(record: &mut ProjectRecord, entries: &[Self]) {
        record.set_sprints(entries);
    }

    fn version(&self) -> Option<&RecordVersion> {
        Sprint::version(self)
    }

    fn set_version(&mut self, version: Option<RecordVersion>) {
        Sprint::set_version(self, version);
    }
}

impl SettingsEntry for Release {
    type Id = ReleaseId;
    const NAME: &'static str = "release";

    fn entry_id(&self) -> &ReleaseId {
        self.id()
    }

    fn place_for(held: &[Self], _entry: &Self) -> usize {
        held.len()
    }

    fn held(record: &ProjectRecord) -> Vec<Self> {
        record.release_entries().cloned().collect()
    }

    fn put(record: &mut ProjectRecord, entries: &[Self]) {
        record.set_releases(entries);
    }

    fn version(&self) -> Option<&RecordVersion> {
        Release::version(self)
    }

    fn set_version(&mut self, version: Option<RecordVersion>) {
        Release::set_version(self, version);
    }
}

pub fn find<'a, T: SettingsEntry>(held: &'a [T], id: &T::Id) -> Option<&'a T> {
    held.iter().find(|entry| entry.entry_id() == id)
}

/// `held` with `entry` added last; refused when one with its ID is kept.
///
/// # Errors
/// A conflict when the ID is kept already.
pub fn with_created<T: SettingsEntry>(mut held: Vec<T>, entry: &T) -> Result<Vec<T>> {
    if find(&held, entry.entry_id()).is_some() {
        return Err(Error::Conflict(format!(
            "a {} {} is kept already",
            T::NAME,
            entry.entry_id()
        )));
    }
    held.push(entry.clone());
    Ok(held)
}

/// `held` with `entry` in place of the one with its ID.
///
/// # Errors
/// Not found when none has its ID.
pub fn with_updated<T: SettingsEntry>(mut held: Vec<T>, entry: &T) -> Result<Vec<T>> {
    let kept = held
        .iter_mut()
        .find(|e| e.entry_id() == entry.entry_id())
        .ok_or_else(|| not_found::<T>(entry.entry_id()))?;
    *kept = entry.clone();
    Ok(held)
}

/// `held` without the one `id` names.
///
/// # Errors
/// Not found when none has that ID.
pub fn without<T: SettingsEntry>(mut held: Vec<T>, id: &T::Id) -> Result<Vec<T>> {
    let before = held.len();
    held.retain(|entry| entry.entry_id() != id);
    if held.len() == before {
        return Err(not_found::<T>(id));
    }
    Ok(held)
}

/// The record `id` names, as it was written.
///
/// # Errors
/// When it wasn't kept.
pub fn written<T: SettingsEntry>(held: &[T], id: &T::Id) -> Result<T> {
    find(held, id)
        .cloned()
        .ok_or_else(|| Error::failed(format!("the {} {id} wasn't kept", T::NAME)))
}

fn not_found<T: SettingsEntry>(id: &T::Id) -> Error {
    Error::NotFound(format!("no {} {id}", T::NAME))
}

#[cfg(test)]
mod tests;
