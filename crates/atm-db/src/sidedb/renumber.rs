use atm_common::keys::{keys_format, number_of};
use atm_common::{ProjectRecord, TaskAlias};

/// A task moved off a clashing number: its key before and after.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenumberedKey {
    pub from: String,
    pub to: String,
}

/// `record` with no two tasks sharing a number, and what moved; none when no two do (or it has no task keys).
#[must_use]
pub fn renumbered(record: &ProjectRecord) -> Option<(ProjectRecord, Vec<RenumberedKey>)> {
    if !keys_format(record.info()) {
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
        task.set_number(next);
        task.add_alias(TaskAlias::parse(&from).ok()?);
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
