//! A release of the project (`meta.releases`, docs/sprints-and-releases-design.md §3.3): what sprints and tasks
//! deliver to. A [`Release`] is one the project's vocabulary checked, so its ID is a short ID, its state one of the
//! three, its target a date and its name and release time texts; read leniently ([`crate::stored`]), it is written back
//! as the task file had it, and served with its state said ([`Release::to_value`]).

use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use crate::Instant;
use crate::ids::ReleaseId;
use crate::stored::{StoredLayout, lenient, lenient_object, stored_record};

/// Where a release stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseState {
    /// Still to come.
    Planned,
    /// Out: every task of it merged, or marked so by hand.
    Released,
    /// Kept for the record, off the lists.
    Archived,
}

impl ReleaseState {
    /// The states, as the task file names them.
    pub const NAMES: [&'static str; 3] = ["planned", "released", "archived"];

    /// The state's name in the task file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Released => "released",
            Self::Archived => "archived",
        }
    }
}

/// What a person sets on a release, beside its ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseField {
    /// What people call it.
    Name,
    /// The day it is planned for.
    Target,
}

impl ReleaseField {
    /// The field's name in the task file, which the commands report a change by.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Target => "target",
        }
    }
}

/// A pull request as a release (the one whose merge released it) or a task (the one its work is in) names it: its
/// number, and its address when it is known; read leniently, what else the file has of it kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct PullRequestRef {
    number: i64,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    url: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(PullRequestRef, Serialize);

impl PullRequestRef {
    /// Pull request `number`, at `url` when its address is known.
    #[must_use]
    pub fn new(number: i64, url: Option<&str>) -> Self {
        Self {
            number,
            url: url.map(String::from),
            layout: StoredLayout::default(),
        }
    }

    /// Its number.
    #[must_use]
    pub fn number(&self) -> i64 {
        self.number
    }

    /// Its address, when it is known.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Its address is `url` from now on (the repository moved).
    pub fn move_to(&mut self, url: &str) {
        self.url = Some(url.to_string());
    }
}

/// A release as the project's vocabulary checked it. One without a state is planned, and says so where it is served,
/// not in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Release {
    id: ReleaseId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    state: Option<ReleaseState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    /// The day it is planned for, `YYYY-MM-DD` as the vocabulary checked it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    target: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    pr: Option<PullRequestRef>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    released_at: Option<Instant>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(Release);

impl Release {
    /// The release a checked `meta.releases` entry is: the vocabulary's to make, once the entry passed its checks.
    ///
    /// # Errors
    /// When the entry has no ID that is a release's, which the vocabulary checks first.
    pub(crate) fn checked(stored: Map<String, Value>) -> serde_json::Result<Self> {
        Self::of_stored(stored)
    }

    /// A new release `id`, planned. Whether the ID may be used is the releases' rules' to check, and the vocabulary's
    /// when the project is read again.
    #[must_use]
    pub fn planned(id: ReleaseId) -> Self {
        Self {
            id,
            state: Some(ReleaseState::Planned),
            name: None,
            target: None,
            pr: None,
            released_at: None,
            layout: StoredLayout::default(),
        }
    }

    /// The entry as the task file keeps it.
    pub(crate) fn stored(&self) -> Map<String, Value> {
        self.to_stored()
    }

    fn field_mut(&mut self, field: ReleaseField) -> &mut Option<String> {
        match field {
            ReleaseField::Name => &mut self.name,
            ReleaseField::Target => &mut self.target,
        }
    }

    /// The field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: ReleaseField, value: &str) -> bool {
        let own = self.field_mut(field);
        if own.as_deref() == Some(value) {
            return false;
        }
        *own = Some(value.to_string());
        true
    }

    /// The field goes. Whether the release had it.
    pub fn unset(&mut self, field: ReleaseField) -> bool {
        self.layout.forget(field.name());
        self.field_mut(field).take().is_some()
    }

    /// Its ID is `id` from now on (the tasks and sprints that name it follow in the same change).
    pub fn rename(&mut self, id: ReleaseId) {
        self.id = id;
    }

    /// It is released, at `at`.
    pub fn release(&mut self, at: Instant) {
        self.state = Some(ReleaseState::Released);
        self.released_at = Some(at);
    }

    /// It is planned again: when it was released goes.
    pub fn plan_again(&mut self) {
        self.state = Some(ReleaseState::Planned);
        self.released_at = None;
        self.layout.forget("released_at");
    }

    /// It leaves the open releases, kept for the record.
    pub fn archive(&mut self) {
        self.state = Some(ReleaseState::Archived);
    }

    /// It is released by the merge of pull request `number` (at `url`, when its address is known), at `at`.
    pub fn release_by_pull_request(&mut self, number: i64, url: Option<&str>, at: Instant) {
        self.record_pull_request(number, url);
        self.release(at);
    }

    /// The pull request that released it is `number`, at `url` when its address is known.
    pub fn record_pull_request(&mut self, number: i64, url: Option<&str>) {
        self.pr = Some(PullRequestRef::new(number, url));
    }

    /// What sprints and tasks name it by, exactly as written (`1.0`, `Beta`).
    #[must_use]
    pub fn id(&self) -> &ReleaseId {
        &self.id
    }

    /// What people call it, when that isn't its ID.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Where it stands.
    #[must_use]
    pub fn state(&self) -> ReleaseState {
        self.state.unwrap_or(ReleaseState::Planned)
    }

    /// The day it is planned for (`YYYY-MM-DD`).
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        self.target.as_deref()
    }

    /// When it was released; none when that isn't a time.
    #[must_use]
    pub fn released_at(&self) -> Option<Instant> {
        self.released_at
    }

    /// The pull request that released it.
    #[must_use]
    pub fn pull_request(&self) -> Option<&PullRequestRef> {
        self.pr.as_ref()
    }

    /// The release for what atm serves and prints of it: as the task file has it, with its state said.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut served = self.to_stored();
        if !served.contains_key("state") {
            served.insert("state".into(), Value::String(self.state().name().into()));
        }
        Value::Object(served)
    }
}

impl Serialize for Release {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.to_value().serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
