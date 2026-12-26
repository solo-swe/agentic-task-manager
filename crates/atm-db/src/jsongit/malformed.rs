use atm_common::coordination::{Claim, Completion, Resolution, WaitingEntry};
use atm_common::ids::{ComponentId, ReleaseId, SprintId, TaskId};
use atm_common::project::{TermEntry, Workflow};
use atm_common::project_record::VocabList;
use atm_common::{
    Component, MalformedField, MalformedValue, Project, RecordPlace, Release, Sprint, Task,
    field_names,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::quoted_value;

#[derive(Default)]
struct Findings(Vec<MalformedValue>);

impl Findings {
    fn add(&mut self, place: &RecordPlace, name: &'static str, held: &Value) {
        self.0.push(MalformedValue {
            place: place.clone(),
            field: MalformedField::new(name, quoted_value(held), held.as_str().map(String::from)),
        });
    }

    fn record<T: DeserializeOwned>(
        &mut self,
        place: &RecordPlace,
        stored: &Map<String, Value>,
        read: &Map<String, Value>,
    ) {
        for &name in field_names::<T>() {
            self.field(place, name, stored, read);
        }
    }

    fn field(
        &mut self,
        place: &RecordPlace,
        name: &'static str,
        stored: &Map<String, Value>,
        read: &Map<String, Value>,
    ) {
        let Some(held) = stored.get(name).filter(|held| !held.is_null()) else {
            return;
        };
        match (held, read.get(name)) {
            (_, None) => self.add(place, name, held),
            (Value::Array(held), Some(Value::Array(kept))) => {
                self.elements(place, name, held, kept);
            }
            _ => {}
        }
    }

    fn elements(
        &mut self,
        place: &RecordPlace,
        name: &'static str,
        held: &[Value],
        kept: &[Value],
    ) {
        for (element, read) in held.iter().zip(paired(held, kept)) {
            if read.is_none() && !element.is_null() {
                self.add(place, name, element);
            }
        }
    }

    fn entries<T: DeserializeOwned>(
        &mut self,
        (stored, read): (Option<&Value>, Option<&Value>),
        place: impl Fn(usize, &Map<String, Value>) -> Option<RecordPlace>,
    ) {
        let (Some(Value::Array(stored)), Some(Value::Array(read))) = (stored, read) else {
            return;
        };
        for (at, (held, kept)) in stored.iter().zip(paired(stored, read)).enumerate() {
            if let (Value::Object(held), Some(Value::Object(kept))) = (held, kept)
                && let Some(place) = place(at + 1, kept)
            {
                self.record::<T>(&place, held, kept);
            }
        }
    }
}

fn paired<'k>(held: &[Value], kept: &'k [Value]) -> Vec<Option<&'k Value>> {
    let mut kept = kept.iter().peekable();
    held.iter()
        .map(|element| match kept.peek() {
            Some(read) if read_from(read, element) => kept.next(),
            Some(Value::Null) if !element.is_null() => {
                kept.next();
                None
            }
            _ => None,
        })
        .collect()
}

fn read_from(read: &Value, held: &Value) -> bool {
    match (read, held) {
        (Value::Object(read), Value::Object(held)) => {
            (read.is_empty() || read.keys().any(|name| held.contains_key(name)))
                && read.iter().all(|(name, value)| {
                    held.get(name).is_none_or(|stored| read_from(value, stored))
                })
        }
        (Value::Array(read), Value::Array(held)) => {
            let mut held = held.iter();
            read.iter()
                .all(|element| held.any(|stored| read_from(element, stored)))
        }
        _ => read == held,
    }
}

fn id_of(entry: &Map<String, Value>) -> Option<&str> {
    entry.get("id").and_then(Value::as_str)
}

fn settings(stored: &Map<String, Value>, read: &Map<String, Value>, found: &mut Findings) {
    found.record::<Project>(&RecordPlace::Settings, stored, read);
    for list in ["phases", "sprints", "releases"] {
        found.field(&RecordPlace::Settings, list, stored, read);
    }
    if let (Some(Value::Object(held)), Some(Value::Object(kept))) =
        (stored.get("workflow"), read.get("workflow"))
    {
        found.record::<Workflow>(&RecordPlace::Workflow, held, kept);
    }
    for list in [VocabList::Status, VocabList::Type, VocabList::Priority] {
        let key = list.meta_key();
        found.entries::<TermEntry>((stored.get(key), read.get(key)), |at, entry| {
            Some(RecordPlace::Term {
                list,
                at,
                id: id_of(entry).map(String::from),
            })
        });
    }
    let lists = |key: &str| (stored.get(key), read.get(key));
    found.entries::<Sprint>(lists("sprints"), |_, entry| {
        Some(RecordPlace::Sprint(SprintId::parse(id_of(entry)?).ok()?))
    });
    found.entries::<Release>(lists("releases"), |_, entry| {
        Some(RecordPlace::Release(ReleaseId::parse(id_of(entry)?).ok()?))
    });
    found.entries::<Component>(lists("components"), |_, entry| {
        Some(RecordPlace::Component(
            ComponentId::parse(id_of(entry)?).ok()?,
        ))
    });
}

fn tasks(
    (stored, read): (&[Value], &[Value]),
    place: fn(Option<TaskId>, usize) -> RecordPlace,
    stray: Option<&RecordPlace>,
    found: &mut Findings,
) {
    let mut read = read.iter();
    let mut at = 0;
    for entry in stored {
        match entry {
            Value::Object(held) => {
                at += 1;
                if let Some(Value::Object(kept)) = read.next() {
                    let id = id_of(kept).and_then(|id| TaskId::parse(id).ok());
                    found.record::<Task>(&place(id, at), held, kept);
                }
            }
            other => {
                if let Some(stray) = stray {
                    found.add(stray, "tasks", other);
                }
            }
        }
    }
}

fn working_task(id: Option<TaskId>, at: usize) -> RecordPlace {
    RecordPlace::Task { id, at }
}

fn archived_task(id: Option<TaskId>, at: usize) -> RecordPlace {
    RecordPlace::ArchivedTask { id, at }
}

fn list<'v>(value: &'v Value, key: &str) -> &'v [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// What a task file (`stored`) holds that atm couldn't read, `read` what atm read of it, written back: its settings'
/// values, what its task list holds that is no task, and its tasks' values.
#[must_use]
pub fn of_task_file(stored: &Value, read: &Value) -> Vec<MalformedValue> {
    let mut found = Findings::default();
    if let (Some(Value::Object(held)), Some(Value::Object(kept))) =
        (stored.get("meta"), read.get("meta"))
    {
        settings(held, kept, &mut found);
    }
    tasks(
        (list(stored, "tasks"), list(read, "tasks")),
        working_task,
        Some(&RecordPlace::TaskList),
        &mut found,
    );
    found.0
}

/// What an archive's tasks (`stored`, the archive as stored) hold that atm couldn't read, `read` the tasks read of
/// it.
#[must_use]
pub fn of_archive(stored: &Value, read: &[Task]) -> Vec<MalformedValue> {
    let read: Vec<Value> = read
        .iter()
        .map(|task| serde_json::to_value(task).unwrap_or(Value::Null))
        .collect();
    let mut found = Findings::default();
    tasks(
        (list(stored, "tasks"), &read),
        archived_task,
        None,
        &mut found,
    );
    found.0
}

/// What the coordination record's file (`stored`) holds that atm couldn't read, `read` what atm read of it, written
/// back: each entry's of the claims, completions, waits and decisions.
#[must_use]
pub fn of_coordination(stored: &Value, read: &Value) -> Vec<MalformedValue> {
    let mut found = Findings::default();
    let section = |name: &str| {
        (
            stored.get(name).and_then(Value::as_object),
            read.get(name).and_then(Value::as_object),
        )
    };
    let place = |section: &'static str, task: &str| RecordPlace::Coordination {
        section,
        task: task.to_string(),
    };
    if let (Some(held), Some(kept)) = section("claims") {
        entries::<Claim>(held, kept, |task| place("claims", task), &mut found);
    }
    if let (Some(held), Some(kept)) = section("completed") {
        entries::<Completion>(held, kept, |task| place("completed", task), &mut found);
    }
    if let (Some(held), Some(kept)) = section("waiting") {
        entries::<WaitingEntry>(held, kept, |task| place("waiting", task), &mut found);
    }
    if let (Some(held), Some(kept)) = section("resolved") {
        entries::<Resolution>(held, kept, |task| place("resolved", task), &mut found);
    }
    found.0
}

fn entries<T: DeserializeOwned>(
    stored: &Map<String, Value>,
    read: &Map<String, Value>,
    place: impl Fn(&str) -> RecordPlace,
    found: &mut Findings,
) {
    for (task, held) in stored {
        if let (Value::Object(held), Some(Value::Object(kept))) = (held, read.get(task)) {
            found.record::<T>(&place(task), held, kept);
        }
    }
}

#[cfg(test)]
mod tests;
