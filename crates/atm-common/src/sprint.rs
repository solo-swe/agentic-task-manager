//! A sprint of the project (`meta.sprints`, docs/sprints-and-releases-design.md): a named batch of the work agents do
//! next. A [`Sprint`] is one the project's vocabulary checked, so its name is a sprint's, its state one of the three,
//! its due date a date and its goal, release, start and end texts; read leniently ([`crate::stored`]), it is written
//! back as the task file had it, and served with its state said ([`Sprint::to_value`]).

use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::ids::{ReleaseId, SprintId};
use crate::stored::{StoredLayout, lenient, lenient_elements, lenient_object, stored_record};
use crate::{Instant, Result};

/// Where a sprint stands: one is active at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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
/// Stored on the sprint as `report`, its fields in this order; a report an older atm stored may have fewer, and is
/// written back so.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct SprintReport {
    #[serde(default, deserialize_with = "lenient_elements")]
    pub done: Vec<String>,
    #[serde(default, deserialize_with = "lenient_elements")]
    pub carried: Vec<String>,
    #[serde(default, deserialize_with = "lenient_elements")]
    pub added: Vec<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub to: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(SprintReport, Serialize);

impl SprintReport {
    /// A report of the tasks `done`, `carried` (to `to`) and `added`.
    #[must_use]
    pub fn new(
        done: Vec<String>,
        carried: Vec<String>,
        added: Vec<String>,
        to: Option<String>,
    ) -> Self {
        Self {
            done,
            carried,
            added,
            to,
            layout: StoredLayout::default(),
        }
    }
}

/// A sprint as the project's vocabulary checked it. One without a state is planned, and says so where it is served,
/// not in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Sprint {
    id: SprintId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    state: Option<SprintState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    goal: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    release: Option<ReleaseId>,
    /// The day it is due, `YYYY-MM-DD` as the vocabulary checked it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    due: Option<String>,
    #[serde(
        rename = "start",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    started_at: Option<Instant>,
    #[serde(
        rename = "end",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    ended_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    report: Option<SprintReport>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(Sprint);

impl Sprint {
    /// The sprint a checked `meta.sprints` entry is: the vocabulary's to make, once the entry passed its checks.
    ///
    /// # Errors
    /// When the entry has no ID that is a sprint's name, which the vocabulary checks first.
    pub(crate) fn checked(stored: Map<String, Value>) -> serde_json::Result<Self> {
        Self::of_stored(stored)
    }

    /// A new sprint called `name`, planned. Whether the name may be used is the sprints' rules' to check, and the
    /// vocabulary's when the project is read again.
    #[must_use]
    pub fn planned(name: SprintId) -> Self {
        Self {
            id: name,
            state: Some(SprintState::Planned),
            goal: None,
            release: None,
            due: None,
            started_at: None,
            ended_at: None,
            report: None,
            layout: StoredLayout::default(),
        }
    }

    /// The entry as the task file keeps it.
    pub(crate) fn stored(&self) -> Map<String, Value> {
        self.to_stored()
    }

    /// The field becomes `value`. Whether that changed it.
    ///
    /// # Errors
    /// `Invalid`: a release that isn't a release's ID.
    pub fn set(&mut self, field: SprintField, value: &str) -> Result<bool> {
        let text = |own: &mut Option<String>| {
            let changed = own.as_deref() != Some(value);
            *own = Some(value.to_string());
            changed
        };
        Ok(match field {
            SprintField::Goal => text(&mut self.goal),
            SprintField::Due => text(&mut self.due),
            SprintField::Release => {
                let release = ReleaseId::parse(value)?;
                let changed = self.release.as_ref() != Some(&release);
                self.release = Some(release);
                changed
            }
        })
    }

    /// The field goes. Whether the sprint had it.
    pub fn unset(&mut self, field: SprintField) -> bool {
        self.layout.forget(field.name());
        match field {
            SprintField::Goal => self.goal.take().is_some(),
            SprintField::Release => self.release.take().is_some(),
            SprintField::Due => self.due.take().is_some(),
        }
    }

    /// It is called `name` from now on (the tasks that name it follow in the same change).
    pub fn rename(&mut self, name: SprintId) {
        self.id = name;
    }

    /// It is the active sprint, started at `at`.
    pub fn start(&mut self, at: Instant) {
        self.state = Some(SprintState::Active);
        self.started_at = Some(at);
    }

    /// It is closed at `at`, with what closing it recorded.
    pub fn close(&mut self, at: Instant, report: &SprintReport) {
        self.state = Some(SprintState::Closed);
        self.ended_at = Some(at);
        self.report = Some(report.clone());
    }

    /// The sprint its unfinished tasks were carried to when it closed (`backlog` for none), from its report.
    #[must_use]
    pub fn carried_to(&self) -> Option<&str> {
        self.report.as_ref()?.to.as_deref()
    }

    /// The sprint its tasks were carried to is called `name` now. Nothing for a sprint that carried none.
    pub fn rename_carried_to(&mut self, name: &str) {
        if let Some(to) = self.report.as_mut().and_then(|r| r.to.as_mut()) {
            *to = name.to_string();
        }
    }

    /// Its name, which is also what tasks name it by.
    #[must_use]
    pub fn id(&self) -> &SprintId {
        &self.id
    }

    /// Whether `name` names it: a sprint's name is compared in any case.
    #[must_use]
    pub fn is_named(&self, name: &str) -> bool {
        self.id.is_named(name)
    }

    /// Where it stands.
    #[must_use]
    pub fn state(&self) -> SprintState {
        self.state.unwrap_or(SprintState::Planned)
    }

    /// What it is for.
    #[must_use]
    pub fn goal(&self) -> Option<&str> {
        self.goal.as_deref()
    }

    /// The day it is due (`YYYY-MM-DD`).
    #[must_use]
    pub fn due(&self) -> Option<&str> {
        self.due.as_deref()
    }

    /// The release it delivers to: its tasks' release, unless a task names its own.
    #[must_use]
    pub fn release(&self) -> Option<&ReleaseId> {
        self.release.as_ref()
    }

    /// When it was started; none when its start isn't a time.
    #[must_use]
    pub fn started_at(&self) -> Option<Instant> {
        self.started_at
    }

    /// When it was closed; none when its end isn't a time.
    #[must_use]
    pub fn ended_at(&self) -> Option<Instant> {
        self.ended_at
    }

    /// What closing it recorded; none before it closed.
    #[must_use]
    pub fn report(&self) -> Option<&SprintReport> {
        self.report.as_ref()
    }

    /// The sprint for what atm serves and prints of it: as the task file has it, with its state said.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut served = self.to_stored();
        if !served.contains_key("state") {
            served.insert("state".into(), Value::String(self.state().name().into()));
        }
        Value::Object(served)
    }
}

impl Serialize for Sprint {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
