//! The loop's rules (docs/parallel-agents-design.md; docs/sprints-and-releases-design.md §3): which tasks a selection covers, the order the loop takes them in, and the next one, with why there
//! is none (`project status` shows it; `loop next` hands it out, with its slice). The same order as the dashboard's
//! Next up.

use std::collections::HashSet;

use atm_common::keys::task_order;
use atm_common::quote::quoted;
use atm_common::rules::{ForeignDependency, unfinished_dependencies};
use atm_common::{
    Actor, CoordinationRecord, Error, ForeignReference, Instant, Kind, ProjectRecord, Result,
    ReviewState, Sprint, SprintId, SprintState, Task, TaskId, TypeId, Vocabulary, WorktreePath,
};

pub use atm_common::project_record::{DEFAULT_LEASE_MINUTES, MAX_LEASE_MINUTES};

/// What the loop works on (SR-3.2): the active sprint (the default, in a project with sprints), named sprints, a list
/// of tasks, all tasks, or the backlog; `task_type` narrows it.
#[derive(Debug, Clone, Default)]
pub struct Selection {
    /// Named sprints.
    pub sprints: Vec<String>,
    /// These tasks, in this order.
    pub tasks: Vec<TaskId>,
    /// Every task: the active sprint, then the planned ones in order, then the backlog.
    pub all: bool,
    /// The tasks in no sprint.
    pub backlog: bool,
    /// Only tasks of this type.
    pub task_type: Option<TypeId>,
}

fn sprint_id<'v>(vocab: &'v Vocabulary, task: &Task) -> Option<&'v str> {
    vocab.sprint_id_of(task).map(SprintId::as_str)
}

/// The tasks a selection covers, in any status, with each one's rank in the selection's own order and the words for
/// it; or why the selection can't be made (no active sprint).
struct SelectionCoverage<'t> {
    tasks: Vec<&'t Task>,
    rank: Vec<usize>,
    scope: String,
    problem: Option<String>,
}

/// Whether a selection keeps a task, and its rank in the selection's own order.
type KeepAndRank<'v> = Box<dyn Fn(&Task) -> Option<usize> + 'v>;

#[allow(clippy::too_many_lines)] // reason: one case per kind of selection
fn select<'t>(
    vocab: &Vocabulary,
    tasks: &[&'t Task],
    sel: &Selection,
) -> Result<SelectionCoverage<'t>> {
    let sprints = &vocab.sprints;
    let names_of = |s: &Sprint| s.id().to_string();
    let mut scope = "the tasks".to_string();
    let keep_and_rank: KeepAndRank = if !sel.tasks.is_empty() {
        let missing: Vec<&str> = sel
            .tasks
            .iter()
            .filter(|i| !tasks.iter().any(|t| t.id() == Some(*i)))
            .map(TaskId::as_str)
            .collect();
        if !missing.is_empty() {
            return Err(Error::Invalid(format!(
                "--tasks: no task {}",
                missing.join(", ")
            )));
        }
        scope = "the listed tasks".into();
        let order: Vec<TaskId> = sel.tasks.clone();
        // The last place an ID is listed, as a dict of the IDs by place has it
        Box::new(move |t| t.id().and_then(|id| order.iter().rposition(|o| o == id)))
    } else if sel.all {
        // The active sprint, then the planned ones in order, then the backlog (closed sprints' leftovers before it)
        let n = sprints.len();
        let place: Vec<(String, usize)> = sprints
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let at = match s.state() {
                    SprintState::Active => 0,
                    SprintState::Planned => 1 + i,
                    SprintState::Closed => n + 1,
                };
                (names_of(s), at)
            })
            .collect();
        scope = "all tasks".into();
        let found = move |t: &Task| -> usize {
            sprint_id(vocab, t)
                .and_then(|id| place.iter().find(|(name, _)| name == id).map(|(_, at)| *at))
                .unwrap_or(n + 2)
        };
        Box::new(move |t| Some(found(t)))
    } else if sel.backlog {
        scope = "the backlog".into();
        Box::new(move |t| vocab.sprint_of(t).is_none().then_some(0))
    } else if !sel.sprints.is_empty() {
        let mut named = Vec::new();
        for name in &sel.sprints {
            let found = SprintId::parse(name)
                .ok()
                .and_then(|name| vocab.find_sprint(&name));
            let sprint = found.ok_or_else(|| {
                let ids: Vec<String> = sprints.iter().map(names_of).collect();
                let known = if ids.is_empty() {
                    "none".to_string()
                } else {
                    ids.join(", ")
                };
                Error::Invalid(format!("no sprint {}; the sprints: {known}", quoted(name)))
            })?;
            if sprint.state() == SprintState::Closed {
                return Err(Error::Invalid(format!(
                    "the sprint {} is closed",
                    quoted(&names_of(sprint))
                )));
            }
            named.push(names_of(sprint));
        }
        scope = format!(
            "the sprint {}",
            named
                .iter()
                .map(|n| format!("“{n}”"))
                .collect::<Vec<_>>()
                .join(" and ")
        );
        Box::new(move |t| {
            sprint_id(vocab, t)
                .is_some_and(|id| named.iter().any(|n| n == id))
                .then_some(0)
        })
    } else if !sprints.is_empty() {
        let active: Vec<String> = sprints
            .iter()
            .filter(|s| s.state() == SprintState::Active)
            .map(names_of)
            .collect();
        let Some(first) = active.first() else {
            return Ok(SelectionCoverage {
                tasks: Vec::new(),
                rank: Vec::new(),
                scope: "the active sprint".into(),
                problem: Some(
                    "no active sprint: plan one with /atm-plan-sprint, or run with --all".into(),
                ),
            });
        };
        scope = format!("the sprint “{first}”");
        Box::new(move |t| {
            sprint_id(vocab, t)
                .is_some_and(|id| active.iter().any(|a| a == id))
                .then_some(0)
        })
    } else {
        // A project without sprints: every task, as before sprints
        Box::new(|_| Some(0))
    };
    let mut kept = Vec::new();
    let mut rank = Vec::new();
    for t in tasks {
        let type_ok = sel
            .task_type
            .as_ref()
            .is_none_or(|ty| t.task_type() == Some(ty));
        if let (Some(r), true) = (keep_and_rank(t), type_ok) {
            kept.push(*t);
            rank.push(r);
        }
    }
    Ok(SelectionCoverage {
        tasks: kept,
        rank,
        scope,
        problem: None,
    })
}

/// Whether a task back from review may go to `agent` at `now`: always to the agent that worked on it; to others once
/// one lease length has passed since the review ended (SR-3.9).
fn offered_to(record: &ProjectRecord, task: &Task, agent: Option<&Actor>, now: Instant) -> bool {
    let Some(agent) = agent.filter(|a| **a != "") else {
        return true;
    };
    if task.started_by() == Some(agent) {
        return true;
    }
    let Some(reviewed) = task.reviewed_at() else {
        return true;
    };
    now >= crate::leases::lease_until(record, reviewed)
}

/// What the loop sees for a selection: the tasks it could take now in its order, the selection's tasks, the
/// candidates (to do, or back from review), the work done together with the user, the words for the selection, and
/// why the selection can't be made.
pub struct LoopOrder<'t> {
    /// The tasks the loop could take now, in the order it takes them.
    pub ready: Vec<&'t Task>,
    /// Every task of the selection.
    pub selected: Vec<&'t Task>,
    /// The selection's to-do tasks and those back from review (without work done with the user, unless asked).
    pub candidates: Vec<&'t Task>,
    /// The selection's candidates done together with the user.
    pub together: Vec<&'t Task>,
    /// The selection in words ("the sprint “Alpha”").
    pub scope: String,
    /// Why the selection itself is refused (no active sprint).
    pub problem: Option<String>,
}

/// The tasks blocked or in review in another worktree than `here` (T-204): this worktree's copy doesn't say so until
/// the branches merge. A wait recorded here is the task's own status here, which the loop reads from the task itself
/// (ATM-657: a review decided here left a record that kept the task from its agent).
fn waiting_elsewhere(store: &CoordinationRecord, here: Option<&WorktreePath>) -> HashSet<TaskId> {
    store
        .waiting_entries()
        .into_iter()
        .filter(|(_, record)| record.worktree() != here)
        .map(|(id, _)| id)
        .collect()
}

/// Every task the loop could take now, in the order it takes them (tasks back from review first, then the
/// selection's own order, the most urgent priority and the lowest ID): `loop next` hands out the first. `here` is the
/// worktree it runs in (the working copy's folder; none outside git); `now`, the time it decides at.
///
/// # Errors
/// A selection naming a task or sprint the project doesn't have (exit code 2); an archive that can't be read.
#[allow(clippy::too_many_arguments)] // reason: the loop's inputs
pub fn loop_order<'t>(
    vocab: &Vocabulary,
    record: &ProjectRecord,
    tasks: &[&'t Task],
    store: &CoordinationRecord,
    here: Option<&WorktreePath>,
    sel: &Selection,
    agent: Option<&Actor>,
    with_user: bool,
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    now: Instant,
) -> Result<LoopOrder<'t>> {
    // No agent at work takes a task of a collection without claims (ADR-019: the inbox)
    vocab
        .collection
        .require(atm_common::collection::Feature::Claims)?;
    let selected = select(vocab, tasks, sel)?;
    if let Some(problem) = selected.problem {
        return Ok(LoopOrder {
            ready: Vec::new(),
            selected: selected.tasks,
            candidates: Vec::new(),
            together: Vec::new(),
            scope: selected.scope,
            problem: Some(problem),
        });
    }
    // Tasks back from review come first (SR-3.9): the agent that worked on them gets them back for a lease length
    let kind = |t: &Task| t.kind(vocab);
    let mut candidates: Vec<(&Task, bool, usize)> = Vec::new();
    for (t, r) in selected.tasks.iter().zip(&selected.rank) {
        let rework = kind(t) == Some(Kind::Review)
            && t.review_state().is_some_and(ReviewState::awaits_agent)
            && offered_to(record, t, agent, now);
        if rework {
            candidates.push((t, true, *r));
        }
    }
    for (t, r) in selected.tasks.iter().zip(&selected.rank) {
        if kind(t) == Some(Kind::Todo) {
            candidates.push((t, false, *r));
        }
    }
    // Work done together with the user waits for them, unless they're watching (SR-3.5)
    let is_together = |t: &Task| t.is_with_user();
    let together: Vec<&Task> = candidates
        .iter()
        .map(|c| c.0)
        .filter(|t| is_together(t))
        .collect();
    if !with_user {
        candidates.retain(|c| !is_together(c.0));
    }
    let mut taken = waiting_elsewhere(store, here);
    taken.extend(store.claimed().chain(store.completed()));
    let mut ready = Vec::new();
    for c in &candidates {
        // Another's worker seen within half an hour, on another machine too after a sync (ATM-1085); with no one
        // named, as `offered_to`, anyone's
        let named = agent.filter(|a| **a != "");
        if c.0.id().is_some_and(|id| taken.contains(id))
            || named.is_some_and(|me| c.0.worked_on_by_another(Some(me), now))
            || !unfinished_dependencies(vocab, tasks, c.0, archived, foreign)?.is_empty()
        {
            continue;
        }
        ready.push(*c);
    }
    ready.sort_by(|a, b| {
        (!a.1).cmp(&!b.1).then(a.2.cmp(&b.2)).then_with(|| {
            a.0.priority_rank(vocab)
                .cmp(&b.0.priority_rank(vocab))
                // By number (ADR-007), else by ID as before task keys
                .then_with(|| task_order(a.0, b.0))
        })
    });
    Ok(LoopOrder {
        ready: ready.into_iter().map(|c| c.0).collect(),
        selected: selected.tasks,
        candidates: candidates.into_iter().map(|c| c.0).collect(),
        together,
        scope: selected.scope,
        problem: None,
    })
}

/// The loop's rule (the dashboard's "Next up"): the next task the selection's loop takes, or why there is none: the
/// selection is finished, the rest of it waits, or it is empty (SR-3.6).
///
/// # Errors
/// As [`loop_order`].
#[allow(clippy::too_many_arguments, clippy::too_many_lines)] // reason: the loop's inputs and each reason it gives
pub fn next_task<'t>(
    vocab: &Vocabulary,
    record: &ProjectRecord,
    tasks: &[&'t Task],
    store: &CoordinationRecord,
    here: Option<&WorktreePath>,
    sel: &Selection,
    agent: Option<&Actor>,
    with_user: bool,
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
    now: Instant,
) -> Result<(Option<&'t Task>, Option<String>)> {
    let order = loop_order(
        vocab, record, tasks, store, here, sel, agent, with_user, archived, foreign, now,
    )?;
    if let Some(problem) = order.problem {
        return Ok((None, Some(problem)));
    }
    if let Some(first) = order.ready.first() {
        return Ok((Some(first), None));
    }
    let ids = |list: &[&Task]| {
        list.iter()
            .filter_map(|t| t.id().map(TaskId::as_str))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let scope = &order.scope;
    if !order.together.is_empty() && !with_user && order.candidates.is_empty() {
        return Ok((
            None,
            Some(format!(
                "only work done together with the user is left in {scope}: {} (--with-user takes it)",
                ids(&order.together)
            )),
        ));
    }
    if order.candidates.is_empty() {
        if order.selected.is_empty() {
            if vocab.sprints.is_empty() {
                return Ok((None, Some("nothing left to do".into())));
            }
            let verb = if scope.starts_with("the sprint") {
                "has"
            } else {
                "have"
            };
            return Ok((None, Some(format!("{scope} {verb} no tasks"))));
        }
        let kinds: Vec<Option<Kind>> = order.selected.iter().map(|t| t.kind(vocab)).collect();
        let count = |k: Kind| kinds.iter().filter(|x| **x == Some(k)).count();
        let open: Vec<String> = [
            (Kind::Active, "in progress"),
            (Kind::Review, "in review"),
            (Kind::Blocked, "blocked"),
        ]
        .into_iter()
        .filter(|(k, _)| count(*k) > 0)
        .map(|(k, word)| format!("{} {word}", count(k)))
        .collect();
        if !open.is_empty() {
            return Ok((
                None,
                Some(format!(
                    "nothing ready in {scope}: the rest is waiting ({})",
                    open.join(", ")
                )),
            ));
        }
        if !vocab.sprints.is_empty() {
            let skipped = count(Kind::Skipped);
            let tail = if skipped > 0 {
                format!(", {skipped} skipped")
            } else {
                String::new()
            };
            return Ok((
                None,
                Some(format!(
                    "{scope} is finished: {} done{tail}",
                    count(Kind::Done)
                )),
            ));
        }
        return Ok((None, Some("nothing left to do".into())));
    }
    let pick = |held: &dyn Fn(&TaskId) -> bool| {
        order
            .candidates
            .iter()
            .filter(|t| t.id().is_some_and(held))
            .copied()
            .collect::<Vec<_>>()
    };
    let elsewhere = waiting_elsewhere(store, here);
    let claimed = pick(&|id| store.claimed().any(|c| c == *id));
    let done_elsewhere = pick(&|id| store.is_completed(id));
    let waiting_elsewhere = pick(&|id| elsewhere.contains(id));
    let mut parts = vec![format!(
        "{} todo task(s) waiting on dependencies",
        order.candidates.len()
    )];
    if !claimed.is_empty() {
        parts.push(format!(" or claimed by other agents ({})", ids(&claimed)));
    }
    if !done_elsewhere.is_empty() {
        parts.push(format!(
            "; done in another worktree, not merged yet: {}",
            ids(&done_elsewhere)
        ));
    }
    if !waiting_elsewhere.is_empty() {
        parts.push(format!(
            "; blocked or in review in another worktree: {}",
            ids(&waiting_elsewhere)
        ));
    }
    Ok((None, Some(parts.concat())))
}

#[cfg(test)]
mod tests;
