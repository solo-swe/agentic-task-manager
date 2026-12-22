//! Keys that clash after a pull (ADR-009, ADR-017 §3): two clones gave the same number to two tasks while apart. Of
//! two tasks with one number, the one with the higher item ID (the later in the record, which lists tasks in their
//! items' order) takes the next free number, keeping its old key as an alias, so a reference to it still finds it
//! once no other task holds that number. Every clone applies the rule alike, so two clones renumbering at once write
//! the same values.

use atm_common::keys::{keys_format, number_of};
use atm_common::{ProjectRecord, Task};
use serde_json::{Value, json};

/// A task moved off a clashing number: its key before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenumberedKey {
    pub from: String,
    pub to: String,
}

/// `task` with number `number`, `alias` added to its aliases (once).
fn moved(task: &Task, number: u64, alias: &str) -> Option<Task> {
    let mut value = serde_json::to_value(task).ok()?;
    let mut aliases = value
        .get("aliases")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if !aliases.iter().any(|a| a == alias) {
        aliases.push(json!(alias));
    }
    value["number"] = json!(number);
    value["aliases"] = Value::Array(aliases);
    serde_json::from_value(value).ok()
}

/// `record` with no two tasks sharing a number, and what moved; none when no two do (or it has no task keys).
#[must_use]
pub fn renumbered(record: &ProjectRecord) -> Option<(ProjectRecord, Vec<RenumberedKey>)> {
    if !keys_format(record) {
        return None;
    }
    let key = record.key()?.as_str().to_string();
    let mut next = record
        .tasks()
        .iter()
        .filter_map(number_of)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
        .max(record.next_number().unwrap_or(0));
    let mut fixed = record.clone();
    let mut seen = std::collections::HashSet::new();
    let mut moves = Vec::new();
    for task in fixed.tasks_mut() {
        let Some(number) = number_of(task) else {
            continue;
        };
        if seen.insert(number) {
            continue;
        }
        let from = format!("{key}-{number}");
        *task = moved(task, next, &from)?;
        moves.push(RenumberedKey {
            from,
            to: format!("{key}-{next}"),
        });
        seen.insert(next);
        next += 1;
    }
    if moves.is_empty() {
        return None;
    }
    fixed.set_next_number(next);
    Some((fixed, moves))
}

#[cfg(test)]
mod tests;
