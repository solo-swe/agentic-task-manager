//! What the JSON files hold that atm couldn't read (ATM-1191): a known field whose stored value reads as absent (of the
//! wrong type), or an element of a list the read left out. The records are plain typed structs, read leniently, so the
//! file is walked beside what was read of it, record by record; a field the record's declaration doesn't name
//! ([`field_names`]) is another atm's, kept and never named.

use atm_common::coordination::{Claim, Completion, Resolution, WaitingEntry};
use atm_common::ids::{ComponentId, ReleaseId, SprintId, TaskId};
use atm_common::project_info::{TermEntry, Workflow};
use atm_common::project_record::VocabList;
use atm_common::quote::quoted_value;
use atm_common::{
    Component, MalformedField, MalformedValue, ProjectInfo, RecordPlace, Release, Sprint, Task,
    field_names,
};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

/// The values of a record found so far.
#[derive(Default)]
struct Findings(Vec<MalformedValue>);

impl Findings {
    fn add(&mut self, place: &RecordPlace, name: &'static str, held: &Value) {
        self.0.push(MalformedValue {
            place: place.clone(),
            field: MalformedField::new(name, quoted_value(held), held.as_str().map(String::from)),
        });
    }

    /// The fields of `T` that `stored` holds and `read` doesn't: each of the wrong type, whole; for a list read in
    /// part, each element left out.
    fn record<T: DeserializeOwned>(
        &mut self,
        place: &RecordPlace,
        stored: &Map<String, Value>,
        read: &Map<String, Value>,
    ) {
        for &name in field_names::<T>() {
            let Some(held) = stored.get(name).filter(|held| !held.is_null()) else {
                continue;
            };
            match (held, read.get(name)) {
                (_, None) => self.add(place, name, held),
                (Value::Array(held), Some(Value::Array(kept))) => {
                    self.elements(place, name, held, kept);
                }
                _ => {}
            }
        }
    }

    /// A list's elements the read left out, or read as none (`null`).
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

    /// Each entry of a list read as `T` where both are objects, at the place `place` gives it (its place in the stored
    /// list from 1, and the entry as read). The entries the read left out are the list's own to name
    /// ([`Findings::elements`]).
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

/// Each element of a stored list with the element read of it, in order, or none where the read left it out or read
/// it as `null`: a read element is the next stored one it could have been read from ([`read_from`]).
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

/// Whether `read` could have been read from `held`. A lenient read leaves out what it can't read and fills in a
/// default where a field is missing, so: the same value; an object with a field `held` has, or none at all, whose
/// fields `held` has are each read from `held`'s (one only `read` has is a default); a list whose elements are each
/// read from one of `held`'s, in order.
fn read_from(read: &Value, held: &Value) -> bool {
    match (read, held) {
        (Value::Object(read), Value::Object(held)) => {
            (read.is_empty() || read.keys().any(|name| held.contains_key(name)))
                && read.iter().all(|(name, value)| {
                    held.get(name)
                        .is_none_or(|stored| read_from(value, stored))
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

/// The text of an entry's `id`, as read.
fn id_of(entry: &Map<String, Value>) -> Option<&str> {
    entry.get("id").and_then(Value::as_str)
}

/// The values the settings (`stored`, as the file has them, and `read`, as atm wrote them back) hold that atm
/// couldn't read: the settings' own, the workflow's, and each entry's of the vocabularies, sprints, releases and
/// components.
fn settings(stored: &Map<String, Value>, read: &Map<String, Value>, found: &mut Findings) {
    found.record::<ProjectInfo>(&RecordPlace::Settings, stored, read);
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

/// The tasks of a `tasks` list as stored beside those read (its objects, in order), each at the place `place` gives
/// it (its ID and its place among them, from 1); what the list holds that is no task, at `stray`, when given.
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

/// The objects of `value`'s `key` list, none when it has none.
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

/// The entries of a coordination record's section, each read as `T` where both are objects.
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
