//! A project's vocabulary as atm resolved it, for the dashboard (ATM-718): what `meta` defines with the defaults for
//! the rest, each list as atm uses it, so the dashboard never parses `meta` again. A tolerant read has left out what
//! doesn't work already, and says so in its problems.

use atm_common::project_info::Workflow;
use atm_common::vocabulary::{Status, Term, Vocabulary};
use atm_common::{Component, ProjectInfo};
use serde::Serialize;

/// A label a task may carry: `meta.labels`' entry, its text its ID when it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LabelTerm {
    pub id: String,
    pub label: String,
}

/// A component as the dashboard shows it: its label its ID when it has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ComponentTerm {
    pub id: String,
    pub label: String,
    pub paths: Vec<String>,
    /// Its own review mode, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review: Option<String>,
}

/// A named phase of a project from before sprints (`meta.phases`): what an unmigrated project calls it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamedPhase {
    pub id: i64,
    pub name: String,
}

/// The vocabulary the dashboard works with, served in this order.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VocabularyView {
    /// In order.
    pub statuses: Vec<Status>,
    pub types: Vec<Term>,
    /// Most urgent first.
    pub priorities: Vec<Term>,
    pub default_priority: String,
    /// In `meta`'s order; an entry without an ID is left out.
    pub labels: Vec<LabelTerm>,
    /// In order; one without an ID is left out.
    pub components: Vec<ComponentTerm>,
    /// The project's workflow with its defaults filled in; none without one (or with one atm refuses).
    pub workflow: Option<Workflow>,
    /// The project's review mode.
    pub review: String,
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
        review: vocab.review.clone(),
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

/// `meta.labels`: an entry is the label's ID, or `{id, label?}`; one without an ID is left out.
fn labels(info: &ProjectInfo) -> Vec<LabelTerm> {
    info.labels()
        .filter_map(|entry| {
            let id = entry.id().filter(|id| !id.is_empty())?;
            let label = entry.label().filter(|l| !l.is_empty()).unwrap_or(id);
            Some(LabelTerm {
                id: id.to_string(),
                label: label.to_string(),
            })
        })
        .collect()
}

/// The components as the dashboard shows them.
fn components(list: &[Component]) -> Vec<ComponentTerm> {
    list.iter()
        .map(|c| ComponentTerm {
            id: c.id().to_string(),
            label: c
                .label()
                .filter(|l| !l.is_empty())
                .unwrap_or(c.id().as_str())
                .to_string(),
            paths: c.paths().map(String::from).collect(),
            review: c.review().map(String::from),
        })
        .collect()
}

#[cfg(test)]
mod tests;
