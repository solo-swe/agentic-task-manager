//! A project's task store holds collections (ADR-019, docs/inbox-as-tasks-design.md §2): each with its statuses, its
//! key, its own numbers and its policy. Two are fixed in code: `tasks`, the project's work, and `inbox`, what a person
//! noted for later. The policy is the one place that says what applies to a collection: a rule asks it, never "is this
//! the inbox".

use serde::{Deserialize, Serialize};

use crate::{Kind, Result, StatusId};

/// A collection of the task store; a task belongs to one, for good. Stored by its name (a task file's
/// `meta.collection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum Collection {
    /// The project's work: its vocabulary, every feature on.
    #[default]
    Tasks,
    /// What a person noted for later, until triage makes tasks of it or discards it.
    Inbox,
}

/// What the rules turn on or off, by collection. Served by its snake-case name, for the dashboard to show what applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    /// Claims, workers, leases and the loop (`atm loop next`).
    Claims,
    /// Sprints and releases.
    Sprints,
    /// Code reviews and review modes.
    Reviews,
    /// A type and a priority on each task.
    TypesAndPriorities,
}

/// Who may do something to a collection's tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessType {
    /// Anyone, an agent or a person, as the other rules allow.
    Anyone,
    /// A person only, never an agent.
    PersonOnly,
}

/// When a task's definition may change, by its status's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditWindow {
    /// Whatever its status, a finished task too.
    Always,
    /// While it is open: never once it is finished (done or skipped).
    WhileOpen,
}

/// What applies to a collection (the design's §2.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Policy {
    features: &'static [Feature],
    /// Who adds a task to it here: an agent may still add to another project's inbox, recorded as `from_project`
    pub add: AccessType,
    /// Who changes a task's definition
    pub edit: AccessType,
    /// When it may be changed
    pub edit_window: EditWindow,
    /// Who takes a skipped task back
    pub restore: AccessType,
    /// Who writes in a task's conversation (docs/inbox-as-tasks-design.md §4.1): anyone in both, as an inbox item's
    /// thread has always been (an agent writes in one only in a triage session with the user: the triage skill's rule)
    pub comment: AccessType,
}

const EVERY_FEATURE: &[Feature] = &[
    Feature::Claims,
    Feature::Sprints,
    Feature::Reviews,
    Feature::TypesAndPriorities,
];

/// The inbox's statuses, fixed: its own words, each of the kind atm's rules key on.
const INBOX_STATUSES: [(&str, &str, Kind); 3] = [
    ("created", "Created", Kind::Todo),
    ("injected", "Injected", Kind::Done),
    ("discarded", "Discarded", Kind::Skipped),
];

impl Policy {
    /// Whether `feature` applies to the collection.
    #[must_use]
    pub fn has(&self, feature: Feature) -> bool {
        self.features.contains(&feature)
    }

    /// Every feature that applies to the collection.
    #[must_use]
    pub fn features(&self) -> &'static [Feature] {
        self.features
    }
}

impl Feature {
    /// What it is, in a refusal's words.
    #[must_use]
    pub fn shown(self) -> &'static str {
        match self {
            Self::Claims => "claims or the loop",
            Self::Sprints => "sprints or releases",
            Self::Reviews => "code reviews",
            Self::TypesAndPriorities => "types or priorities",
        }
    }
}

impl Collection {
    /// Every collection, `tasks` first.
    pub const ALL: [Self; 2] = [Self::Tasks, Self::Inbox];

    /// Its name, as a command's `--collection` and a route's `?collection=` take it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Tasks => "tasks",
            Self::Inbox => "inbox",
        }
    }

    /// The collection called `name`.
    ///
    /// # Errors
    /// `Invalid` for a name that is none of them, naming those there are.
    pub fn named(name: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|c| c.name() == name)
            .ok_or_else(|| {
                crate::Error::Invalid(format!("{name:?} isn't a collection (tasks, inbox)"))
            })
    }

    /// What applies to it.
    #[must_use]
    pub fn policy(self) -> Policy {
        match self {
            Self::Tasks => Policy {
                features: EVERY_FEATURE,
                add: AccessType::Anyone,
                edit: AccessType::Anyone,
                edit_window: EditWindow::Always,
                restore: AccessType::Anyone,
                comment: AccessType::Anyone,
            },
            Self::Inbox => Policy {
                features: &[],
                add: AccessType::PersonOnly,
                edit: AccessType::PersonOnly,
                edit_window: EditWindow::WhileOpen,
                restore: AccessType::PersonOnly,
                comment: AccessType::Anyone,
            },
        }
    }

    /// Nothing when `feature` applies to it (its policy's); otherwise the refusal every rule gives.
    ///
    /// # Errors
    /// `Refused`, naming the collection and the feature: `the inbox has no sprints or releases`.
    pub fn require(self, feature: Feature) -> Result<()> {
        if self.policy().has(feature) {
            return Ok(());
        }
        Err(crate::Error::Refused(format!(
            "the {} has no {}",
            self.name(),
            feature.shown()
        )))
    }

    /// Nothing when `who` may do what `allowed` says; otherwise the refusal (`what` the act, as a refusal names it).
    ///
    /// # Errors
    /// `Refused` for an agent where a person only may.
    pub fn require_person(
        self,
        allowed: AccessType,
        who: Option<&crate::Actor>,
        what: &str,
    ) -> Result<()> {
        if allowed == AccessType::PersonOnly && who.is_some_and(crate::Actor::is_agent) {
            return Err(crate::Error::Refused(format!(
                "only a person may {what} in the {}",
                self.name()
            )));
        }
        Ok(())
    }

    /// Nothing when a task whose status is of `kind` may be edited, by the policy's window; otherwise the refusal.
    ///
    /// # Errors
    /// `Refused` for a finished task of a collection edited only while open.
    pub fn require_editable(self, kind: Option<crate::Kind>) -> Result<()> {
        let finished = matches!(kind, Some(crate::Kind::Done | crate::Kind::Skipped));
        if finished && self.policy().edit_window == EditWindow::WhileOpen {
            return Err(crate::Error::Refused(format!(
                "a task of the {} is edited only while it is open",
                self.name()
            )));
        }
        Ok(())
    }

    /// What its keys add after the project's key (`ATM-IN-56`); none for the project's tasks (`ATM-1167`).
    #[must_use]
    pub fn key_infix(self) -> Option<&'static str> {
        match self {
            Self::Tasks => None,
            Self::Inbox => Some("IN"),
        }
    }

    /// The collection whose keys add `infix` (any case); none for text no collection adds.
    #[must_use]
    pub fn of_key_infix(infix: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|collection| {
            collection
                .key_infix()
                .is_some_and(|own| own.eq_ignore_ascii_case(infix))
        })
    }

    /// Its statuses when they are fixed, in order, each with its label and kind; none for `tasks`, whose statuses are
    /// the project's vocabulary.
    ///
    /// # Panics
    /// Never: the inbox's statuses are IDs (its tests read them).
    #[must_use]
    pub fn fixed_statuses(self) -> Option<Vec<crate::vocabulary::Status>> {
        match self {
            Self::Tasks => None,
            Self::Inbox => Some(
                INBOX_STATUSES
                    .iter()
                    .map(|(id, label, kind)| crate::vocabulary::Status {
                        id: StatusId::parse(id).expect("the inbox's statuses are IDs"),
                        label: (*label).to_string(),
                        kind: *kind,
                    })
                    .collect(),
            ),
        }
    }
}

#[cfg(test)]
mod tests;
