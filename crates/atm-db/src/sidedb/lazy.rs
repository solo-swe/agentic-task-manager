//! What the sidedb store reads without its whole item snapshot (ATM-1254): the record's small items alone, tasks by
//! their indexed IDs, and the tasks naming one by the fields the page lens indexes by their elements. Each task is
//! decoded as the snapshot decodes it, and marked with its collection as the store's one record marks it (ADR-020).

use atm_common::{Collection, ProjectRecord, Result, Task, TaskId};
use sidedb::{Database, Items, LoroSqliteDatabase, Query, Scalar};

use super::record::{ProjectItem, ProjectItems, decode_item};
use super::{failed, schema};

/// Every item `query` matches, every page of them.
fn items_of(db: &LoroSqliteDatabase, query: &Query) -> Result<Vec<sidedb::Item>> {
    // No limit: the whole list on one page
    Ok(db.items().list(query).map_err(|e| failed(&e))?.entries)
}

/// The record the tasks collection's settings, statuses, sprints and releases make, without its tasks: as the
/// snapshot's record has them (the inbox's own settings are never the store's one record's).
pub(super) fn settings_record(db: &LoroSqliteDatabase) -> Result<ProjectRecord> {
    let mut items = ProjectItems::default();
    for kind in [
        schema::PROJECT,
        schema::STATUS,
        schema::SPRINT,
        schema::RELEASE,
    ] {
        for item in items_of(db, &Query::kind(kind))? {
            let (collection, decoded) = decode_item(&item);
            if collection == Collection::Tasks {
                items.put(item.id(), decoded);
            }
        }
    }
    Ok(items.record())
}

/// The tasks `found` holds, in its order, each marked with its collection.
fn tasks_of(found: &[sidedb::Item]) -> Vec<Task> {
    found
        .iter()
        .filter_map(|item| match decode_item(item) {
            (collection, Some(ProjectItem::Task(held))) => {
                let mut task = held.task;
                if collection != Collection::Tasks {
                    task.set_collection(collection);
                }
                Some(task)
            }
            _ => None,
        })
        .collect()
}

/// The tasks with these IDs, of either collection, in the order they were created.
pub(super) fn read_tasks(db: &LoroSqliteDatabase, ids: &[TaskId]) -> Result<Vec<Task>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let query =
        Query::kind(schema::TASK).is_in("id", ids.iter().map(|id| Scalar::from(id.as_str())));
    Ok(tasks_of(&items_of(db, &query)?))
}

/// The tasks of either collection naming task `id` in one of [`schema::NAMING_FIELDS`], each once, in the order they were
/// created.
pub(super) fn tasks_naming(db: &LoroSqliteDatabase, id: &TaskId) -> Result<Vec<Task>> {
    let mut found: Vec<sidedb::Item> = Vec::new();
    for field in schema::NAMING_FIELDS {
        for item in items_of(db, &Query::kind(schema::TASK).eq(field, id.as_str()))? {
            if !found.iter().any(|f| f.id() == item.id()) {
                found.push(item);
            }
        }
    }
    found.sort_by_key(sidedb::Item::id);
    Ok(tasks_of(&found))
}
