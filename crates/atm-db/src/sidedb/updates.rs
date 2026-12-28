use std::collections::HashSet;

use atm_common::timings::phase;
use atm_common::{
    Collection, ProjectRecord, RecordVersion, Result, Source, Task, TaskReference, Vocabulary,
};
use sidedb::{Database, Query};

use super::record::{ProjectItems, ReaderRecord, RecordContext, RecordValue, decode_item};
use super::{failed, schema, write_lines, write_links};
use crate::change_set::{
    ChangeSet, EntryChange, SettingsChanges, TaskRemoval, TaskUpdate, changed_since, gone_since,
};
use crate::settings_entry::SettingsEntry;

pub(super) fn write(db: &Database, changes: &ChangeSet) -> Result<()> {
    let mut parts = Vec::new();
    for collection in Collection::ALL {
        let asked = CollectionChanges {
            updates: changes
                .updates()
                .iter()
                .filter(|u| u.before.collection() == collection)
                .collect(),
            removals: changes
                .removals()
                .iter()
                .filter(|r| r.before.collection() == collection)
                .collect(),
            creations: changes
                .creations()
                .iter()
                .filter(|t| t.collection() == collection)
                .collect(),
            settings: changes
                .settings()
                .filter(|_| collection == Collection::Tasks),
        };
        if !asked.updates.is_empty()
            || !asked.removals.is_empty()
            || !asked.creations.is_empty()
            || asked.settings.is_some()
        {
            parts.push(read_part(db, collection, &asked)?);
        }
    }
    for part in &parts {
        part.write(db)?;
    }
    Ok(())
}

struct CollectionChanges<'a> {
    updates: Vec<&'a TaskUpdate>,
    removals: Vec<&'a TaskRemoval>,
    creations: Vec<&'a Task>,
    settings: Option<&'a SettingsChanges>,
}

struct Part {
    items: ProjectItems,
    stored: ProjectRecord,
    after: ProjectRecord,
    others: ProjectItems,
}

fn as_stored(task: &Task) -> Task {
    let mut task = task.clone();
    task.set_collection(Collection::Tasks);
    task
}

fn items_of(db: &Database, query: &Query) -> Result<Vec<sidedb::Item>> {
    Ok(db.items().list(query).map_err(|e| failed(&e))?.entries)
}

fn read_part(db: &Database, collection: Collection, asked: &CollectionChanges) -> Result<Part> {
    let updates = &asked.updates;
    let _reading = phase("sidedb changes: the items they name read");
    let (mut items, tasks_settings) = super::lazy::settings_items(db, collection)?;
    let ids: Vec<&str> = updates
        .iter()
        .filter_map(|u| u.id())
        .chain(asked.removals.iter().filter_map(|r| r.before.id()))
        .chain(asked.creations.iter().filter_map(|t| t.id()))
        .map(atm_common::TaskId::as_str)
        .collect();
    let held_settings =
        super::lazy::settings_of(&items, &tasks_settings, collection, items.record());
    let named = match asked.settings {
        Some(settings) if derived_fields_move(&held_settings, settings)? => {
            items_of(db, &Query::kind(schema::TASK))?
        }
        _ => super::lazy::stored_tasks_with_ids(db, &ids)?,
    };
    for item in named {
        let (of, decoded) = decode_item(&item);
        if of == collection {
            items.put(item.id(), item.version().clone(), decoded);
        }
    }
    let read_tasks: Vec<Task> = updates.iter().map(|u| as_stored(&u.before)).collect();
    items.read_as(
        read_tasks
            .iter()
            .zip(updates)
            .map(|(before, update)| ReaderRecord {
                value: RecordValue::Task(before),
                version: update.after.version(),
            })
            .chain(asked.settings.into_iter().flat_map(settings_read)),
    )?;
    let stored = super::lazy::settings_of(&items, &tasks_settings, collection, items.record());
    let mut after = stored.clone();
    for task in &asked.creations {
        if let Some(id) = task.id().filter(|id| stored.task(id).is_some()) {
            return Err(atm_common::Error::Conflict(format!(
                "{id} was made while this command ran: run it again"
            )));
        }
    }
    if let Some(settings) = asked.settings {
        settings.apply_to(&mut after)?;
    }
    for update in updates {
        let before = as_stored(&update.before);
        let held = update.id().and_then(|id| stored.task(id));
        if held != Some(&before) {
            return Err(changed_since(update));
        }
        if let Some(task) = after.tasks_mut().iter_mut().find(|t| t.id() == update.id()) {
            *task = as_stored(&update.after);
            first_beat(task);
        }
    }
    for removal in &asked.removals {
        let id = removal.before.id();
        if id.and_then(|id| stored.task(id)) != Some(&as_stored(&removal.before)) {
            return Err(gone_since(removal));
        }
        after.tasks_mut().retain(|t| t.id() != id);
    }
    after
        .tasks_mut()
        .extend(asked.creations.iter().map(|t| as_stored(t)));
    let mut others = ProjectItems::default();
    let linked_ids = linked(&after);
    let linked_ids: Vec<&str> = linked_ids.iter().map(String::as_str).collect();
    for stored in super::lazy::stored_tasks_with_ids(db, &linked_ids)? {
        let (_, decoded) = decode_item(&stored);
        others.put(stored.id(), stored.version().clone(), decoded);
    }
    Ok(Part {
        items,
        stored,
        after,
        others,
    })
}

fn updated<T: SettingsEntry>(change: &EntryChange<T>) -> Option<(&T, Option<&RecordVersion>)> {
    match change {
        EntryChange::Updated { before, after } => Some((before, after.version())),
        _ => None,
    }
}

fn settings_read(settings: &SettingsChanges) -> impl Iterator<Item = ReaderRecord<'_>> {
    let project = settings.project.iter().map(|update| ReaderRecord {
        value: RecordValue::Project(&update.before),
        version: update.after.version(),
    });
    let sprints = settings
        .sprints
        .iter()
        .filter_map(updated)
        .map(|(before, version)| ReaderRecord {
            value: RecordValue::Sprint(before),
            version,
        });
    let releases = settings
        .releases
        .iter()
        .filter_map(updated)
        .map(|(before, version)| ReaderRecord {
            value: RecordValue::Release(before),
            version,
        });
    project.chain(sprints).chain(releases)
}

fn derived_fields_move(held: &ProjectRecord, settings: &SettingsChanges) -> Result<bool> {
    let mut changed = held.with_tasks(Vec::new());
    settings.apply_to(&mut changed)?;
    let before = Vocabulary::of_record(held)?;
    let after = Vocabulary::of_record(&changed)?;
    let ranks = |v: &Vocabulary| {
        let order: Vec<_> = v.priorities.iter().map(|p| p.id.clone()).collect();
        (order, v.default_priority.clone())
    };
    let kinds =
        |v: &Vocabulary| -> Vec<_> { v.statuses.iter().map(|s| (s.id.clone(), s.kind)).collect() };
    Ok(ranks(&before) != ranks(&after) || kinds(&before) != kinds(&after))
}

fn first_beat(task: &mut Task) {
    if task.heartbeat().is_none()
        && let Some(since) = task.worker().map(atm_common::task::Assignment::since)
    {
        task.beat(atm_common::task::Heartbeat::new(
            since,
            atm_common::task::HeartbeatSource::Command,
        ));
    }
}

fn linked(record: &ProjectRecord) -> Vec<String> {
    let mut known: HashSet<&str> = record
        .tasks()
        .iter()
        .filter_map(|t| t.id().map(atm_common::TaskId::as_str))
        .collect();
    let mut ids = Vec::new();
    for task in record.tasks() {
        let named = task
            .dependencies()
            .chain(task.sources().filter_map(|source| match source {
                Source::Task(reference) => Some(reference),
                Source::Item(_) => None,
            }))
            .filter_map(|reference| match reference {
                TaskReference::Task(id) => Some(id),
                TaskReference::Foreign(_) => None,
            });
        for id in named {
            if known.insert(id.as_str()) {
                ids.push(id.as_str().to_owned());
            }
        }
    }
    ids
}

impl Part {
    fn write(&self, db: &Database) -> Result<()> {
        let stored_vocabulary = Vocabulary::of_record(&self.stored)?;
        let after_vocabulary = Vocabulary::of_record(&self.after)?;
        let plan = {
            let _t = phase("sidedb changes: planned");
            self.items.plan(
                RecordContext {
                    record: &self.stored,
                    vocabulary: &stored_vocabulary,
                },
                RecordContext {
                    record: &self.after,
                    vocabulary: &after_vocabulary,
                },
                &self.others.names(),
            )?
        };
        let _t = phase("sidedb changes: imported");
        let ids = write_lines(db, &plan.lines)?;
        if !plan.later_links.is_empty() {
            let mut names = self.items.names();
            names.extend(self.others.names());
            names.extend(
                plan.created
                    .iter()
                    .filter_map(|(line, name)| Some((name.clone(), *ids.get(*line)?))),
            );
            write_links(db, &plan.later_links, &names)?;
        }
        Ok(())
    }
}
