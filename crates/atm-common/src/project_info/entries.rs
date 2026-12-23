//! The entries of the project's lists and the objects among its settings, each typed and read leniently, and written
//! back as the task file had it ([`crate::json_record`]).

use serde::{Deserialize, Serialize};
use serde_json::Number;

use crate::json_record::{Layout, json_record, lenient};
use crate::{Date, Instant, Kind};

/// An entry of one of the project's vocabularies (`meta.statuses`, `meta.types`, `meta.priorities`) or of its labels:
/// its ID, its label, a status's kind. The vocabulary's check says whether it is one it can use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct TermEntry {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    id: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    label: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Kind)]
    kind: Option<Kind>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(TermEntry, Serialize);

impl TermEntry {
    /// An entry with this ID and label, and a status's kind.
    #[must_use]
    pub fn new(id: &str, label: &str, kind: Option<Kind>) -> Self {
        Self {
            id: Some(id.to_string()),
            label: Some(label.to_string()),
            kind,
            layout: Layout::default(),
        }
    }

    /// Its ID, when it is a text.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Its label, when it is a text.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        self.label.as_deref()
    }

    /// Its kind, when it is one.
    #[must_use]
    pub fn kind(&self) -> Option<Kind> {
        self.kind
    }

    /// Its ID is `id`, where it was.
    pub fn set_id(&mut self, id: &str) {
        self.layout.forget("id");
        self.layout.place("id");
        self.id = Some(id.to_string());
    }

    /// Its label is `label`, where it was (after the rest, for an entry without one).
    pub fn set_label(&mut self, label: &str) {
        self.layout.forget("label");
        self.layout.place("label");
        self.label = Some(label.to_string());
    }
}

/// An entry of the project's labels (`meta.labels`): the label's ID alone, or an entry with its label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(untagged)]
pub enum LabelEntry {
    /// The label's ID, as text.
    Name(String),
    /// `{id, label?}`.
    Entry(Box<TermEntry>),
}

impl LabelEntry {
    /// The label's ID: the text, else the entry's `id`.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        match self {
            Self::Name(name) => Some(name),
            Self::Entry(entry) => entry.id(),
        }
    }

    /// The text the entry gives the label.
    #[must_use]
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Name(_) => None,
            Self::Entry(entry) => entry.label(),
        }
    }

    /// The label is `to` now: a text stays one, an entry keeps the rest of what it says.
    pub(crate) fn rename(&mut self, to: &str) {
        match self {
            Self::Name(name) => *name = to.to_string(),
            Self::Entry(entry) => entry.set_id(to),
        }
    }
}

/// What a task deleted for good leaves (`meta.deleted`): its stored ID (`null` for one without), its key, when and by
/// whom.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct Tombstone {
    #[serde(default, deserialize_with = "lenient")]
    #[specta(type = Option<String>)]
    id: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    key: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    by: Option<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(Tombstone, Serialize);

impl Tombstone {
    /// The tombstone of the task stored as `id` (none: it had no ID), shown as `key`, deleted at `at` by `by`.
    #[must_use]
    pub fn new(id: Option<&str>, key: &str, at: Instant, by: &str) -> Self {
        Self {
            id: id.map(String::from),
            key: Some(key.to_string()),
            at: Some(at),
            by: Some(by.to_string()),
            layout: Layout::default(),
        }
    }
}

/// Whether the project shows on the dashboard (`meta.dashboard`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct DashboardListing {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = bool)]
    pub(crate) listed: Option<bool>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(DashboardListing, Serialize);

/// When to suggest archiving, and how long finished tasks stay (`meta.archive`, DM-2): each number as the file writes
/// it, so it is said as written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct ArchivePolicy {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = f64)]
    pub(crate) threshold_kb: Option<Number>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = f64)]
    pub(crate) threshold_tasks: Option<Number>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = f64)]
    pub(crate) keep_days: Option<Number>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = bool)]
    pub(crate) auto: Option<bool>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(ArchivePolicy, Serialize);

/// A phase of a project from before sprints (`meta.phases`): its number and name, what `atm db migrate` makes a sprint
/// of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct LegacyPhase {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = i64)]
    id: Option<i64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    name: Option<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(LegacyPhase, Serialize);

impl LegacyPhase {
    /// Its number.
    #[must_use]
    pub fn id(&self) -> Option<i64> {
        self.id
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }
}

/// How long a claim lasts (`meta.lease_minutes`), as the file writes it: a number, a text of one, or `true` (one
/// minute).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(untagged)]
pub enum LeaseMinutes {
    /// A number.
    Number(#[specta(type = f64)] Number),
    /// A text, read as a number.
    Text(String),
    /// `true` is one minute, `false` none.
    Flag(bool),
}

impl LeaseMinutes {
    /// The minutes it says, when it says a number.
    #[must_use]
    pub fn minutes(&self) -> Option<f64> {
        match self {
            Self::Number(n) => n.as_f64(),
            Self::Text(text) => text.trim().parse().ok(),
            Self::Flag(flag) => Some(f64::from(u8::from(*flag))),
        }
    }
}

/// When the project's task data was made (`meta.created`): the day atm writes, or the time an earlier atm wrote.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(untagged)]
pub enum Creation {
    /// The day.
    Day(Date),
    /// The time, to the second.
    Time(Instant),
}
