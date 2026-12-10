//! A project's vocabulary as atm resolved it, for the dashboard (ATM-718): what `meta` defines with the defaults for
//! the rest, each list as atm uses it, so the dashboard never parses `meta` again. A tolerant read has left out what
//! doesn't work already, and says so in its problems.

use atm_common::Component;
use atm_common::vocabulary::{Status, Term, Vocabulary, workflow_of};
use serde::Serialize;
use serde_json::{Map, Value};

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
    pub workflow: Option<Map<String, Value>>,
    /// The project's review mode.
    pub review: String,
    pub phases: Vec<NamedPhase>,
}

/// The project's vocabulary `vocab`, with what only `meta` holds (its labels, workflow and phases).
#[must_use]
pub fn served(vocab: &Vocabulary, meta: &Map<String, Value>) -> VocabularyView {
    VocabularyView {
        statuses: vocab.statuses.clone(),
        types: vocab.types.clone(),
        priorities: vocab.priorities.clone(),
        default_priority: vocab.default_priority.clone(),
        labels: labels(meta),
        components: components(&vocab.components),
        workflow: workflow_of(meta).ok().flatten(),
        review: vocab.review.clone(),
        phases: phases(meta),
    }
}

/// The phases' names (`meta.phases`, `{id, name}` with a number and a text), from before phases were sprints.
fn phases(meta: &Map<String, Value>) -> Vec<NamedPhase> {
    meta.get("phases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let id = p.get("id").and_then(Value::as_i64)?;
            let name = p
                .get("name")
                .and_then(Value::as_str)
                .filter(|n| !n.is_empty())?;
            Some(NamedPhase {
                id,
                name: name.to_string(),
            })
        })
        .collect()
}

/// `meta.labels`: an entry is the label's ID, or `{id, label?}`; one without an ID is left out.
fn labels(meta: &Map<String, Value>) -> Vec<LabelTerm> {
    meta.get("labels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = entry
                .as_str()
                .or_else(|| entry.get("id").and_then(Value::as_str))
                .filter(|id| !id.is_empty())?;
            let label = entry
                .get("label")
                .and_then(Value::as_str)
                .filter(|l| !l.is_empty())
                .unwrap_or(id);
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
        .filter(|c| !c.id().is_empty())
        .map(|c| ComponentTerm {
            id: c.id().to_string(),
            label: c
                .label()
                .filter(|l| !l.is_empty())
                .unwrap_or(c.id())
                .to_string(),
            paths: c.paths().map(String::from).collect(),
            review: c.review().map(String::from),
        })
        .collect()
}

#[cfg(test)]
mod tests;
