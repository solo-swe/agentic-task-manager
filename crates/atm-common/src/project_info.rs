//! A project's settings (ATM-934), the task file's `meta`: its ID and name, its key with the earlier ones, its
//! counters, its vocabularies, workflow, sprints, releases and components, its archive settings and logo. Each one
//! typed and read leniently, and the whole written back as the file had it ([`crate::json_record`]): a setting of the
//! wrong type reads as absent and is kept as the file has it until it is set, and one this atm doesn't know is kept in
//! its place. What a setting may be is the vocabulary's to check ([`crate::Vocabulary::of_info`]); the record reads
//! and changes them ([`crate::ProjectRecord`]).

use serde::{Deserialize, Serialize};

use crate::ids::{ProjectKey, ProjectUid};
use crate::json_record::{
    Layout, json_record, lenient, lenient_each, lenient_list, lenient_object,
};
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

/// The project's settings, as the task file's `meta` has them. Its TypeScript type has the settings it types; one it
/// doesn't is written back but never typed. An entry of a list that isn't one reads as none, and is served as the file
/// has it: its type says `null` there.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct ProjectInfo {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ProjectUid)]
    pub(crate) id: Option<ProjectUid>,
    /// Its name.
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
    /// The task file's format (ADR-007 §6).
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
    /// The collection the file holds (ADR-019); none: `tasks`.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Collection)]
    pub(crate) collection: Option<Collection>,
    /// The earlier prefixes, oldest first: text, as a prefix from before task keys (`T`) needn't be a key.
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
    /// The host's kind when its address doesn't say (a self-hosted server): `github`, `gitlab`, `bitbucket` or
    /// `gitea`, for the dashboard's links.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) repository_type: Option<String>,
    /// The image's path, relative to the project: checked where it is read.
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
    /// How many tasks the archive holds.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = u64)]
    pub(crate) archived: Option<u64>,
    /// On an archive's record: when tasks were last moved into it.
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
    /// Each in its place, none for one that isn't a phase.
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<LegacyPhase>>)]
    pub(crate) phases: Option<Vec<Option<LegacyPhase>>>,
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
    /// The vocabularies' entries, each in its place (none for one that isn't an object), for the check to name the
    /// first it can't use.
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<TermEntry>>)]
    pub(crate) statuses: Option<Vec<Option<TermEntry>>>,
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<TermEntry>>)]
    pub(crate) types: Option<Vec<Option<TermEntry>>>,
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<TermEntry>>)]
    pub(crate) priorities: Option<Vec<Option<TermEntry>>>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) default_priority: Option<String>,
    /// Each in its place, none for an entry that isn't a sprint (no name, or one a sprint can't have): the list is
    /// written back as the file had it while it reads the same.
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<Sprint>>)]
    pub(crate) sprints: Option<Vec<Option<Sprint>>>,
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<Release>>)]
    pub(crate) releases: Option<Vec<Option<Release>>>,
    #[serde(
        default,
        deserialize_with = "lenient_each",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Vec<Option<Component>>)]
    pub(crate) components: Option<Vec<Option<Component>>>,
    /// How new sprints are named.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) sprint_names: Option<String>,
    /// The project's review mode.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    pub(crate) review: Option<String>,
    #[serde(skip)]
    pub(crate) layout: Layout,
}

json_record!(ProjectInfo, Serialize);

/// `slot`, the setting `name`, is `value` now, in its place (after the others for one the settings didn't have).
pub(crate) fn put<T>(slot: &mut Option<T>, layout: &mut Layout, name: &str, value: T) {
    layout.forget(name);
    layout.place(name);
    *slot = Some(value);
}

/// What can be done to a setting by its name: removed, taken from other settings, compared with theirs. Every setting
/// the settings type is listed here; one they don't type is only in their layout.
macro_rules! by_name {
    ($($field:ident),* $(,)?) => {
        impl ProjectInfo {
            /// The setting `name` goes, typed or kept as the file had it. Whether the settings had it.
            pub(crate) fn remove(&mut self, name: &str) -> bool {
                let typed = match name {
                    $(stringify!($field) => self.$field.take().is_some(),)*
                    _ => false,
                };
                self.layout.remove(name) || typed
            }

            /// The setting `name` is `given`'s, as they have it (typed, or as their file had it), after the others
            /// when these settings didn't have it.
            pub(crate) fn adopt(&mut self, given: &Self, name: &str) {
                match name {
                    $(stringify!($field) => self.$field.clone_from(&given.$field),)*
                    _ => {}
                }
                self.layout.adopt(&given.layout, name);
            }

            /// Whether the setting `name` is the same in `other` (as each has it, typed or as its file had it).
            pub(crate) fn same_as(&self, other: &Self, name: &str) -> bool {
                let typed = match name {
                    $(stringify!($field) => self.$field == other.$field,)*
                    _ => true,
                };
                typed && self.layout.refused(name) == other.layout.refused(name)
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
    /// Whether the settings say nothing: none typed, none kept as the file had them.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.layout
            .writes_nothing(Self::serialize(self, serde_json::value::Serializer))
    }

    /// The names of the settings, in the file's order, then those set since.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.layout.names()
    }

    /// Settings giving the project's name only: a project set up in a folder, named after it.
    #[must_use]
    pub fn named(name: &str) -> Self {
        let mut info = Self::default();
        put(
            &mut info.project,
            &mut info.layout,
            "project",
            name.to_owned(),
        );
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
        if !self.names().any(|name| name == "review") {
            put(
                &mut self.review,
                &mut self.layout,
                "review",
                mode.to_owned(),
            );
        }
        self
    }

    /// A key they give that isn't a project key (ADR-007 §2), quoted as given.
    #[must_use]
    pub fn malformed_key(&self) -> Option<String> {
        self.malformed_fields()
            .into_iter()
            .find(|field| field.name() == "key")
            .map(|field| field.held())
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
            put(
                &mut self.collection,
                &mut self.layout,
                "collection",
                collection,
            );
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
        self.phases.iter().flatten().flatten()
    }

    /// The statuses' entries, in the file's order: none for one that isn't an object.
    pub fn status_entries(&self) -> impl Iterator<Item = Option<&TermEntry>> {
        self.statuses.iter().flatten().map(Option::as_ref)
    }

    /// The sprints' entries, in the file's order: none for one that isn't a sprint.
    pub fn sprint_entries(&self) -> impl Iterator<Item = Option<&Sprint>> {
        self.sprints.iter().flatten().map(Option::as_ref)
    }

    /// The releases' entries, in the file's order: none for one that isn't a release.
    pub fn release_entries(&self) -> impl Iterator<Item = Option<&Release>> {
        self.releases.iter().flatten().map(Option::as_ref)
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
