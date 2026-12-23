//! A project's vocabulary as atm resolved it, for the dashboard (ATM-718): what `meta` defines with the defaults for
//! the rest, each list as atm uses it, so the dashboard never parses `meta` again. A tolerant read has left out what
//! doesn't work already, and says so in its problems.

use atm_common::project_info::Workflow;
use atm_common::vocabulary::{Status, Term, Vocabulary};
use atm_common::{Component, ComponentId, Label, PriorityId, ProjectInfo, ReviewMode, TypeId};
use serde::Serialize;

/// A label a task may carry: `meta.labels`' entry, its text its ID when it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct LabelTerm {
    pub id: Label,
    pub label: String,
}

/// A component as the dashboard shows it: its label its ID when it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ComponentTerm {
    pub id: ComponentId,
    pub label: String,
    /// Its paths' globs, as `meta.components` writes them.
    pub paths: Vec<String>,
    /// Its own review mode, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = ReviewMode)]
    pub review: Option<ReviewMode>,
}

/// A named phase of a project from before sprints (`meta.phases`): what an unmigrated project calls it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct NamedPhase {
    pub id: i64,
    pub name: String,
}

/// The vocabulary the dashboard works with, served in this order.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct VocabularyView {
    /// In order.
    pub statuses: Vec<Status>,
    pub types: Vec<Term<TypeId>>,
    /// Most urgent first.
    pub priorities: Vec<Term<PriorityId>>,
    pub default_priority: PriorityId,
    /// In `meta`'s order; an entry without an ID is left out.
    pub labels: Vec<LabelTerm>,
    /// In order; one without an ID is left out.
    pub components: Vec<ComponentTerm>,
    /// The project's workflow with its defaults filled in; none without one (or with one atm refuses).
    pub workflow: Option<Workflow>,
    /// The project's review mode.
    pub review: ReviewMode,
    pub phases: Vec<NamedPhase>,
}

/// The project's vocabulary `vocab`, with what only its settings hold (its labels, workflow and phases).
#[must_use]
pub fn served(vocab: &Vocabulary, info: &ProjectInfo) -> VocabularyView {
    VocabularyView {
        statuses: vocab.statuses.clone(),
        types: vocab.types.clone(),
        priorities: vocab.priorities.clone(),
        default_priority: vocab.default_priority.clone(),
        labels: labels(info),
        components: components(&vocab.components),
        workflow: info.workflow().ok().flatten(),
        review: vocab.review,
        phases: phases(info),
    }
}

/// The phases' names (`meta.phases`, `{id, name}` with a number and a text), from before phases were sprints.
fn phases(info: &ProjectInfo) -> Vec<NamedPhase> {
    info.phases()
        .filter_map(|p| {
            let name = p.name().filter(|n| !n.is_empty())?;
            Some(NamedPhase {
                id: p.id()?,
                name: name.to_string(),
            })
        })
        .collect()
}

/// `meta.labels`: an entry is the label's ID, or `{id, label?}`; one without an ID (or with one that isn't a label)
/// is left out.
fn labels(info: &ProjectInfo) -> Vec<LabelTerm> {
    info.labels()
        .filter_map(|entry| {
            let given = entry.id()?;
            let id = Label::parse(given).ok()?;
            let label = entry.label().filter(|l| !l.is_empty()).unwrap_or(given);
            Some(LabelTerm {
                id,
                label: label.to_string(),
            })
        })
        .collect()
}

/// The components as the dashboard shows them.
fn components(list: &[Component]) -> Vec<ComponentTerm> {
    list.iter()
        .map(|c| ComponentTerm {
            id: c.id().clone(),
            label: c
                .label()
                .filter(|l| !l.is_empty())
                .unwrap_or(c.id().as_str())
                .to_string(),
            paths: c.paths().map(String::from).collect(),
            review: c.review(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
