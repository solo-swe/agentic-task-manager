use std::collections::HashSet;

use atm_common::task_page::PageSize;
use atm_common::{Collection, Result, Task, TaskId};

use crate::change_set::TaskPlace;
use crate::interface::{Dao, HeldValue, names_task};
use crate::page_query::of_collection;
use crate::record_query::{Direction, Field, FieldValue, NUMBER, Query};

const IDS_PER_QUERY: usize = 500;

const NAMING_FIELDS: [&str; 4] = ["dependencies", "related", "duplicate_of", "from"];

/// Every task `query` matches, in its order, page after page.
///
/// # Errors
/// When the store can't be read.
pub fn every<D: Dao<Task>>(dao: &D, query: &Query) -> Result<Vec<Task>> {
    let mut tasks = Vec::new();
    let mut after = None;
    loop {
        let page = dao.list(query, after.as_ref())?;
        tasks.extend(page.entries);
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(tasks),
        }
    }
}

fn texts(ids: &[TaskId]) -> Vec<FieldValue> {
    ids.iter()
        .map(|id| FieldValue::Text(id.as_str().to_owned()))
        .collect()
}

fn once(tasks: Vec<Task>) -> Vec<Task> {
    let mut met = HashSet::new();
    tasks
        .into_iter()
        .filter(|task| task.id().is_none_or(|id| met.insert(id.clone())))
        .collect()
}

/// The working tasks with these IDs, those the store holds.
///
/// # Errors
/// When the store can't be read.
pub fn tasks_with_ids<D: Dao<Task>>(dao: &D, ids: &[TaskId]) -> Result<Vec<Task>> {
    let mut tasks = Vec::new();
    for batch in ids.chunks(IDS_PER_QUERY) {
        tasks.extend(every(
            dao,
            &Query::new().one_of(Field::named("id"), texts(batch)),
        )?);
    }
    Ok(once(tasks))
}

/// The working tasks that name any of `ids` as a dependency, a related task, the one they duplicate or one they were
/// made from ([`names_task`]), each once, in the order they were made (by number; one without a number last).
///
/// # Errors
/// When the store can't be read.
pub fn tasks_naming<D: Dao<Task>>(dao: &D, ids: &[TaskId]) -> Result<Vec<Task>> {
    let mut naming = Vec::new();
    for field in NAMING_FIELDS {
        for batch in ids.chunks(IDS_PER_QUERY) {
            naming.extend(every(
                dao,
                &Query::new().one_of(Field::named(field), texts(batch)),
            )?);
        }
    }
    let mut naming: Vec<Task> = once(naming)
        .into_iter()
        .filter(|task| ids.iter().any(|id| names_task(task, id)))
        .collect();
    naming.sort_by_key(|task| (task.number().is_none(), task.number()));
    Ok(naming)
}

/// The working tasks numbered `number` (`ATM-527`'s 527).
///
/// # Errors
/// When the store can't be read.
pub fn tasks_numbered<D: Dao<Task>>(dao: &D, number: u64) -> Result<Vec<Task>> {
    let Ok(number) = i64::try_from(number) else {
        return Ok(Vec::new());
    };
    every(dao, &Query::new().eq(NUMBER, FieldValue::Number(number)))
}

/// The working tasks that hold `value` as their own ([`HeldValue::held_by`]).
///
/// # Errors
/// When the store can't be read.
pub fn tasks_holding<D: Dao<Task>>(dao: &D, value: &HeldValue) -> Result<Vec<Task>> {
    let text = |field: &'static str, text: &str| {
        Query::new().eq(Field::named(field), FieldValue::Text(text.to_owned()))
    };
    let query = match value {
        HeldValue::Release(id) => text("release", id.as_str()),
        HeldValue::Label(label) => text("labels", label.as_str()),
        HeldValue::Component(id) => text("components", id.as_str()),
        HeldValue::Status(id) => text("status", id.as_str()),
        HeldValue::Type(id) => text("type", id.as_str()),
        HeldValue::Priority(id) => text("priority", id.as_str()),
        HeldValue::MadeFrom(item) => {
            text("from", atm_common::ItemId::numbered(item.number()).as_ref())
        }
        HeldValue::Alias(alias) => {
            let mut spellings = vec![
                alias.as_str().to_owned(),
                alias.as_str().to_ascii_uppercase(),
                alias.as_str().to_ascii_lowercase(),
            ];
            spellings.sort();
            spellings.dedup();
            Query::new().one_of(
                Field::named("aliases"),
                spellings.into_iter().map(FieldValue::Text).collect(),
            )
        }
    };
    Ok(every(dao, &query)?
        .into_iter()
        .filter(|task| value.held_by(task))
        .collect())
}

/// The working task of `collection` with the highest number, if one has a number.
///
/// # Errors
/// When the store can't be read.
pub fn highest_numbered<D: Dao<Task>>(dao: &D, collection: Collection) -> Result<Option<Task>> {
    let highest = of_collection(Query::new(), collection)
        .order_by(NUMBER, Direction::Descending)
        .limit(PageSize::new(1)?);
    Ok(dao
        .list(&highest, None)?
        .entries
        .into_iter()
        .find(|task| task.number().is_some()))
}

/// The archived tasks, in the archive's order.
///
/// # Errors
/// When the archive can't be read.
pub fn archived<D: Dao<Task>>(dao: &D) -> Result<Vec<Task>> {
    every(dao, &Query::new().in_places(&[TaskPlace::Archive]))
}

/// The archived task `id`, its latest when the archive holds it more than once.
///
/// # Errors
/// When the archive can't be read.
pub fn archived_task<D: Dao<Task>>(dao: &D, id: &TaskId) -> Result<Option<Task>> {
    Ok(every(
        dao,
        &Query::new()
            .in_places(&[TaskPlace::Archive])
            .eq(Field::named("id"), FieldValue::Text(id.as_str().to_owned())),
    )?
    .pop())
}

#[cfg(test)]
mod tests;
