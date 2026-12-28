use atm_common::{Collection, Project, ProjectRecord, Result, Task, TaskId};
use sidedb::{Database, Query, Scalar};

use super::record::{ProjectItem, ProjectItems, decode_item};
use super::{failed, schema};

fn items_of(db: &Database, query: &Query) -> Result<Vec<sidedb::Item>> {
    Ok(db.items().list(query).map_err(|e| failed(&e))?.entries)
}

pub(super) fn settings_record(db: &Database) -> Result<ProjectRecord> {
    Ok(settings_items(db, Collection::Tasks)?.0.record())
}

pub(super) fn project_record(db: &Database) -> Result<ProjectRecord> {
    let mut project = ProjectItems::default();
    for item in items_of(db, &Query::kind(schema::PROJECT))? {
        if let (Collection::Tasks, decoded) = decode_item(&item) {
            project.put(item.id(), item.version().clone(), decoded);
        }
    }
    Ok(project.record())
}

pub(super) fn stored_project(db: &Database) -> Result<Option<Project>> {
    let mut held = ProjectItems::default();
    for kind in [schema::PROJECT, schema::STATUS] {
        for item in items_of(db, &Query::kind(kind))? {
            if let (Collection::Tasks, decoded) = decode_item(&item) {
                held.put(item.id(), item.version().clone(), decoded);
            }
        }
    }
    Ok(held
        .settings()
        .is_some()
        .then(|| held.record().info().clone()))
}

pub(super) fn settings_items(
    db: &Database,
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
                items.put(item.id(), item.version().clone(), decoded.clone());
            }
            if of == Collection::Tasks && kind == schema::PROJECT {
                tasks_settings.put(item.id(), item.version().clone(), decoded);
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

pub(super) fn stored_tasks(db: &Database, query: &Query) -> Result<Vec<sidedb::Item>> {
    items_of(db, query)
}

pub(super) fn task_from_stored(stored: &sidedb::Item) -> Option<Task> {
    match decode_item(stored) {
        (collection, Some(ProjectItem::Task(held))) => {
            let mut task = held.task;
            if collection != Collection::Tasks {
                task.set_collection(collection);
            }
            Some(task)
        }
        _ => None,
    }
}

pub(super) fn tasks_from_stored(stored: &[sidedb::Item]) -> Vec<Task> {
    stored.iter().filter_map(task_from_stored).collect()
}

const IDS_PER_QUERY: usize = 500;

pub(super) fn stored_tasks_with_ids(db: &Database, ids: &[&str]) -> Result<Vec<sidedb::Item>> {
    let mut stored = Vec::new();
    for batch in ids.chunks(IDS_PER_QUERY) {
        let query = Query::kind(schema::TASK).is_in("id", batch.iter().map(|id| Scalar::from(*id)));
        stored.extend(stored_tasks(db, &query)?);
    }
    Ok(stored)
}

pub(super) fn read_tasks(db: &Database, ids: &[TaskId]) -> Result<Vec<Task>> {
    let ids: Vec<&str> = ids.iter().map(TaskId::as_str).collect();
    Ok(tasks_from_stored(&stored_tasks_with_ids(db, &ids)?))
}

pub(super) fn tasks_numbered(db: &Database, number: u64) -> Result<Vec<Task>> {
    let Ok(number) = i64::try_from(number) else {
        return Ok(Vec::new());
    };
    let query = Query::kind(schema::TASK).eq(schema::NUMBER, number);
    Ok(tasks_from_stored(&stored_tasks(db, &query)?))
}

pub(super) fn tasks_holding(db: &Database, value: &crate::HeldValue) -> Result<Vec<Task>> {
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
    let stored = stored_tasks(db, &query)?;
    Ok(tasks_from_stored(&stored)
        .into_iter()
        .filter(|task| value.held_by(task))
        .collect())
}

pub(super) fn highest_numbered(db: &Database) -> Result<Vec<Task>> {
    let mut stored = Vec::new();
    for collection in Collection::ALL {
        let query = super::page::of_collection(collection)
            .order(sidedb::Order::by(vec![sidedb::SortKey::descending(
                schema::NUMBER,
            )]))
            .limit(1);
        stored.extend(stored_tasks(db, &query)?);
    }
    Ok(tasks_from_stored(&stored))
}

pub(super) fn tasks_naming(db: &Database, ids: &[TaskId]) -> Result<Vec<Task>> {
    let ids: Vec<&str> = ids.iter().map(TaskId::as_str).collect();
    let mut naming: std::collections::BTreeMap<sidedb::ItemId, sidedb::Item> =
        std::collections::BTreeMap::new();
    for field in schema::NAMING_FIELDS {
        for batch in ids.chunks(IDS_PER_QUERY) {
            let query =
                Query::kind(schema::TASK).is_in(field, batch.iter().map(|id| Scalar::from(*id)));
            for stored in stored_tasks(db, &query)? {
                naming.entry(stored.id()).or_insert(stored);
            }
        }
    }
    for stored in made_from(db, &ids)? {
        naming.entry(stored.id()).or_insert(stored);
    }
    Ok(tasks_from_stored(&naming.into_values().collect::<Vec<_>>()))
}

pub(super) fn stored_id_of(db: &Database, id: &TaskId) -> Result<Option<sidedb::ItemId>> {
    Ok(
        stored_tasks(db, &Query::kind(schema::TASK).eq("id", id.as_str()))?
            .first()
            .map(sidedb::Item::id),
    )
}

pub(super) fn task_ids_of(
    db: &Database,
    items: &[sidedb::ItemId],
) -> Result<std::collections::HashMap<sidedb::ItemId, TaskId>> {
    if items.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let mut ids = std::collections::HashMap::new();
    for item in db.items().show(items).map_err(|e| failed(&e))? {
        let item = item.map_err(|e| failed(&e))?;
        if let Some(id) = task_from_stored(&item).and_then(|t| t.id().cloned()) {
            ids.insert(item.id(), id);
        }
    }
    Ok(ids)
}

fn made_from(db: &Database, ids: &[&str]) -> Result<Vec<sidedb::Item>> {
    let mut holding = std::collections::BTreeSet::new();
    for target in stored_tasks_with_ids(db, ids)? {
        let edges = db
            .items()
            .links(target.id(), Some(schema::FROM), sidedb::Direction::Incoming)
            .map_err(|e| failed(&e))?;
        holding.extend(edges.into_iter().map(|edge| edge.from));
    }
    let holders: Vec<sidedb::ItemId> = holding.into_iter().collect();
    if holders.is_empty() {
        return Ok(Vec::new());
    }
    db.items()
        .show(&holders)
        .map_err(|e| failed(&e))?
        .map(|item| item.map_err(|e| failed(&e)))
        .collect()
}
