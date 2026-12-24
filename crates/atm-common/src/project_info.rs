use serde::{Deserialize, Serialize};

use crate::ids::{ProjectKey, ProjectUid};
use crate::json_record::{lenient, lenient_list, lenient_object};
use crate::{Collection, Component, Instant, Release, Sprint};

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
pub struct ProjectInfo {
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
    #[specta(type = Vec<LegacyPhase>)]
    pub(crate) phases: Option<Vec<LegacyPhase>>,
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
    #[specta(type = Vec<Sprint>)]
    pub(crate) sprints: Option<Vec<Sprint>>,
    #[serde(
        default,
        deserialize_with = "lenient_list",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Release>)]
    pub(crate) releases: Option<Vec<Release>>,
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
}

pub(crate) fn put<T>(slot: &mut Option<T>, value: T) {
    *slot = Some(value);
}

macro_rules! by_name {
    ($($field:ident),* $(,)?) => {
        impl ProjectInfo {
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
    phases,
    labels,
    deleted,
    workflow,
    statuses,
    types,
    priorities,
    default_priority,
    sprints,
    releases,
    components,
    sprint_names,
    review,
);

impl ProjectInfo {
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

    /// The phases from before sprints, in the file's order: each entry that is an object.
    pub fn phases(&self) -> impl Iterator<Item = &LegacyPhase> {
        self.phases.iter().flatten()
    }

    /// The statuses' entries, in the file's order.
    pub fn status_entries(&self) -> impl Iterator<Item = &TermEntry> {
        self.statuses.iter().flatten()
    }

    /// The sprints' entries, in the file's order.
    pub fn sprint_entries(&self) -> impl Iterator<Item = &Sprint> {
        self.sprints.iter().flatten()
    }

    /// The releases' entries, in the file's order.
    pub fn release_entries(&self) -> impl Iterator<Item = &Release> {
        self.releases.iter().flatten()
    }

    /// The same settings without their statuses, sprints and releases: what a store that keeps each of those on its
    /// own (the sidedb store's items) keeps as the project's.
    #[must_use]
    pub fn without_listed(&self) -> Self {
        let mut rest = self.clone();
        for listed in ["statuses", "sprints", "releases"] {
            rest.remove(listed);
        }
        rest
    }
}

#[cfg(test)]
mod tests;
