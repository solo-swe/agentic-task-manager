//! A sprint of the project (`meta.sprints`, docs/sprints-and-releases-design.md): a named batch of the work agents do
//! next. A [`Sprint`] is one the project's vocabulary checked, so its name is a text, its state one of the three, its
//! due date a date and its goal, release, start and end texts; it owns its stored object, which a served view is made
//! of ([`Sprint::to_value`]), and the rules read it by what it is, never by a field's name.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

/// Where a sprint stands: one is active at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintState {
    /// Not started yet.
    Planned,
    /// The one agents work through now.
    Active,
    /// Over, with its report.
    Closed,
}

impl SprintState {
    /// The states, as the task file names them.
    pub const NAMES: [&'static str; 3] = ["planned", "active", "closed"];

    /// The state's name in the task file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::Closed => "closed",
        }
    }
}

/// A sprint as the project's vocabulary checked it, its state filled in when the file gave none.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprint {
    fields: Map<String, Value>,
}

impl Sprint {
    /// The sprint a checked `meta.sprints` entry is: the vocabulary's to make, once the entry passed its checks.
    pub(crate) fn checked(mut fields: Map<String, Value>) -> Self {
        if !fields.contains_key("state") {
            fields.insert("state".into(), Value::String("planned".into()));
        }
        Self { fields }
    }

    fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }

    /// Its name, which is also what tasks name it by.
    #[must_use]
    pub fn id(&self) -> &str {
        self.text("id").unwrap_or_default()
    }

    /// Whether `name` names it: a sprint's name is compared in any case.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.id().to_lowercase() == name.to_lowercase()
    }

    /// Where it stands.
    #[must_use]
    pub fn state(&self) -> SprintState {
        match self.text("state") {
            Some("active") => SprintState::Active,
            Some("closed") => SprintState::Closed,
            _ => SprintState::Planned,
        }
    }

    /// What it is for.
    #[must_use]
    pub fn goal(&self) -> Option<&str> {
        self.text("goal")
    }

    /// The day it is due (`YYYY-MM-DD`).
    #[must_use]
    pub fn due(&self) -> Option<&str> {
        self.text("due")
    }

    /// The release it delivers to: its tasks' release, unless a task names its own.
    #[must_use]
    pub fn release(&self) -> Option<&str> {
        self.text("release")
    }

    /// When it was started.
    #[must_use]
    pub fn start(&self) -> Option<&str> {
        self.text("start")
    }

    /// When it was closed.
    #[must_use]
    pub fn end(&self) -> Option<&str> {
        self.text("end")
    }

    /// What closing it recorded (`{done, carried, added, to}`), as stored.
    #[must_use]
    pub fn report(&self) -> Option<&Map<String, Value>> {
        self.fields.get("report").and_then(Value::as_object)
    }

    /// The sprint as the task file has it, for what atm serves and prints of it.
    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::Object(self.fields.clone())
    }
}

impl Serialize for Sprint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
