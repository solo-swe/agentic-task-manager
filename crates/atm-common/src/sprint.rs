//! A sprint of the project (`meta.sprints`, docs/sprints-and-releases-design.md): a named batch of the work agents do
//! next. A [`Sprint`] is one the project's vocabulary checked, so its name is a text, its state one of the three, its
//! due date a date and its goal, release, start and end texts; it owns its stored object, which a served view is made
//! of ([`Sprint::to_value`]), and the rules read it by what it is, never by a field's name.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::Instant;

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

/// What a person sets on a sprint, beside its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SprintField {
    /// What it is for.
    Goal,
    /// The release it delivers to.
    Release,
    /// The day it is due.
    Due,
}

impl SprintField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Goal => "goal",
            Self::Release => "release",
            Self::Due => "due",
        }
    }
}

/// What closing a sprint recorded on it, by the tasks' IDs: those done in it (archived ones too), those carried out of it
/// unfinished and where to (`backlog` for none; absent when none were carried), and those added after it started.
/// Stored on the sprint as `report`, its fields in this order; a report an older atm stored may have fewer.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct SprintReport {
    pub done: Vec<String>,
    pub carried: Vec<String>,
    pub added: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// A sprint as the project's vocabulary checked it, kept as the file has it: one without a state is planned, and
/// says so where it is served, not in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Sprint {
    fields: Map<String, Value>,
}

impl Sprint {
    /// The sprint a checked `meta.sprints` entry is: the vocabulary's to make, once the entry passed its checks.
    pub(crate) fn checked(fields: Map<String, Value>) -> Self {
        Self { fields }
    }

    /// A new sprint called `name`, planned. Whether the name may be used is the sprints' rules' to check, and the
    /// vocabulary's when the project is read again.
    #[must_use]
    pub fn planned(name: &str) -> Self {
        let mut fields = Map::new();
        fields.insert("id".into(), Value::String(name.into()));
        fields.insert("state".into(), Value::String("planned".into()));
        Self { fields }
    }

    /// The entry as the task file keeps it.
    pub(crate) fn stored(&self) -> &Map<String, Value> {
        &self.fields
    }

    /// The field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: SprintField, value: &str) -> bool {
        if self.text(field.name()) == Some(value) {
            return false;
        }
        self.fields
            .insert(field.name().into(), Value::String(value.into()));
        true
    }

    /// The field goes. Whether the sprint had it.
    pub fn unset(&mut self, field: SprintField) -> bool {
        self.fields.shift_remove(field.name()).is_some()
    }

    /// It is called `name` from now on (the tasks that name it follow in the same change).
    pub fn rename(&mut self, name: &str) {
        self.fields.insert("id".into(), Value::String(name.into()));
    }

    /// It is the active sprint, started at `at`.
    pub fn start(&mut self, at: Instant) {
        self.fields
            .insert("state".into(), Value::String("active".into()));
        self.fields.insert("start".into(), serde_json::json!(at));
    }

    /// It is closed at `at`, with what closing it recorded.
    pub fn close(&mut self, at: Instant, report: &SprintReport) {
        self.fields
            .insert("state".into(), Value::String("closed".into()));
        self.fields.insert("end".into(), serde_json::json!(at));
        self.fields
            .insert("report".into(), serde_json::json!(report));
    }

    /// The sprint its unfinished tasks were carried to when it closed (`backlog` for none), from its report.
    #[must_use]
    pub fn carried_to(&self) -> Option<&str> {
        self.fields.get("report")?.get("to").and_then(Value::as_str)
    }

    /// The sprint its tasks were carried to is called `name` now. Nothing for a sprint that carried none.
    pub fn rename_carried_to(&mut self, name: &str) {
        if let Some(Value::Object(report)) = self.fields.get_mut("report")
            && report.contains_key("to")
        {
            report.insert("to".into(), Value::String(name.into()));
        }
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

    /// When it was started; none when its start isn't a time.
    #[must_use]
    pub fn started_at(&self) -> Option<Instant> {
        self.text("start").and_then(Instant::parse)
    }

    /// When it was closed; none when its end isn't a time.
    #[must_use]
    pub fn ended_at(&self) -> Option<Instant> {
        self.text("end").and_then(Instant::parse)
    }

    /// The sprint for what atm serves and prints of it: as the task file has it, with its state said.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut served = self.fields.clone();
        if !served.contains_key("state") {
            served.insert("state".into(), Value::String(self.state().name().into()));
        }
        Value::Object(served)
    }
}

impl Serialize for Sprint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
