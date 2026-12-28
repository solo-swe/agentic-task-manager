use atm_common::{Project, ProjectRecord, Release, Result, Sprint};

use super::settings_changed;
use crate::settings_entry::{SettingsEntry, find};

/// The project's own settings changed (its vocabularies, the next task number): their value before, which the store
/// checks they still hold, and after.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectUpdate {
    pub before: Project,
    pub after: Project,
}

/// What a change does to one sprint or release: one made; one changed from the value it read (renamed too, in its
/// place); one taken away from the value it read.
#[derive(Debug, Clone, PartialEq)]
pub enum EntryChange<T> {
    Created(T),
    Updated { before: T, after: T },
    Deleted(T),
}

impl<T: SettingsEntry> EntryChange<T> {
    fn names(&self) -> &T::Id {
        match self {
            Self::Created(entry) | Self::Deleted(entry) | Self::Updated { before: entry, .. } => {
                entry.entry_id()
            }
        }
    }

    fn leaves(&self) -> &T::Id {
        match self {
            Self::Created(entry) | Self::Deleted(entry) | Self::Updated { after: entry, .. } => {
                entry.entry_id()
            }
        }
    }

    fn then(self, later: Self) -> Option<Self> {
        match (self, later) {
            (Self::Created(_), Self::Deleted(_)) => None,
            (Self::Created(_), Self::Created(entry) | Self::Updated { after: entry, .. }) => {
                Some(Self::Created(entry))
            }
            (Self::Updated { before, .. } | Self::Deleted(before), Self::Deleted(_)) => {
                Some(Self::Deleted(before))
            }
            (
                Self::Updated { before, .. } | Self::Deleted(before),
                Self::Created(after) | Self::Updated { after, .. },
            ) => (before != after).then_some(Self::Updated { before, after }),
        }
    }
}

/// What a change does to the project's settings, record by record: the project's own, and each sprint and release.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SettingsChanges {
    pub project: Option<ProjectUpdate>,
    pub sprints: Vec<EntryChange<Sprint>>,
    pub releases: Vec<EntryChange<Release>>,
}

fn read_as_after<T: SettingsEntry>(before: &T, after: &T) -> T {
    let mut before = before.clone();
    if let Some(version) = after.version() {
        before.set_version(Some(version.clone()));
    }
    before
}

fn entry_changes<T: SettingsEntry>(before: &[T], after: &[T]) -> Vec<EntryChange<T>> {
    let gone = |at: usize| {
        before
            .get(at)
            .filter(|b| find(after, b.entry_id()).is_none())
    };
    let mut changes = Vec::new();
    for (at, entry) in after.iter().enumerate() {
        match find(before, entry.entry_id()) {
            Some(held) if held != entry => changes.push(EntryChange::Updated {
                before: read_as_after(held, entry),
                after: entry.clone(),
            }),
            Some(_) => {}
            None => changes.push(match gone(at) {
                Some(renamed) => EntryChange::Updated {
                    before: read_as_after(renamed, entry),
                    after: entry.clone(),
                },
                None => EntryChange::Created(entry.clone()),
            }),
        }
    }
    for (at, held) in before.iter().enumerate() {
        let renamed = after
            .get(at)
            .is_some_and(|a| find(before, a.entry_id()).is_none());
        if find(after, held.entry_id()).is_none() && !renamed {
            changes.push(EntryChange::Deleted(held.clone()));
        }
    }
    changes
}

fn put<T: SettingsEntry>(changes: &mut Vec<EntryChange<T>>, change: EntryChange<T>) {
    let Some(at) = changes.iter().position(|c| c.leaves() == change.names()) else {
        changes.push(change);
        return;
    };
    if let Some(both) = changes.remove(at).then(change) {
        changes.insert(at, both);
    }
}

fn applied<T: SettingsEntry>(mut held: Vec<T>, changes: &[EntryChange<T>]) -> Result<Vec<T>> {
    for change in changes {
        match change {
            EntryChange::Created(entry) => {
                if find(&held, entry.entry_id()).is_some() {
                    return Err(settings_changed());
                }
                let at = T::place_for(&held, entry);
                held.insert(at, entry.clone());
            }
            EntryChange::Updated { before, after } => {
                let at = held
                    .iter()
                    .position(|e| e == before)
                    .ok_or_else(settings_changed)?;
                if after.entry_id() != before.entry_id() && find(&held, after.entry_id()).is_some()
                {
                    return Err(settings_changed());
                }
                held[at] = after.clone();
            }
            EntryChange::Deleted(before) => {
                let at = held
                    .iter()
                    .position(|e| e == before)
                    .ok_or_else(settings_changed)?;
                held.remove(at);
            }
        }
    }
    Ok(held)
}

impl SettingsChanges {
    /// What makes the settings of `after` of those of `before`, each a record whose tasks are left aside. A record's
    /// before names the version its after was read at, when it has one: the write is checked against what was read.
    #[must_use]
    pub fn of(before: &ProjectRecord, after: &ProjectRecord) -> Self {
        Self {
            project: (before.info() != after.info()).then(|| {
                let mut read = before.info().clone();
                if let Some(version) = after.info().version() {
                    read.set_version(Some(version.clone()));
                }
                ProjectUpdate {
                    before: read,
                    after: after.info().clone(),
                }
            }),
            sprints: entry_changes(&Sprint::held(before), &Sprint::held(after)),
            releases: entry_changes(&Release::held(before), &Release::held(after)),
        }
    }

    /// These changes, then `later`: each record's first before and last after, none that changes nothing.
    pub fn then(&mut self, later: Self) {
        if let Some(update) = later.project {
            let before = self
                .project
                .take()
                .map_or(update.before, |earlier| earlier.before);
            self.project = (before != update.after).then_some(ProjectUpdate {
                before,
                after: update.after,
            });
        }
        for change in later.sprints {
            put(&mut self.sprints, change);
        }
        for change in later.releases {
            put(&mut self.releases, change);
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.project.is_none() && self.sprints.is_empty() && self.releases.is_empty()
    }

    /// Apply them to `record`'s settings, its tasks left as they are: nothing when one record doesn't hold the value
    /// its change read, or a new one's ID is taken.
    ///
    /// # Errors
    /// `Conflict` (another change came between the read and the write).
    pub fn apply_to(&self, record: &mut ProjectRecord) -> Result<()> {
        if let Some(update) = &self.project
            && record.info() != &update.before
        {
            return Err(settings_changed());
        }
        let sprints = applied(Sprint::held(record), &self.sprints)?;
        let releases = applied(Release::held(record), &self.releases)?;
        if let Some(update) = &self.project {
            record.set_info(update.after.clone());
        }
        if !self.sprints.is_empty() {
            Sprint::put(record, &sprints);
        }
        if !self.releases.is_empty() {
            Release::put(record, &releases);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
