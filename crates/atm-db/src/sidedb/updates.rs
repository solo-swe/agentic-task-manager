use std::collections::HashSet;

use atm_common::timings::phase;
use atm_common::{Collection, ProjectRecord, Result, Source, Task, TaskReference, Vocabulary};
use sidedb::{Database, Items, LoroSqliteDatabase, Query, Scalar};

use super::record::{ProjectItems, RecordContext, decode_item, link_lines};
use super::{failed, schema, write_lines};
use crate::change_set::{
    ChangeSet, SettingsUpdate, TaskRemoval, TaskUpdate, changed_since, gone_since, settings_changed,
};

pub(super) fn write(db: &LoroSqliteDatabase, changes: &ChangeSet) -> Result<()> {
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
                .filter(|s| s.before.collection() == collection),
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
    settings: Option<&'a SettingsUpdate>,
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

fn items_of(db: &LoroSqliteDatabase, query: &Query) -> Result<Vec<sidedb::Item>> {
    Ok(db.items().list(query).map_err(|e| failed(&e))?.entries)
}

fn tasks_with(db: &LoroSqliteDatabase, ids: Vec<String>) -> Result<Vec<sidedb::Item>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    items_of(
        db,
        &Query::kind(schema::TASK).is_in("id", ids.into_iter().map(Scalar::from)),
    )
}

fn read_part(
    db: &LoroSqliteDatabase,
    collection: Collection,
    asked: &CollectionChanges,
) -> Result<Part> {
    let updates = &asked.updates;
    let _reading = phase("sidedb changes: the items they name read");
    let (mut items, tasks_settings) = super::lazy::settings_items(db, collection)?;
    let ids = updates
        .iter()
        .filter_map(|u| u.id())
        .chain(asked.removals.iter().filter_map(|r| r.before.id()))
        .chain(asked.creations.iter().filter_map(|t| t.id()))
        .map(|id| id.as_str().to_owned())
        .collect();
    let named = match asked.settings {
        Some(settings) if derived_fields_move(settings)? => {
            items_of(db, &Query::kind(schema::TASK))?
        }
        _ => tasks_with(db, ids)?,
    };
    for item in named {
        let (of, decoded) = decode_item(&item);
        if of == collection {
            items.put(item.id(), decoded);
        }
    }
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
        if stored.with_tasks(Vec::new()) != settings.before {
            return Err(settings_changed());
        }
        after = settings.after.with_tasks(after.tasks().to_vec());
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
    for item in tasks_with(db, linked(&after))? {
        let (_, decoded) = decode_item(&item);
        others.put(item.id(), decoded);
    }
    Ok(Part {
        items,
        stored,
        after,
        others,
    })
}

fn derived_fields_move(settings: &SettingsUpdate) -> Result<bool> {
    let before = Vocabulary::of_record(&settings.before)?;
    let after = Vocabulary::of_record(&settings.after)?;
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
    fn write(&self, db: &LoroSqliteDatabase) -> Result<()> {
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
            write_lines(db, &link_lines(&plan.later_links, &names))?;
        }
        Ok(())
    }
}
