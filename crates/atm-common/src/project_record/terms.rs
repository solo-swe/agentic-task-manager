//! The project's own vocabulary lists as its record keeps them (`meta.statuses`, `meta.types`, `meta.priorities`):
//! an entry renamed where it is, or the whole list written for a project that was on the defaults.

use serde_json::{Map, Value, json};

use super::ProjectRecord;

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

/// A vocabulary entry's ID: the entry itself when it is a text, else its `id`.
fn term_id(entry: &Value) -> Option<&str> {
    entry
        .as_str()
        .or_else(|| entry.get("id").and_then(Value::as_str))
}

impl ProjectRecord {
    /// In the project's own `list`, the entry `from` is `to` (and labeled `label`, when given), in place: every
    /// other key of it, and every other entry, kept as they are (ATM-669, audit L5: rebuilt from `id`, `label` and
    /// `kind`, an entry lost the rest). An entry that was a text stays one unless it gets a label. False, and nothing
    /// changed, when the project has no such list of its own or `from` isn't in it (the defaults are in effect).
    pub fn rename_term(
        &mut self,
        list: VocabList,
        from: &str,
        to: &str,
        label: Option<&str>,
    ) -> bool {
        if self.setting(list.meta_key()).is_none() {
            return false;
        }
        let Some(entry) = self
            .meta_mut()
            .get_mut(list.meta_key())
            .and_then(Value::as_array_mut)
            .and_then(|items| items.iter_mut().find(|e| term_id(e) == Some(from)))
        else {
            return false;
        };
        match entry {
            Value::Object(fields) => {
                fields.insert("id".into(), json!(to));
                if let Some(label) = label {
                    fields.insert("label".into(), json!(label));
                }
            }
            _ => *entry = label.map_or_else(|| json!(to), |l| json!({"id": to, "label": l})),
        }
        true
    }

    /// The project's own `list` is `entries`, in that order: how a project on the defaults gets a list of its own.
    pub fn set_terms(&mut self, list: VocabList, entries: Vec<Map<String, Value>>) {
        let stored = entries.into_iter().map(Value::Object).collect();
        self.meta_mut()
            .insert(list.meta_key().into(), Value::Array(stored));
    }

    /// A task without a priority counts as `priority` (`meta.default_priority`).
    pub fn set_default_priority(&mut self, priority: &str) {
        self.meta_mut()
            .insert("default_priority".into(), json!(priority));
    }
}

#[cfg(test)]
mod tests;
