use serde::{Deserialize, Serialize};

use crate::ids::{ProjectKey, ProjectUid};
use crate::json_record::{lenient, lenient_list, lenient_object};
use crate::record_version::VersionSlot;
use crate::{Collection, Component, Instant, RecordVersion};

mod entries;
mod workflow;

pub use entries::{
    ArchivePolicy, Creation, DashboardListing, LabelEntry, LeaseMinutes, LegacyPhase, TermEntry,
    Tombstone,
};
pub use workflow::{
    BASE_BRANCH_RULE, Branches, DEFAULT_COMMIT_TEMPLATE, TrailerRequirement, TrailerRule, Workflow,
    WorkflowType, base_refusal,
};

/// The project's settings, as the task file's `meta` has them. An entry of a list that isn't one reads as none: its
/// type says `null` there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Project {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ProjectUid)]
    pub(crate) id: Option<ProjectUid>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    #[expect(
        clippy::struct_field_names,
        reason = "a setting's field is named as its key in meta"
    )]
    pub(crate) project: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) description: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Creation)]
    pub(crate) created: Option<Creation>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u64)]
    pub(crate) format: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ProjectKey)]
    pub(crate) key: Option<ProjectKey>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Collection)]
    pub(crate) collection: Option<Collection>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<String>)]
    pub(crate) key_history: Option<Vec<String>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u64)]
    pub(crate) next_number: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = i64)]
    pub(crate) next_id: Option<i64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) repository: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) repository_type: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) logo: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = DashboardListing)]
    pub(crate) dashboard: Option<DashboardListing>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = LeaseMinutes)]
    pub(crate) lease_minutes: Option<LeaseMinutes>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u64)]
    pub(crate) archived: Option<u64>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    pub(crate) archived_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ArchivePolicy)]
    pub(crate) archive: Option<ArchivePolicy>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<LabelEntry>)]
    pub(crate) labels: Option<Vec<LabelEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Tombstone>)]
    pub(crate) deleted: Option<Vec<Tombstone>>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Workflow)]
    pub(crate) workflow: Option<Workflow>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TermEntry>)]
    pub(crate) statuses: Option<Vec<TermEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TermEntry>)]
    pub(crate) types: Option<Vec<TermEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<TermEntry>)]
    pub(crate) priorities: Option<Vec<TermEntry>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) default_priority: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Component>)]
    pub(crate) components: Option<Vec<Component>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) sprint_names: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) review: Option<String>,
    #[serde(rename = "read_version", default, skip_serializing)]
    #[specta(skip)]
    pub(crate) version: VersionSlot,
}

pub(crate) fn put<T>(slot: &mut Option<T>, value: T) {
    *slot = Some(value);
}

macro_rules! by_name {
    ($($field:ident),* $(,)?) => {
        impl Project {
            /// The setting `name` goes. Whether the settings had it.
            pub(crate) fn remove(&mut self, name: &str) -> bool {
                match name {
                    $(stringify!($field) => self.$field.take().is_some(),)*
                    _ => false,
                }
            }

            /// The setting `name` is `given`'s, as they have it.
            pub(crate) fn adopt(&mut self, given: &Self, name: &str) {
                match name {
                    $(stringify!($field) => self.$field.clone_from(&given.$field),)*
                    _ => {}
                }
            }

            /// Whether the setting `name` is the same in `other`.
            pub(crate) fn same_as(&self, other: &Self, name: &str) -> bool {
                match name {
                    $(stringify!($field) => self.$field == other.$field,)*
                    _ => true,
                }
            }

            /// The names of the settings they have, in the order the settings type declares them.
            pub fn names(&self) -> impl Iterator<Item = &'static str> {
                [$((stringify!($field), self.$field.is_some())),*]
                    .into_iter()
                    .filter_map(|(name, held)| held.then_some(name))
            }
        }
    };
}

by_name!(
    id,
    project,
    description,
    created,
    format,
    key,
    collection,
    key_history,
    next_number,
    next_id,
    repository,
    repository_type,
    logo,
    dashboard,
    lease_minutes,
    archived,
    archived_at,
    archive,
    labels,
    deleted,
    workflow,
    statuses,
    types,
    priorities,
    default_priority,
    components,
    sprint_names,
    review,
);

crate::record_fields::record_fields!(
    Project, ProjectField {
        Id => id,
        Project => project,
        Description => description,
        Created => created,
        Format => format,
        Key => key,
        Collection => collection,
        KeyHistory => key_history,
        NextNumber => next_number,
        NextId => next_id,
        Repository => repository,
        RepositoryType => repository_type,
        Logo => logo,
        Dashboard => dashboard,
        LeaseMinutes => lease_minutes,
        Archived => archived,
        ArchivedAt => archived_at,
        Archive => archive,
        Labels => labels,
        Deleted => deleted,
        Workflow => workflow,
        Statuses => statuses,
        Types => types,
        Priorities => priorities,
        DefaultPriority => default_priority,
        Components => components,
        SprintNames => sprint_names,
        Review => review,
    }
    stamps []
);

impl Project {
    /// The version its store gave when they were read, which a write of them names; none when they weren't read from
    /// a store that keeps versions.
    #[must_use]
    pub fn version(&self) -> Option<&RecordVersion> {
        self.version.get()
    }

    /// Whether the settings say nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names().next().is_none()
    }

    /// Settings giving the project's name only: a project set up in a folder, named after it.
    #[must_use]
    pub fn named(name: &str) -> Self {
        let mut info = Self::default();
        put(&mut info.project, name.to_owned());
        info
    }

    /// The same without an ID: a setup file's isn't taken, as atm gives each project its own.
    #[must_use]
    pub fn without_id(mut self) -> Self {
        self.remove("id");
        self
    }

    /// The same with the review mode `mode`, unless they name one.
    #[must_use]
    pub fn with_review_unless_named(mut self, mode: &str) -> Self {
        if self.review.is_none() {
            put(&mut self.review, mode.to_owned());
        }
        self
    }

    /// The project's workflow with its defaults filled in, or none when it has none.
    ///
    /// # Errors
    /// When it is set but isn't one atm can follow.
    pub fn workflow(&self) -> crate::Result<Option<Workflow>> {
        crate::vocabulary::check_workflow(self)?;
        Ok(self.workflow.as_ref().map(Workflow::with_defaults))
    }

    /// The collection the file holds: `tasks` when it says none, or one this atm can't read (ADR-019).
    #[must_use]
    pub fn collection(&self) -> Collection {
        self.collection.unwrap_or_default()
    }

    /// The same, holding `collection` (`tasks` writes no setting).
    #[must_use]
    pub fn of_collection(mut self, collection: Collection) -> Self {
        if collection == Collection::Tasks {
            self.remove("collection");
        } else {
            put(&mut self.collection, collection);
        }
        self
    }

    /// The same without a next number.
    #[must_use]
    pub fn without_next_number(mut self) -> Self {
        self.remove("next_number");
        self
    }

    /// The settings of `collection` while it has none of its own (ADR-019): its collection, with these settings' format
    /// and key, as they have them.
    #[must_use]
    pub fn for_collection(&self, collection: Collection) -> Self {
        let mut info = Self::default().of_collection(collection);
        for name in ["format", "key"] {
            if self.names().any(|held| held == name) {
                info.adopt(self, name);
            }
        }
        info
    }

    /// The labels, in the file's order: each entry that is a text or an object (one that is neither is no label).
    pub fn labels(&self) -> impl Iterator<Item = &LabelEntry> {
        self.labels.iter().flatten()
    }

    /// The statuses' entries, in the file's order.
    pub fn status_entries(&self) -> impl Iterator<Item = &TermEntry> {
        self.statuses.iter().flatten()
    }

    /// They become the project `id`'s: what a project without an ID gains the first time atm writes it.
    pub fn set_id(&mut self, id: ProjectUid) {
        put(&mut self.id, id);
    }

    #[must_use]
    pub fn id(&self) -> Option<&ProjectUid> {
        self.id.as_ref()
    }

    /// The task data's format (ADR-007 §6): `format`, [`crate::ids::LEGACY_FORMAT`] without one. None when it is
    /// under 1.
    #[must_use]
    pub fn format(&self) -> Option<u64> {
        Some(self.format.unwrap_or(crate::ids::LEGACY_FORMAT)).filter(|n| *n >= 1)
    }

    /// Whether tasks are stored by UUID and shown by key (ADR-007).
    #[must_use]
    pub fn keys_format(&self) -> bool {
        self.format() == Some(crate::ids::KEYS_FORMAT)
    }

    /// The project's short name (`key`), if it has one.
    #[must_use]
    pub fn key(&self) -> Option<&ProjectKey> {
        self.key.as_ref()
    }

    /// The project's earlier short names, oldest first, whose keys still find their tasks (`key_history`).
    pub fn key_history(&self) -> impl Iterator<Item = &str> {
        self.key_history.iter().flatten().map(String::as_str)
    }

    /// The workflow as the project sets it, without the defaults; none when none is set.
    #[must_use]
    pub fn own_workflow(&self) -> Option<&Workflow> {
        self.workflow.as_ref()
    }

    /// What people call the project (`project`).
    #[must_use]
    pub fn project_name(&self) -> Option<&str> {
        self.project.as_deref()
    }

    /// Whether the project shows on the dashboard: unless it opted out (`dashboard.listed` is false).
    #[must_use]
    pub fn on_dashboard(&self) -> bool {
        self.dashboard.as_ref().and_then(|d| d.listed) != Some(false)
    }

    /// What the project is, in a line or two (`description`).
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// When the project's task data was made (`created`), when it says it to the second (an earlier atm wrote the
    /// time; atm writes the day, which says no time).
    #[must_use]
    pub fn created_at(&self) -> Option<Instant> {
        match self.created {
            Some(Creation::Time(at)) => Some(at),
            Some(Creation::Day(_)) | None => None,
        }
    }

    /// The repository's web address (`repository`), when one is set.
    #[must_use]
    pub fn repository(&self) -> Option<&str> {
        self.repository
            .as_deref()
            .filter(|address| !address.is_empty())
    }

    /// The image `logo` names, relative to the project: the path is checked where it is read.
    #[must_use]
    pub fn logo(&self) -> Option<&str> {
        self.logo.as_deref()
    }

    /// The project's lease length in minutes: `lease_minutes` when it is a positive number (or a text of one), at
    /// most a year (ATM-666, audit L9); [`crate::project_record::DEFAULT_LEASE_MINUTES`] otherwise (ATM-1191: a value of another type
    /// reads as none).
    #[must_use]
    pub fn lease_minutes(&self) -> f64 {
        use crate::project_record::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};
        self.lease_minutes
            .as_ref()
            .map_or(Some(DEFAULT_LEASE_MINUTES), LeaseMinutes::minutes)
            .filter(|m| m.is_finite() && *m > 0.0)
            .map_or(DEFAULT_LEASE_MINUTES, |m| m.min(MAX_LEASE_MINUTES))
    }

    /// How many days a finished task stays before it is archived, as the project writes the number
    /// (`archive.keep_days`).
    #[must_use]
    pub fn keep_days(&self) -> Option<&serde_json::Number> {
        self.archive.as_ref().and_then(|a| a.keep_days.as_ref())
    }

    /// Whether the project lists `label` among its labels (`labels`).
    #[must_use]
    pub fn defines_label(&self, label: &crate::ids::Label) -> bool {
        self.labels().any(|e| e.id() == Some(label.as_str()))
    }

    /// The text `labels` gives `label` (e.g. "Dashboard" for dashboard).
    #[must_use]
    pub fn label_text(&self, label: &crate::ids::Label) -> Option<&str> {
        self.labels()
            .find(|e| e.id() == Some(label.as_str()))?
            .label()
    }

    /// The same settings without their statuses: what a store that keeps each status on its own keeps as the
    /// project's.
    #[must_use]
    pub fn without_statuses(&self) -> Self {
        let mut rest = self.clone();
        rest.remove("statuses");
        rest
    }
}

#[cfg(test)]
mod tests;
