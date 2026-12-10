//! A release of the project (`meta.releases`, docs/sprints-and-releases-design.md §3.3): what sprints and tasks
//! deliver to. A [`Release`] is one the project's vocabulary checked, so its ID is a short ID, its state one of the
//! three, its target a date and its name and release time texts; it owns its stored object, which a served view is
//! made of ([`Release::to_value`]).

use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::Instant;

/// Where a release stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// A release as the project's vocabulary checked it, kept as the file has it: one without a state is planned, and
/// says so where it is served, not in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    fields: Map<String, Value>,
}

impl Release {
    /// The release a checked `meta.releases` entry is: the vocabulary's to make, once the entry passed its checks.
    pub(crate) fn checked(fields: Map<String, Value>) -> Self {
        Self { fields }
    }

    /// A new release `id`, planned. Whether the ID may be used is the releases' rules' to check, and the vocabulary's
    /// when the project is read again.
    #[must_use]
    pub fn planned(id: &str) -> Self {
        let mut fields = Map::new();
        fields.insert("id".into(), Value::String(id.into()));
        fields.insert("state".into(), Value::String("planned".into()));
        Self { fields }
    }

    /// The entry as the task file keeps it.
    pub(crate) fn stored(&self) -> &Map<String, Value> {
        &self.fields
    }

    fn put(&mut self, field: &str, value: &str) {
        self.fields
            .insert(field.into(), Value::String(value.into()));
    }

    /// The field becomes `value`. Whether that changed it.
    pub fn set(&mut self, field: ReleaseField, value: &str) -> bool {
        if self.text(field.name()) == Some(value) {
            return false;
        }
        self.put(field.name(), value);
        true
    }

    /// The field goes. Whether the release had it.
    pub fn unset(&mut self, field: ReleaseField) -> bool {
        self.fields.shift_remove(field.name()).is_some()
    }

    /// Its ID is `id` from now on (the tasks and sprints that name it follow in the same change).
    pub fn rename(&mut self, id: &str) {
        self.put("id", id);
    }

    /// It is released, at `at`.
    pub fn release(&mut self, at: Instant) {
        self.put("state", "released");
        self.put("released_at", &at.to_string());
    }

    /// It is planned again: when it was released goes.
    pub fn plan_again(&mut self) {
        self.put("state", "planned");
        self.fields.shift_remove("released_at");
    }

    /// It leaves the open releases, kept for the record.
    pub fn archive(&mut self) {
        self.put("state", "archived");
    }

    /// It is released by the merge of pull request `number` (at `url`, when its address is known), at `at`.
    pub fn release_by_pull_request(&mut self, number: i64, url: Option<&str>, at: Instant) {
        self.put("state", "released");
        self.record_pull_request(number, url);
        self.put("released_at", &at.to_string());
    }

    /// The pull request that released it is `number`, at `url` when its address is known.
    pub fn record_pull_request(&mut self, number: i64, url: Option<&str>) {
        let mut record = Map::new();
        record.insert("number".into(), Value::from(number));
        if let Some(url) = url {
            record.insert("url".into(), Value::String(url.into()));
        }
        self.fields.insert("pr".into(), Value::Object(record));
    }

    fn text(&self, field: &str) -> Option<&str> {
        self.fields.get(field).and_then(Value::as_str)
    }

    /// What sprints and tasks name it by, exactly as written (`1.0`, `Beta`).
    #[must_use]
    pub fn id(&self) -> &str {
        self.text("id").unwrap_or_default()
    }

    /// What people call it, when that isn't its ID.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.text("name")
    }

    /// Where it stands.
    #[must_use]
    pub fn state(&self) -> ReleaseState {
        match self.text("state") {
            Some("released") => ReleaseState::Released,
            Some("archived") => ReleaseState::Archived,
            _ => ReleaseState::Planned,
        }
    }

    /// The day it is planned for (`YYYY-MM-DD`).
    #[must_use]
    pub fn target(&self) -> Option<&str> {
        self.text("target")
    }

    /// When it was released; none when that isn't a time.
    #[must_use]
    pub fn released_at(&self) -> Option<Instant> {
        self.text("released_at").and_then(Instant::parse)
    }

    /// The pull request that released it (`{number, url}`), as stored.
    #[must_use]
    pub fn pull_request(&self) -> Option<&Map<String, Value>> {
        self.fields.get("pr").and_then(Value::as_object)
    }

    /// The release for what atm serves and prints of it: as the task file has it, with its state said.
    #[must_use]
    pub fn to_value(&self) -> Value {
        let mut served = self.fields.clone();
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
