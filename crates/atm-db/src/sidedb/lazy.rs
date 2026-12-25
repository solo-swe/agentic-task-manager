use atm_common::{Collection, ProjectRecord, Result, Task, TaskId};
use sidedb::{Database, Items, LoroSqliteDatabase, Query, Scalar};

use super::record::{ProjectItem, ProjectItems, decode_item};
use super::{failed, schema};

fn items_of(db: &LoroSqliteDatabase, query: &Query) -> Result<Vec<sidedb::Item>> {
    Ok(db.items().list(query).map_err(|e| failed(&e))?.entries)
}

pub(super) fn settings_record(db: &LoroSqliteDatabase) -> Result<ProjectRecord> {
    Ok(settings_items(db, Collection::Tasks)?.0.record())
}

pub(super) fn settings_items(
    db: &LoroSqliteDatabase,
    collection: Collection,
) -> Result<(ProjectItems, ProjectItems)> {
    let mut items = ProjectItems::default();
    let mut tasks_settings = ProjectItems::default();
    for kind in [
        schema::PROJECT,
        schema::STATUS,
        schema::SPRINT,
        schema::RELEASE,
    ] {
        for item in items_of(db, &Query::kind(kind))? {
            let (of, decoded) = decode_item(&item);
            if of == collection {
                items.put(item.id(), decoded.clone());
            }
            if of == Collection::Tasks && kind == schema::PROJECT {
                tasks_settings.put(item.id(), decoded);
            }
        }
    }
    Ok((items, tasks_settings))
}

pub(super) fn settings_of(
    items: &ProjectItems,
    tasks_settings: &ProjectItems,
    collection: Collection,
    record: ProjectRecord,
) -> ProjectRecord {
    if collection == Collection::Tasks || items.settings().is_some() {
        return record;
    }
    let info = tasks_settings
        .settings()
        .cloned()
        .unwrap_or_default()
        .for_collection(collection);
    ProjectRecord::of(info, record.tasks().to_vec())
}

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

const IDS_PER_QUERY: usize = 500;

/// The task items with `ids`, asked of the store in batches.
pub(super) fn task_items_with(db: &LoroSqliteDatabase, ids: &[&str]) -> Result<Vec<sidedb::Item>> {
    let mut found = Vec::new();
    for batch in ids.chunks(IDS_PER_QUERY) {
        let query = Query::kind(schema::TASK).is_in("id", batch.iter().map(|id| Scalar::from(*id)));
        found.extend(items_of(db, &query)?);
    }
    Ok(found)
}

pub(super) fn read_tasks(db: &LoroSqliteDatabase, ids: &[TaskId]) -> Result<Vec<Task>> {
    let ids: Vec<&str> = ids.iter().map(TaskId::as_str).collect();
    Ok(tasks_of(&task_items_with(db, &ids)?))
}

pub(super) fn tasks_numbered(db: &LoroSqliteDatabase, number: u64) -> Result<Vec<Task>> {
    let Ok(number) = i64::try_from(number) else {
        return Ok(Vec::new());
    };
    let query = Query::kind(schema::TASK).eq(schema::NUMBER, number);
    Ok(tasks_of(&items_of(db, &query)?))
}

pub(super) fn tasks_holding(
    db: &LoroSqliteDatabase,
    value: &crate::HeldValue,
) -> Result<Vec<Task>> {
    use crate::HeldValue;
    let tasks = Query::kind(schema::TASK);
    let query = match value {
        HeldValue::Release(id) => tasks.eq("release", id.as_str()),
        HeldValue::Label(label) => tasks.eq("labels", label.as_str()),
        HeldValue::Component(id) => tasks.eq("components", id.as_str()),
        HeldValue::Status(id) => tasks.eq(schema::STATUS_ID, id.as_str()),
        HeldValue::Type(id) => tasks.eq("type", id.as_str()),
        HeldValue::Priority(id) => tasks.eq("priority", id.as_str()),
        HeldValue::MadeFrom(item) => tasks.eq(
            "from",
            atm_common::ItemId::numbered(item.number()).to_string(),
        ),
        HeldValue::Alias(alias) => {
            let mut spellings = vec![
                alias.as_str().to_owned(),
                alias.as_str().to_ascii_uppercase(),
                alias.as_str().to_ascii_lowercase(),
            ];
            spellings.sort();
            spellings.dedup();
            tasks.is_in(schema::ALIASES, spellings.into_iter().map(Scalar::from))
        }
    };
    let found = items_of(db, &query)?;
    Ok(tasks_of(&found)
        .into_iter()
        .filter(|task| value.held_by(task))
        .collect())
}

pub(super) fn highest_numbered(db: &LoroSqliteDatabase) -> Result<Vec<Task>> {
    let mut found = Vec::new();
    for collection in Collection::ALL {
        let query = super::page::of_collection(collection)
            .order(sidedb::Order::by(vec![sidedb::SortKey::descending(
                schema::NUMBER,
            )]))
            .limit(1);
        found.extend(items_of(db, &query)?);
    }
    Ok(tasks_of(&found))
}

pub(super) fn tasks_naming(db: &LoroSqliteDatabase, id: &TaskId) -> Result<Vec<Task>> {
    let mut found: Vec<sidedb::Item> = Vec::new();
    for field in schema::NAMING_FIELDS {
        for item in items_of(db, &Query::kind(schema::TASK).eq(field, id.as_str()))? {
            if !found.iter().any(|f| f.id() == item.id()) {
                found.push(item);
            }
        }
    }
    for item in made_from(db, id)? {
        if !found.iter().any(|f| f.id() == item.id()) {
            found.push(item);
        }
    }
    found.sort_by_key(sidedb::Item::id);
    Ok(tasks_of(&found))
}

pub(super) fn item_of(db: &LoroSqliteDatabase, id: &TaskId) -> Result<Option<sidedb::ItemId>> {
    Ok(
        items_of(db, &Query::kind(schema::TASK).eq("id", id.as_str()))?
            .first()
            .map(sidedb::Item::id),
    )
}

fn made_from(db: &LoroSqliteDatabase, id: &TaskId) -> Result<Vec<sidedb::Item>> {
    let Some(target) = item_of(db, id)? else {
        return Ok(Vec::new());
    };
    let holders: Vec<sidedb::ItemId> = db
        .items()
        .links(target, Some(schema::FROM), sidedb::Direction::Incoming)
        .map_err(|e| failed(&e))?
        .into_iter()
        .map(|edge| edge.from)
        .collect();
    if holders.is_empty() {
        return Ok(Vec::new());
    }
    db.items()
        .show(&holders)
        .map_err(|e| failed(&e))?
        .map(|item| item.map_err(|e| failed(&e)))
        .collect()
}
