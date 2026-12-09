//! A vocabulary entry renamed (T-500): a status, type or priority gets a new ID or label, and every task using it
//! follows, in both files.

use atm_common::{Error, Result, Task};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use super::meta_mut;
use crate::project::Project;

/// One of a project's vocabularies (T-500).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VocabList {
    /// `meta.statuses`: a task's `status`.
    Status,
    /// `meta.types`: a task's `type`.
    Type,
    /// `meta.priorities`: a task's `priority`, and `meta.default_priority`.
    Priority,
}

impl VocabList {
    /// The list in `meta`.
    #[must_use]
    pub const fn meta_key(self) -> &'static str {
        match self {
            Self::Status => "statuses",
            Self::Type => "types",
            Self::Priority => "priorities",
        }
    }

    /// The task field that names an entry.
    #[must_use]
    pub const fn task_field(self) -> &'static str {
        match self {
            Self::Status => "status",
            Self::Type => "type",
            Self::Priority => "priority",
        }
    }
}

/// What renaming a vocabulary entry changed: its ID and label after, and how many tasks follow it.
#[derive(Debug, Clone, PartialEq)]
pub struct RenamedTerm {
    /// Its ID before.
    pub from: String,
    /// Its ID now (the same when only its label changed).
    pub to: String,
    /// Its label now.
    pub label: Value,
    /// The tasks in tasks.json that use it.
    pub tasks: usize,
    /// The archived tasks that use it.
    pub archived: usize,
}

/// The tasks in `list` whose `field` is `from` get `to`; how many.
fn rename_field(list: &mut [Task], field: VocabList, from: &str, to: &str) -> usize {
    use atm_common::task::TextField;
    list.iter_mut()
        .filter_map(|task| {
            match field {
                VocabList::Status => task.rename_status(from, to),
                VocabList::Type => task.rename(TextField::Type, from, to),
                VocabList::Priority => task.rename(TextField::Priority, from, to),
            }
            .then_some(())
        })
        .count()
}

/// The list `list` as it is in effect, each entry an object (`id`, `label`, a status's `kind`): `meta`'s, else the
/// defaults.
fn entries_in_effect(vocab: &atm_common::Vocabulary, list: VocabList) -> Vec<Map<String, Value>> {
    let entry = |id: &str, label: &Value| {
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("label".into(), label.clone());
        m
    };
    match list {
        VocabList::Status => vocab
            .statuses
            .iter()
            .map(|s| {
                let mut m = entry(&s.id, &s.label);
                m.insert("kind".into(), json!(s.kind.as_str()));
                m
            })
            .collect(),
        VocabList::Type => vocab.types.iter().map(|t| entry(&t.id, &t.label)).collect(),
        VocabList::Priority => vocab
            .priorities
            .iter()
            .map(|t| entry(&t.id, &t.label))
            .collect(),
    }
}

/// `atm project vocab rename` (T-500): an entry of the statuses, types or priorities gets the ID `new` (and, given, the
/// label `label`); every task using it follows, in tasks.json and the archive, and `meta.default_priority`. A project on
/// the defaults gets the list written into `meta`, the entry renamed in it. A task's `updated_at` stays.
///
/// # Errors
/// An unknown entry, an ID another entry has, nothing to change, a list the vocabulary check refuses.
pub fn rename_term(
    project: &mut Project,
    list: VocabList,
    from: &str,
    new: Option<&str>,
    label: Option<&str>,
) -> Result<RenamedTerm> {
    let to = new.map_or(from, atm_common::py::strip).to_string();
    if to.is_empty() {
        return Err(Error::Invalid("the new ID is empty".into()));
    }
    if to == from && label.is_none() {
        return Err(Error::Invalid(format!(
            "nothing to change: give a new ID or --label for {from}"
        )));
    }
    project.change(|work: &mut ChangeData| {
        let vocab = atm_common::Vocabulary::of_document(&work.document)?;
        let mut entries = entries_in_effect(&vocab, list);
        let ids: Vec<&str> = entries
            .iter()
            .filter_map(|e| e.get("id").and_then(Value::as_str))
            .collect();
        let Some(at) = ids.iter().position(|id| *id == from) else {
            return Err(Error::Invalid(format!(
                "no {} {from}; the {}: {}",
                list.task_field(),
                list.meta_key(),
                ids.join(", ")
            )));
        };
        if to != from && ids.contains(&to.as_str()) {
            return Err(Error::Invalid(format!(
                "there is already a {} {to}",
                list.task_field()
            )));
        }
        entries[at].insert("id".into(), json!(to));
        if let Some(label) = label {
            entries[at].insert("label".into(), json!(label));
        }
        let renamed_label = entries[at].get("label").cloned().unwrap_or(Value::Null);
        let meta = meta_mut(&mut work.document);
        let written = renamed_in_place(meta.get(list.meta_key()), from, &to, label)
            .unwrap_or_else(|| Value::Array(entries.into_iter().map(Value::Object).collect()));
        meta.insert(list.meta_key().into(), written);
        if list == VocabList::Priority && vocab.default_priority == from {
            meta.insert("default_priority".into(), json!(to));
        }
        let (tasks, archived) =
            crate::lookup::in_both(work, |tasks| rename_field(tasks, list, from, &to))?;
        atm_common::Vocabulary::of_document(&work.document)?;
        Ok(RenamedTerm {
            from: from.to_string(),
            to: to.clone(),
            label: renamed_label,
            tasks,
            archived,
        })
    })
}

/// The project's own list `stored`, entry `from` renamed `to` (and labeled `label`) in place: every other key of it,
/// and every other entry, kept as they are (ATM-669, audit L5: rebuilt from `id`, `label` and `kind`, an entry lost the
/// rest). None when the project has no such list of its own, or `from` isn't in it (the defaults are in effect).
fn renamed_in_place(
    stored: Option<&Value>,
    from: &str,
    to: &str,
    label: Option<&str>,
) -> Option<Value> {
    let entry_id = |e: &Value| {
        e.as_str()
            .or_else(|| e.get("id").and_then(Value::as_str))
            .map(String::from)
    };
    let mut items = stored?.as_array()?.clone();
    let entry = items
        .iter_mut()
        .find(|e| entry_id(e).as_deref() == Some(from))?;
    match entry {
        Value::Object(m) => {
            m.insert("id".into(), json!(to));
            if let Some(label) = label {
                m.insert("label".into(), json!(label));
            }
        }
        _ => *entry = label.map_or_else(|| json!(to), |l| json!({"id": to, "label": l})),
    }
    Some(Value::Array(items))
}

#[cfg(test)]
mod tests;
