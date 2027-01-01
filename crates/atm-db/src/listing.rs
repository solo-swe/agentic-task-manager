use std::cmp::Ordering;
use std::collections::HashMap;

use atm_common::task_page::ListCount;
use atm_common::{ClockedRecord, Kind, Project, Result, Task, TaskId, TaskReference, Vocabulary};
use serde_json::Value;

use crate::record_query::{
    BLOCKED, Condition, DeletedTasks, Direction, Field, FieldCounts, FieldTest, FieldValue, KIND,
    OrderKey, Page, Query, RANK, READY, READY_UNSURE,
};

pub fn task_value(task: &Task) -> Value {
    let mut value = serde_json::to_value(task).unwrap_or_default();
    if let Value::Object(fields) = &mut value {
        fields
            .entry("collection")
            .or_insert_with(|| Value::String(task.collection().name().to_owned()));
    }
    value
}

/// The tasks of `held` that aren't deleted (ADR-022 §3): what every read and list of a store holds.
pub fn live<'a>(held: impl IntoIterator<Item = &'a Task>) -> impl Iterator<Item = &'a Task> {
    held.into_iter().filter(|task| !task.is_deleted())
}

/// The tasks of `held` that `query` lists: those not deleted, or every one when it asks for the deleted too.
pub fn listed<'a>(
    query: &Query,
    held: impl IntoIterator<Item = &'a Task>,
) -> impl Iterator<Item = &'a Task> {
    let every = query.deleted == DeletedTasks::Listed;
    held.into_iter()
        .filter(move |task| every || !task.is_deleted())
}

/// The working tasks a store holds, with its vocabulary: what a task's derived fields are worked out from, as sidedb
/// derives them.
pub struct HeldTasks<'a> {
    vocabulary: &'a Vocabulary,
    kinds: HashMap<&'a TaskId, Option<Kind>>,
}

impl<'a> HeldTasks<'a> {
    #[must_use]
    pub fn of(working: impl IntoIterator<Item = &'a Task>, vocabulary: &'a Vocabulary) -> Self {
        Self {
            vocabulary,
            kinds: working
                .into_iter()
                .filter_map(|task| Some((task.id()?, task.kind(vocabulary))))
                .collect(),
        }
    }

    fn ready(&self, task: &Task) -> bool {
        task.kind(self.vocabulary) == Some(Kind::Todo)
            && task
                .dependencies()
                .filter_map(TaskReference::task)
                .all(|id| {
                    self.kinds
                        .get(id)
                        .is_none_or(|kind| *kind == Some(Kind::Done))
                })
    }

    fn blocked(&self, task: &Task) -> bool {
        match task.kind(self.vocabulary) {
            Some(Kind::Blocked) => true,
            Some(Kind::Todo) => task
                .dependencies()
                .filter_map(TaskReference::task)
                .any(|id| {
                    self.kinds
                        .get(id)
                        .is_some_and(|kind| *kind != Some(Kind::Done))
                }),
            _ => false,
        }
    }

    fn ready_unsure(&self, task: &Task) -> bool {
        task.kind(self.vocabulary) == Some(Kind::Todo)
            && task.dependencies().any(|dependency| match dependency {
                TaskReference::Foreign(_) => true,
                TaskReference::Task(id) => self
                    .kinds
                    .get(id)
                    .is_none_or(|kind| *kind == Some(Kind::Skipped)),
            })
    }

    /// `task`'s value with its derived fields.
    #[must_use]
    pub fn value(&self, task: &Task) -> Value {
        let mut value = task_value(task);
        if let Value::Object(fields) = &mut value {
            fields.insert(READY.name().to_owned(), Value::Bool(self.ready(task)));
            fields.insert(
                READY_UNSURE.name().to_owned(),
                Value::Bool(self.ready_unsure(task)),
            );
            fields.insert(BLOCKED.name().to_owned(), Value::Bool(self.blocked(task)));
            fields.insert(
                RANK.name().to_owned(),
                Value::from(task.priority_rank(self.vocabulary)),
            );
            if let Some(kind) = task.kind(self.vocabulary) {
                fields.insert(
                    KIND.name().to_owned(),
                    Value::String(kind.as_str().to_owned()),
                );
            }
        }
        value
    }
}

const PLAIN_FIELDS: [&str; 3] = ["collection", "status", "id"];

/// What a store that keeps its tasks in memory tests and orders `task` by for `query`, counted `by` a field: its
/// collection, status and ID alone when they are all it reads (each task otherwise serialized whole), else its value
/// with its derived fields.
pub fn task_value_for<'q>(
    query: &'q Query,
    by: Option<Field>,
    held: &'q HeldTasks<'q>,
) -> impl Fn(&Task) -> Value + 'q {
    let plain = by.is_none()
        && query.order.is_empty()
        && query
            .conditions
            .iter()
            .all(|condition| PLAIN_FIELDS.contains(&condition.field.name()));
    move |task| {
        if plain {
            plain_value(task)
        } else {
            held.value(task)
        }
    }
}

fn plain_value(task: &Task) -> Value {
    let mut fields = serde_json::Map::new();
    fields.insert(
        "collection".to_owned(),
        Value::String(task.collection().name().to_owned()),
    );
    if let Some(status) = task.status() {
        fields.insert("status".to_owned(), Value::String(status.to_string()));
    }
    if let Some(id) = task.id() {
        fields.insert("id".to_owned(), Value::String(id.to_string()));
    }
    Value::Object(fields)
}

/// Whether an update of the project `id` names may write the store's one project: it may when that is the project,
/// and when it has no ID yet, which the update gives it.
pub fn named(project: &Project, id: &atm_common::ProjectUid) -> bool {
    project.id().is_none_or(|own| own == id)
}

pub fn project_value(project: &Project) -> Value {
    serde_json::to_value(project).unwrap_or_default()
}

pub fn entry_value<T: serde::Serialize>(entry: &T) -> Value {
    serde_json::to_value(entry).unwrap_or_default()
}

pub fn page_of<'a, T: Clone + 'a>(
    records: impl IntoIterator<Item = &'a T>,
    value_of: impl Fn(&T) -> Value,
    query: &Query,
    after: Option<&ListCount>,
) -> Result<Page<T, ListCount>> {
    let query = query.of_no_text()?;
    let kept: Vec<&T> = if query.conditions.is_empty() && query.order.is_empty() {
        records.into_iter().collect()
    } else {
        let mut valued: Vec<(Value, &T)> = records
            .into_iter()
            .map(|record| (value_of(record), record))
            .filter(|(stored, _)| query.conditions.iter().all(|c| passes(stored, c)))
            .collect();
        valued.sort_by(|(a, _), (b, _)| by_keys(a, b, &query.order));
        valued.into_iter().map(|(_, record)| record).collect()
    };
    let start = after.map_or(0, |before| {
        usize::try_from(before.get()).unwrap_or(usize::MAX)
    });
    let limit = query.limit.map_or(usize::MAX, |l| {
        usize::try_from(l.get()).unwrap_or(usize::MAX)
    });
    let end = start.saturating_add(limit);
    Ok(Page {
        entries: kept
            .iter()
            .skip(start)
            .take(limit)
            .map(|record| (*record).clone())
            .collect(),
        next: (end < kept.len()).then(|| ListCount::of_len(end)),
    })
}

pub fn count_of<'a, T: 'a>(
    records: impl IntoIterator<Item = &'a T>,
    value_of: impl Fn(&T) -> Value,
    query: &Query,
    by: Option<Field>,
) -> Result<FieldCounts> {
    let query = query.of_no_text()?;
    let mut total = 0;
    let mut held: Vec<(FieldValue, usize)> = Vec::new();
    for record in records {
        let stored = value_of(record);
        if !query.conditions.iter().all(|c| passes(&stored, c)) {
            continue;
        }
        total += 1;
        let Some(field) = by.and_then(|by| field_of(&stored, by.name())) else {
            continue;
        };
        let elements = match field {
            Value::Array(elements) => elements.iter().collect(),
            one => vec![one],
        };
        for value in elements.into_iter().filter_map(field_value) {
            match held.iter_mut().find(|(seen, _)| *seen == value) {
                Some((_, count)) => *count += 1,
                None => held.push((value, 1)),
            }
        }
    }
    let total = ListCount::of_len(total);
    if by.is_none() {
        return Ok(FieldCounts::of_total(total));
    }
    Ok(FieldCounts::of_values(
        total,
        held.into_iter()
            .map(|(value, count)| (value, ListCount::of_len(count)))
            .collect(),
    ))
}

fn field_value(stored: &Value) -> Option<FieldValue> {
    match stored {
        Value::String(text) => Some(FieldValue::Text(text.clone())),
        Value::Number(n) => n.as_i64().map(FieldValue::Number),
        Value::Bool(flag) => Some(FieldValue::Flag(*flag)),
        _ => None,
    }
}

fn field_of<'a>(stored: &'a Value, name: &str) -> Option<&'a Value> {
    stored.get(name).filter(|value| !value.is_null())
}

fn equals(stored: &Value, value: &FieldValue) -> bool {
    match (stored, value) {
        (Value::Array(elements), _) => elements.iter().any(|e| equals(e, value)),
        (Value::String(text), FieldValue::Text(wanted)) => text == wanted,
        (Value::String(text), FieldValue::Time(at)) => *text == at.to_string(),
        (Value::Number(n), FieldValue::Number(wanted)) => n.as_i64() == Some(*wanted),
        (Value::Bool(flag), FieldValue::Flag(wanted)) => flag == wanted,
        _ => false,
    }
}

fn passes(stored: &Value, condition: &Condition) -> bool {
    let field = field_of(stored, condition.field.name());
    match &condition.test {
        FieldTest::Equals(value) => field.is_some_and(|f| equals(f, value)),
        FieldTest::OneOf(values) => field.is_some_and(|f| values.iter().any(|v| equals(f, v))),
        FieldTest::Empty => holds_nothing(field),
        FieldTest::OneOfOrEmpty(values) => {
            holds_nothing(field) || field.is_some_and(|f| values.iter().any(|v| equals(f, v)))
        }
    }
}

fn holds_nothing(field: Option<&Value>) -> bool {
    match field {
        None => true,
        Some(Value::Array(elements)) => elements.is_empty(),
        Some(_) => false,
    }
}

fn rank(value: &Value) -> u8 {
    match value {
        Value::Bool(_) | Value::Number(_) => 0,
        Value::String(_) => 1,
        _ => 2,
    }
}

fn compared(a: &Value, b: &Value) -> Ordering {
    let number = |v: &Value| match v {
        Value::Bool(flag) => Some(f64::from(u8::from(*flag))),
        Value::Number(n) => n.as_f64(),
        _ => None,
    };
    rank(a).cmp(&rank(b)).then_with(|| match (a, b) {
        (Value::String(x), Value::String(y)) => x.as_bytes().cmp(y.as_bytes()),
        _ => match (number(a), number(b)) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => Ordering::Equal,
        },
    })
}

fn by_keys(a: &Value, b: &Value, keys: &[OrderKey]) -> Ordering {
    for key in keys {
        let order = match (field_of(a, key.field.name()), field_of(b, key.field.name())) {
            (Some(x), Some(y)) => match key.direction {
                Direction::Ascending => compared(x, y),
                Direction::Descending => compared(y, x),
            },
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    Ordering::Equal
}

#[cfg(test)]
mod tests;
