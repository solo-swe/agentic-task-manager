//! What a person or an agent writes on a task: a new task drafted from what they gave, and the fields `atm task edit`
//! changes, each named by [`TextField`] or [`ListField`], never by its stored name. Whether a value is allowed (a type
//! of the project's, a label's shape, a task that exists) is the editing rules' to check (atm-lib's `edit`); these
//! write it.

use serde_json::{Value, json};

use super::Task;
use crate::py::{py_list, truthy};
use crate::{Instant, Result};

/// A field of a task that holds one text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    /// Its name.
    Name,
    /// Its description.
    Description,
    /// Its type.
    Type,
    /// Its own priority.
    Priority,
    /// Its own release.
    Release,
    /// Its own review mode.
    ReviewMode,
    /// Who its work is done together with.
    With,
}

impl TextField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Description => "description",
            Self::Type => "type",
            Self::Priority => "priority",
            Self::Release => "release",
            Self::ReviewMode => "review",
            Self::With => "with",
        }
    }
}

/// A field of a task that holds a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListField {
    /// The files its work touches.
    Files,
    /// Its labels.
    Labels,
    /// The requirements it meets.
    Requirements,
    /// The use cases it serves.
    UseCases,
    /// The components it belongs to.
    Components,
    /// The tasks it is related to.
    Related,
    /// The tasks it waits for.
    Dependencies,
}

impl ListField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Labels => "labels",
            Self::Requirements => "requirements",
            Self::UseCases => "use_cases",
            Self::Components => "components",
            Self::Related => "related",
            Self::Dependencies => "dependencies",
        }
    }
}

impl Task {
    /// A new task called `name`, its ID still to come ([`Task::set_id`] puts it first, where the task file has it).
    #[must_use]
    pub fn draft(name: &str) -> Self {
        let mut task = Self::new();
        task.insert("id".into(), Value::Null);
        task.insert("name".into(), json!(name));
        task
    }

    /// Its ID becomes `id`.
    pub fn set_id(&mut self, id: &str) {
        self.insert("id".into(), json!(id));
    }

    /// Its number in its project becomes `number`.
    pub fn set_number(&mut self, number: u64) {
        self.insert("number".into(), json!(number));
    }

    /// Created at `at`, by `by` when someone is named: its first change too.
    pub fn mark_created(&mut self, at: Instant, by: Option<&str>) {
        self.insert("created_at".into(), json!(at));
        self.insert("updated_at".into(), json!(at));
        if let Some(by) = by {
            self.insert("created_by".into(), json!(by));
            self.insert("updated_by".into(), json!(by));
        }
    }

    /// The text field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: TextField, value: &str) -> bool {
        let value = json!(value);
        if self.get(field.name()) == Some(&value) {
            return false;
        }
        self.insert(field.name().into(), value);
        true
    }

    /// The text field goes. Whether the task had it.
    pub fn unset(&mut self, field: TextField) -> bool {
        self.shift_remove(field.name()).is_some()
    }

    /// The list field as stored, whatever it holds (the editing rules read it as Python's `list(value or [])` would).
    #[must_use]
    pub fn stored_list(&self, field: ListField) -> Option<&Value> {
        self.get(field.name())
    }

    /// The list field becomes `entries`.
    pub fn set_list(&mut self, field: ListField, entries: Vec<Value>) {
        self.insert(field.name().into(), Value::Array(entries));
    }

    /// `atm task edit`'s change to the list field: the entries in `remove` go, then those in `add` it didn't hold come
    /// last, in their order. What it held is read as Python's `list(value or [])` would ([`py_list`]), and an entry
    /// that isn't a text stays. Whether that changed it; a list left as it was isn't written.
    ///
    /// # Errors
    /// `Invalid` when the field holds a number or `true`, which isn't a list.
    pub fn edit_list(
        &mut self,
        field: ListField,
        add: &[String],
        remove: &[String],
    ) -> Result<bool> {
        let current = py_list(self.stored_list(field), field.name())?;
        let named = |entry: &Value, names: &[String]| {
            entry
                .as_str()
                .is_some_and(|text| names.iter().any(|n| n == text))
        };
        let mut updated: Vec<Value> = current
            .iter()
            .filter(|entry| !named(entry, remove))
            .cloned()
            .collect();
        updated.extend(
            add.iter()
                .filter(|a| !current.iter().any(|entry| entry == a.as_str()))
                .map(|a| json!(a)),
        );
        if updated == current {
            return Ok(false);
        }
        self.set_list(field, updated);
        Ok(true)
    }

    /// `entry` is added at the end of the list field, unless it holds it: a field that isn't a list becomes one with
    /// `entry` alone. Whether it was added.
    pub fn add_to(&mut self, field: ListField, entry: &str) -> bool {
        let mut entries = match self.get(field.name()) {
            Some(Value::Array(entries)) => entries.clone(),
            _ => Vec::new(),
        };
        if entries.iter().any(|e| e == entry) {
            return false;
        }
        entries.push(json!(entry));
        self.set_list(field, entries);
        true
    }

    /// Every `entry` leaves the list field; the field goes when that empties it. Whether it held one.
    pub fn remove_from(&mut self, field: ListField, entry: &str) -> bool {
        let Some(Value::Array(entries)) = self.get_mut(field.name()) else {
            return false;
        };
        let before = entries.len();
        entries.retain(|e| e != entry);
        let removed = entries.len() < before;
        self.drop_empty_list(field);
        removed
    }

    /// What the text field holds when it is `from` becomes `to` (something the project renamed: a release, a type, a
    /// priority). Whether it did.
    pub fn rename(&mut self, field: TextField, from: &str, to: &str) -> bool {
        if self.text(field.name()) != Some(from) {
            return false;
        }
        self.insert(field.name().into(), json!(to));
        true
    }

    /// Its status, when it is `from`, becomes `to` (a status the project renamed). Whether it did.
    pub fn rename_status(&mut self, from: &str, to: &str) -> bool {
        if self.status() != Some(from) {
            return false;
        }
        self.set_status(to);
        true
    }

    /// The list field's entry `from` becomes `to`, where it is (a label or a component the project renamed); a task
    /// that held both keeps the first of the two. Whether it held `from`.
    pub fn rename_in(&mut self, field: ListField, from: &str, to: &str) -> bool {
        let Some(Value::Array(entries)) = self.get_mut(field.name()) else {
            return false;
        };
        if !entries.iter().any(|entry| entry.as_str() == Some(from)) {
            return false;
        }
        for entry in entries.iter_mut().filter(|e| e.as_str() == Some(from)) {
            *entry = json!(to);
        }
        let mut kept = false;
        entries.retain(|entry| entry.as_str() != Some(to) || !std::mem::replace(&mut kept, true));
        true
    }

    /// The sprint called `from` (in any case) is called `to` now: on the task, and in its history. Whether it named it.
    pub fn rename_sprint(&mut self, from: &str, to: &str) -> bool {
        let same = |value: &Value| {
            value
                .as_str()
                .is_some_and(|name| name.to_lowercase() == from.to_lowercase())
        };
        let mut changed = false;
        if self.get("sprint").is_some_and(same) {
            self.insert("sprint".into(), json!(to));
            changed = true;
        }
        if let Some(Value::Array(history)) = self.get_mut("sprint_history") {
            for entry in history.iter_mut().filter_map(Value::as_object_mut) {
                if entry.get("sprint").is_some_and(same) {
                    entry.insert("sprint".into(), json!(to));
                    changed = true;
                }
            }
        }
        changed
    }

    /// In `sprint` (a sprint's ID), or in the backlog (`None`), from `at`. Every change ends the open `sprint_history`
    /// entry and, for a sprint, starts a new one (SR-2.5). Whether anything changed.
    pub fn set_sprint(&mut self, sprint: Option<&str>, at: Instant) -> bool {
        if self.get("sprint").and_then(Value::as_str) == sprint
            && (sprint.is_some() || self.get("sprint").is_none_or(Value::is_null))
        {
            return false;
        }
        let history = self.entry("sprint_history").or_insert_with(|| json!([]));
        if !history.is_array() {
            *history = json!([]);
        }
        if let Value::Array(entries) = history {
            for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
                if !entry.contains_key("to") {
                    entry.insert("to".into(), json!(at));
                }
            }
        }
        match sprint {
            None => {
                self.shift_remove("sprint");
            }
            Some(sprint) => {
                self.insert("sprint".into(), json!(sprint));
                if let Some(Value::Array(entries)) = self.get_mut("sprint_history") {
                    entries.push(json!({"sprint": sprint, "from": at}));
                }
            }
        }
        if self
            .get("sprint_history")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty)
        {
            self.shift_remove("sprint_history");
        }
        true
    }

    /// The list field goes when it holds nothing (an empty list isn't stored for the fields a task may do without).
    pub fn drop_empty_list(&mut self, field: ListField) {
        if self.get(field.name()).is_some_and(|v| !truthy(v)) {
            self.shift_remove(field.name());
        }
    }
}

#[cfg(test)]
mod tests;
