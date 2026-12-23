//! A sprint of the project (`meta.sprints`, docs/sprints-and-releases-design.md): a named batch of the work agents do
//! next. A [`Sprint`] is one the project's vocabulary checked, so its name is a sprint's, its state one of the three,
//! its due date a date and its goal, release, start and end texts; read leniently ([`crate::json_record`]), it is
//! written back as the task file had it (its `Serialize`). What atm serves of it, its state said, is atm-lib's view.

use serde::{Deserialize, Serialize};

use crate::Instant;
use crate::date::Date;
use crate::ids::{ReleaseId, SprintId};
use crate::json_record::{
    Layout, json_record, lenient, lenient_elements, lenient_object, set_field,
};

/// Where a sprint stands: one is active at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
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

/// What closing a sprint recorded on it, by the tasks' IDs: those done in it (archived ones too), those carried out of it
/// unfinished and where to (`backlog` for none; absent when none were carried), and those added after it started.
/// Stored on the sprint as `report`, its fields in this order; a report an older atm stored may have fewer, and is
/// written back so.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct SprintReport {
    #[serde(default, deserialize_with = "lenient_elements")]
    #[specta(type = Vec<String>)]
    pub done: Vec<String>,
    #[serde(default, deserialize_with = "lenient_elements")]
    #[specta(type = Vec<String>)]
    pub carried: Vec<String>,
    #[serde(default, deserialize_with = "lenient_elements")]
    #[specta(type = Vec<String>)]
    pub added: Vec<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub to: Option<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(SprintReport, Serialize);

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
            layout: Layout::default(),
        }
    }
}

/// A sprint as the project's vocabulary checked it. One without a state is planned, and says so where it is served,
/// not in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct Sprint {
    id: SprintId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = SprintState)]
    state: Option<SprintState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    goal: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReleaseId)]
    release: Option<ReleaseId>,
    /// The day it is due.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Date)]
    due: Option<Date>,
    #[serde(
        rename = "start",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    started_at: Option<Instant>,
    #[serde(
        rename = "end",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    ended_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = SprintReport)]
    report: Option<SprintReport>,
    #[serde(skip)]
    layout: Layout,
}

// Read from an object whose `id` is a sprint's name; the vocabulary checks what else it refused
json_record!(Sprint, Serialize);

impl Sprint {
    /// Whether its entry in the task file says its state (as read, or as the file had it when it couldn't be read):
    /// one that doesn't is planned, and what atm serves of it says so.
    #[must_use]
    pub fn stores_state(&self) -> bool {
        self.layout.writes(
            Self::serialize(self, serde_json::value::Serializer),
            "state",
        )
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
            layout: Layout::default(),
        }
    }

    /// What it is for is `goal` now (none: it has none). Whether that changed it.
    pub fn set_goal(&mut self, goal: Option<String>) -> bool {
        set_field(&mut self.goal, &mut self.layout, "goal", goal)
    }

    /// It delivers to `release` now (none: to no release). Whether that changed it. Whether the project has the
    /// release is the sprints' rules' to check first.
    pub fn set_release(&mut self, release: Option<ReleaseId>) -> bool {
        set_field(&mut self.release, &mut self.layout, "release", release)
    }

    /// It is due on `due` now (none: it has no due date). Whether that changed it.
    pub fn set_due(&mut self, due: Option<Date>) -> bool {
        set_field(&mut self.due, &mut self.layout, "due", due)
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

    /// The day it is due.
    #[must_use]
    pub fn due(&self) -> Option<&Date> {
        self.due.as_ref()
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
}

#[cfg(test)]
mod tests;
