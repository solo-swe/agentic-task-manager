//! How far along the tasks are: overall, by status, by type and by sprint. Archived tasks count as what they are (an
//! archived skipped task is skipped, not done: the dashboard's old count took every archived task for done).

use std::collections::BTreeMap;

use atm_common::{Kind, Sprint, SprintId, StatusId, TypeId, Vocabulary};
use serde::Serialize;

use super::Item;

/// The status split's order: by kind, finished first; statuses without a kind last.
const KIND_ORDER: [Kind; 6] = [
    Kind::Done,
    Kind::Active,
    Kind::Review,
    Kind::Todo,
    Kind::Blocked,
    Kind::Skipped,
];

/// A group of tasks' completion.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct Share {
    /// The group: `all`, a type, a sprint's ID; none for the backlog.
    pub key: Option<String>,
    pub label: String,
    pub done: usize,
    /// All but the skipped ones.
    pub total: usize,
    pub skipped: usize,
    /// Done of the total; 1 for a group of only skipped tasks, 0 for an empty one.
    pub ratio: f64,
}

/// How many tasks have a status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct StatusCount {
    pub status: String,
    pub count: usize,
}

/// How far along the tasks are: overall, by status (by kind, finished first; statuses without a kind last), by type,
/// and by sprint (the sprints in the project's order, then the backlog, each only with tasks).
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct Progress {
    pub overall: Share,
    /// How many are archived.
    pub archived: usize,
    pub by_status: Vec<StatusCount>,
    pub by_type: Vec<Share>,
    pub by_sprint: Vec<Share>,
}

/// A group's completion, as atm counts it: done of all but the skipped; a group of only skipped tasks is finished.
fn share(key: Option<&str>, label: &str, items: &[&Item]) -> Share {
    let done = items.iter().filter(|i| i.kind == Some(Kind::Done)).count();
    let skipped = items
        .iter()
        .filter(|i| i.kind == Some(Kind::Skipped))
        .count();
    let total = items.len() - skipped;
    #[allow(clippy::cast_precision_loss)] // reason: counts of tasks
    let ratio = if total > 0 {
        done as f64 / total as f64
    } else if skipped > 0 {
        1.0
    } else {
        0.0
    };
    Share {
        key: key.map(String::from),
        label: label.to_string(),
        done,
        total,
        skipped,
        ratio,
    }
}

pub(super) fn progress(items: &[&Item], vocab: &Vocabulary) -> Progress {
    let archived = items.iter().filter(|i| i.archived).count();
    let mut by_status: BTreeMap<String, usize> = BTreeMap::new();
    let mut by_type: BTreeMap<String, Vec<&Item>> = BTreeMap::new();
    for item in items {
        let status = item.task.status().map_or("", StatusId::as_str);
        *by_status.entry(status.to_string()).or_default() += 1;
        let kind = item.task.task_type().map_or("", TypeId::as_str);
        by_type.entry(kind.to_string()).or_default().push(item);
    }
    let rank = |status: &str| {
        StatusId::parse(status)
            .ok()
            .and_then(|status| vocab.kind_of_status(&status))
            .and_then(|k| KIND_ORDER.iter().position(|o| *o == k))
            .unwrap_or(KIND_ORDER.len())
    };
    let mut statuses: Vec<(String, usize)> = by_status.into_iter().collect();
    statuses.sort_by(|a, b| rank(&a.0).cmp(&rank(&b.0)).then_with(|| a.0.cmp(&b.0)));
    let sprint_ids: Vec<&SprintId> = vocab.sprints.iter().map(Sprint::id).collect();
    let mut by_sprint: Vec<Share> = sprint_ids
        .iter()
        .filter_map(|id| {
            let own: Vec<&Item> = items
                .iter()
                .copied()
                .filter(|i| i.sprint.as_ref() == Some(*id))
                .collect();
            (!own.is_empty()).then(|| share(Some(id.as_str()), id.as_str(), &own))
        })
        .collect();
    let backlog: Vec<&Item> = items
        .iter()
        .copied()
        .filter(|i| i.sprint.as_ref().is_none_or(|s| !sprint_ids.contains(&s)))
        .collect();
    if !backlog.is_empty() {
        by_sprint.push(share(None, "Backlog", &backlog));
    }
    Progress {
        overall: share(Some("all"), "All tasks", items),
        archived,
        by_status: statuses
            .into_iter()
            .map(|(status, count)| StatusCount { status, count })
            .collect(),
        by_type: by_type
            .iter()
            .map(|(t, own)| share(Some(t), t, own))
            .collect(),
        by_sprint,
    }
}
