//! A project's summary for the dashboard's overview, project selector and All projects board (the Python atm's
//! `lib/query.py` `project_summary`; docs/multi-project-api.md §3.2): counts by status kind, the active and recent
//! sprints, who works on what, what the loop takes next, what needs the user, the git line, the board's columns and
//! the project's stats. Read-only.

use std::collections::HashMap;

use atm_common::actor::is_agent;
use atm_common::keys::{key_of, keys_format, label_of, number_of, project_key, with_key};
use atm_common::py::strip;
use atm_common::rules::{ForeignDependency, natural_cmp, unfinished_dependencies};
use atm_common::time::{format_iso, parse_iso};
use atm_common::{
    Claim, ForeignReference, Kind, ProjectRecord, Result, Sprint, SprintState, Task, Vocabulary,
};
use serde_json::Value;

use crate::loop_rules::{Selection, loop_order};
use crate::project::Project;

mod view;
pub use view::{
    ActiveSprint, AgentAtWork, Board, BoardCard, BoardColumn, CardFacts, CardStats, FinishedTask,
    GitLine, InboxBadge, NamedTask, NeedsYouCounts, ProjectSummary, PullRequestLine, ReviewForYou,
    SprintNumbers, TaskForYou, UserNeedReason,
};

const SUMMARY_DAYS: usize = 14;
const RECENT_SPRINTS: usize = 4;
const NEXT_TASKS: usize = 2;
/// Task names in the summary, so `/api/projects` stays small with many projects.
const NAME_CAP: usize = 80;
const DESCRIPTION_CAP: usize = 200;
/// Cards per column of the All projects board.
const BOARD_CAP: usize = 30;
/// To-do tasks per project, so one project's new batch doesn't fill the To Do column.
const BOARD_READY_CAP: usize = 10;
const BOARD_DONE_HOURS: i64 = 24;

fn time_of(value: Option<&Value>) -> Option<i64> {
    value.and_then(Value::as_str).and_then(parse_iso)
}

/// The times a task's fields record, each when it has it: what its latest activity is the latest of, with its notes'.
fn activity_times(task: &Task) -> impl Iterator<Item = i64> {
    [
        task.updated_at(),
        task.started_at(),
        task.completed_at(),
        task.review_requested_at(),
        task.blocked_at(),
        task.skipped_at(),
    ]
    .into_iter()
    .flatten()
    .filter_map(parse_iso)
}

/// A name for the summary: at most 80 characters, the last one an ellipsis when cut.
fn capped(name: Option<&str>) -> String {
    let name = name.unwrap_or_default();
    if name.chars().count() <= NAME_CAP {
        return name.to_string();
    }
    name.chars().take(NAME_CAP - 1).collect::<String>() + "…"
}

/// `round(100 * part / whole)` as Python rounds it (half to even).
pub(crate) fn percent(part: usize, whole: usize) -> i64 {
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    // reason: task counts, far below 2^52
    let value = (100.0 * part as f64 / whole as f64).round_ties_even() as i64;
    value
}

fn count(kinds: &[Option<Kind>], kind: Kind) -> usize {
    kinds.iter().filter(|k| **k == Some(kind)).count()
}

/// A sprint as the overview shows it: its name, state, due date and release, and done of its tasks but the skipped.
/// The one percent rule (ATM-720): done of the tasks but the skipped; a sprint with none left to count is 100 %, here
/// and in the sprints atm serves with the tasks.
pub(crate) fn sprint_numbers(sprint: &Sprint, own: &[Option<Kind>], now: i64) -> SprintNumbers {
    SprintNumbers {
        id: sprint.id().to_string(),
        state: sprint.state().name(),
        due: sprint.due().map(String::from),
        release: sprint.release().map(String::from),
        progress: crate::sprints::SprintProgress::of(own),
        // Days to its due date, by the one rule (ATM-720)
        deadline: crate::sprints::SprintDeadline::of(sprint, now),
    }
}

fn sprint_of<'v>(vocab: &'v Vocabulary, task: &Task) -> Option<&'v Sprint> {
    vocab.sprint_of(task)
}

fn sprint_key(sprint: &Sprint) -> String {
    sprint.id().to_string()
}

/// Each sprint's tasks' kinds, by sprint ID.
fn kinds_by_sprint(
    vocab: &Vocabulary,
    tasks: &[&Task],
    kinds: &[Option<Kind>],
) -> HashMap<String, Vec<Option<Kind>>> {
    let mut own: HashMap<String, Vec<Option<Kind>>> = HashMap::new();
    for (t, k) in tasks.iter().zip(kinds) {
        if let Some(sprint) = sprint_of(vocab, t) {
            own.entry(sprint_key(sprint)).or_default().push(*k);
        }
    }
    own
}

/// Up to four sprints with tasks for the overview's rings (SR-7.7), in the project's order: the active one and the
/// planned ones first, then the most recently closed (by their end) to fill up. None without sprints.
fn recent_sprints(
    vocab: &Vocabulary,
    tasks: &[&Task],
    kinds: &[Option<Kind>],
    now: i64,
) -> Option<Vec<SprintNumbers>> {
    if vocab.sprints.is_empty() {
        return None;
    }
    let own = kinds_by_sprint(vocab, tasks, kinds);
    let with_tasks: Vec<&Sprint> = vocab
        .sprints
        .iter()
        .filter(|s| own.contains_key(&sprint_key(s)))
        .collect();
    let closed = |s: &Sprint| s.state() == SprintState::Closed;
    let mut chosen: Vec<String> = with_tasks
        .iter()
        .filter(|s| !closed(s))
        .take(RECENT_SPRINTS)
        .map(|s| sprint_key(s))
        .collect();
    let mut ended: Vec<&Sprint> = with_tasks.iter().copied().filter(|s| closed(s)).collect();
    let end = |s: &Sprint| s.ended_at().unwrap_or_default().to_string();
    // Newest end first; a stable sort, as Python's sorted(reverse=True) keeps equal ones in order
    ended.sort_by_key(|s| std::cmp::Reverse(end(s)));
    let room = RECENT_SPRINTS - chosen.len();
    chosen.extend(ended.iter().take(room).map(|s| sprint_key(s)));
    Some(
        with_tasks
            .iter()
            .filter(|s| chosen.contains(&sprint_key(s)))
            .map(|s| sprint_numbers(s, &own[&sprint_key(s)], now))
            .collect(),
    )
}

fn active_sprint(vocab: &Vocabulary) -> Option<&Sprint> {
    vocab.active_sprint()
}

fn in_sprint(vocab: &Vocabulary, task: &Task, sprint: &Sprint) -> bool {
    sprint_of(vocab, task).is_some_and(|s| s.id() == sprint.id())
}

/// The active sprint for the overview's cards (SR-7.7), with its progress and goal; none when none is active.
fn active_sprint_numbers(
    vocab: &Vocabulary,
    tasks: &[&Task],
    kinds: &[Option<Kind>],
    now: i64,
) -> Option<ActiveSprint> {
    let active = active_sprint(vocab)?;
    let own: Vec<Option<Kind>> = tasks
        .iter()
        .zip(kinds)
        .filter(|(t, _)| in_sprint(vocab, t, active))
        .map(|(_, k)| *k)
        .collect();
    Some(ActiveSprint {
        numbers: sprint_numbers(active, &own, now),
        goal: active.goal().map(String::from),
    })
}

/// `meta.description`, capped at 200 characters for the overview, where it is the project name's tooltip; none
/// without one.
fn description(given: Option<&str>) -> Option<String> {
    let text = given.map(strip).filter(|t| !t.is_empty())?;
    if text.chars().count() <= DESCRIPTION_CAP {
        return Some(text.to_string());
    }
    Some(text.chars().take(DESCRIPTION_CAP - 1).collect::<String>() + "…")
}

/// Only a web address is linked (docs/security-review.md F9)
use atm_common::repository::web_address;

/// The project's git line for its card: the working copy's branch, and the latest PR recorded on its tasks (the
/// highest number), `merged` once its tasks have `merged_at`. No forge call and no CI state.
fn git_summary(project: &Project, tasks: &[&Task]) -> GitLine {
    let mut prs: Vec<PullRequestLine> = Vec::new();
    for t in tasks {
        let Some(pr) = t.pull_request() else {
            continue;
        };
        let Some(number) = pr
            .get("number")
            .filter(|n| n.is_i64() || n.is_u64())
            .and_then(Value::as_i64)
        else {
            continue;
        };
        let at = prs
            .iter()
            .position(|p| p.number == number)
            .unwrap_or_else(|| {
                prs.push(PullRequestLine {
                    number,
                    url: None,
                    state: "open",
                });
                prs.len() - 1
            });
        let entry = &mut prs[at];
        if let Some(url) = pr
            .get("url")
            .and_then(Value::as_str)
            .filter(|u| web_address(u))
        {
            entry.url = Some(url.to_string());
        }
        if t.is_merged() {
            entry.state = "merged";
        }
    }
    GitLine {
        branch: project.store().branch(),
        pr: prs.into_iter().max_by_key(|p| p.number),
    }
}

/// A task's key (ADR-007 §1), as the task views give it, in a keys-format project; none before task keys, or for no
/// task.
fn key(record: &ProjectRecord, task: Option<&Task>) -> Option<String> {
    task.and_then(|t| key_of(record, t))
}

/// What the summary needs to show tasks by their keys: the record, and how a task it names reads.
struct KeyContext<'a> {
    vocab: &'a Vocabulary,
    record: &'a ProjectRecord,
    /// A task (a dependency) by its label: its key, another project's by its key there, else
    /// its ID.
    label: &'a dyn Fn(&str) -> String,
    /// A task's code review, as its view's `derived.review` has it, for the review column's cards (ATM-832: All
    /// projects' board and List link it, as a project's cards do)
    review: &'a dyn Fn(&Task) -> Option<crate::waiting::ReviewLink>,
}

/// What a project's Kanban card shows, nothing more, and its column's `facts`.
fn board_card(shown: &KeyContext, task: &Task, facts: CardFacts) -> BoardCard {
    BoardCard {
        id: task.id().map(String::from),
        name: capped(task.name()),
        task_type: task.task_type().map(String::from),
        sprint: task.sprint().map(String::from),
        priority: shown.vocab.priority_of(task),
        labels: task.labels().map(String::from).collect(),
        facts,
        key: key(shown.record, Some(task)),
    }
}

/// A column: its first `cap` cards, and how many there are in all (for "+ N more").
fn board_column(cards: Vec<BoardCard>, cap: usize) -> BoardColumn {
    BoardColumn {
        count: cards.len(),
        cards: cards.into_iter().take(cap).collect(),
    }
}

/// A to-do task for the board, with the dependencies it waits for.
struct Todo<'t> {
    task: &'t Task,
    waits: Vec<String>,
}

/// Every to-do task, for the board's To Do column (T-349): first the ready ones the loop takes, in its order, then the
/// other ready ones, then the ready ones done with the user, then those waiting on dependencies (each by priority,
/// then ID).
fn todo_order<'t>(
    vocab: &Vocabulary,
    all: &[&'t Task],
    kinds: &[Option<Kind>],
    loop_ready: &[&Task],
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Vec<Todo<'t>>> {
    let rank = |t: &Task| loop_ready.iter().position(|r| r.id() == t.id());
    let mut entries = Vec::new();
    for (t, k) in all.iter().zip(kinds) {
        if *k != Some(Kind::Todo) {
            continue;
        }
        let waits: Vec<String> = unfinished_dependencies(vocab, all, t, archived, foreign)?
            .into_iter()
            .map(|(d, _)| d)
            .collect();
        entries.push(Todo { task: t, waits });
    }
    let key = |e: &Todo| {
        let r = rank(e.task);
        (
            !e.waits.is_empty(),
            e.task.is_with_user(),
            r.is_none(),
            r.unwrap_or(0),
            e.task.priority_rank(vocab),
        )
    };
    entries.sort_by(|a, b| {
        key(a).cmp(&key(b)).then_with(|| {
            // By number (ADR-007), else by ID as before task keys
            match (number_of(a.task), number_of(b.task)) {
                (Some(x), Some(y)) => x.cmp(&y),
                _ => natural_cmp(a.task.id().unwrap_or("None"), b.task.id().unwrap_or("None")),
            }
        })
    });
    Ok(entries)
}

/// Since when a task is where it is: the time its state recorded, else when it was last changed.
fn since<'t>(task: &'t Task, recorded: Option<&'t str>) -> Option<&'t str> {
    recorded
        .filter(|at| !at.is_empty())
        .or_else(|| task.updated_at())
}

/// The project's cards for the All projects board (T-257), one rule per column: every to-do task (`todo`, in the
/// board's order); everything in progress (longest running first), in review (longest waiting first) and blocked (on
/// the user first, then longest waiting); what was finished, newest first: in the last 24 hours, or all of it
/// without `recent_done` (a sprint's board shows all its tasks).
#[allow(clippy::too_many_lines)] // reason: one block per column, as the Python atm's board has them
fn board(
    shown: &KeyContext,
    tasks: &[&Task],
    kinds: &[Option<Kind>],
    todo: &[&Todo],
    current: i64,
    live: &[Claim],
    recent_done: bool,
) -> Board {
    let of_kind = |kind: Kind| -> Vec<&Task> {
        tasks
            .iter()
            .zip(kinds)
            .filter(|(_, k)| **k == Some(kind))
            .map(|(t, _)| *t)
            .collect()
    };
    let claimed_by = |t: &Task| {
        live.iter()
            .rev()
            .find(|c| c.task() == t.id())
            .and_then(Claim::agent)
            .filter(|a| !a.is_empty())
    };
    let text = |at: Option<&str>| at.unwrap_or_default().to_string();
    let owned = |at: Option<&str>| at.map(String::from);
    let mut active = of_kind(Kind::Active);
    active.sort_by_key(|t| text(t.started_at()));
    let mut review = of_kind(Kind::Review);
    review.sort_by_key(|t| text(since(t, t.review_requested_at())));
    let mut blocked = of_kind(Kind::Blocked);
    blocked.sort_by_key(|t| {
        (
            t.waiting_on() != Some("user"),
            text(since(t, t.blocked_at())),
        )
    });
    let cutoff = current - BOARD_DONE_HOURS * 3600;
    let finished = |t: &Task| t.completed_at().and_then(parse_iso);
    let mut done: Vec<&Task> = of_kind(Kind::Done)
        .into_iter()
        .filter(|t| !recent_done || finished(t).is_some_and(|f| f > cutoff))
        .collect();
    let completed = |t: &Task| t.completed_at().unwrap_or("None").to_string();
    done.sort_by_key(|t| std::cmp::Reverse(completed(t)));
    let todo_cards = todo
        .iter()
        .map(|e| {
            // With task keys, the dependencies as people read them (ADR-007 §9)
            let labels = (!e.waits.is_empty() && keys_format(shown.record))
                .then(|| e.waits.iter().map(|d| (shown.label)(d)).collect());
            let facts = CardFacts::Todo {
                with_user: e.task.is_with_user(),
                waiting_for: e.waits.clone(),
                waiting_for_labels: labels,
            };
            board_card(shown, e.task, facts)
        })
        .collect();
    let active_cards = active
        .iter()
        .map(|t| {
            let facts = CardFacts::Active {
                by: owned(claimed_by(t).or_else(|| t.worker())),
                since: owned(since(t, t.started_at())),
            };
            board_card(shown, t, facts)
        })
        .collect();
    let review_cards = review
        .iter()
        .map(|t| {
            let facts = CardFacts::Review {
                since: owned(since(t, t.review_requested_at())),
                review: (shown.review)(t),
            };
            board_card(shown, t, facts)
        })
        .collect();
    let blocked_cards = blocked
        .iter()
        .map(|t| {
            let facts = CardFacts::Blocked {
                since: owned(since(t, t.blocked_at())),
                waiting_on: owned(t.waiting_on()),
                questions: t.questions().count(),
            };
            board_card(shown, t, facts)
        })
        .collect();
    let done_cards = done
        .iter()
        .map(|t| {
            let facts = CardFacts::Done {
                completed_at: owned(t.completed_at()),
            };
            board_card(shown, t, facts)
        })
        .collect();
    Board {
        todo: board_column(todo_cards, BOARD_READY_CAP),
        active: board_column(active_cards, BOARD_CAP),
        review: board_column(review_cards, BOARD_CAP),
        blocked: board_column(blocked_cards, BOARD_CAP),
        done: board_column(done_cards, BOARD_CAP),
    }
}

/// Agent time (T-255): the work of tasks (atm-lib's one rule, every attempt and round: [`crate::work`]) an agent did,
/// or nobody recorded (before v4), each agent's spans merged so an agent on two tasks counts once; parallel agents add
/// up. In minutes.
fn agent_minutes(vocab: &Vocabulary, tasks: &[&Task], current: i64) -> i64 {
    let mut spans: Vec<(String, Vec<(i64, i64)>)> = Vec::new();
    for (i, t) in tasks.iter().enumerate() {
        let Some(work) = crate::work::work_of(vocab, t, current) else {
            continue;
        };
        for span in work.spans {
            if span.by.is_some() && !is_agent(span.by.as_deref()) {
                continue;
            }
            // Unattributed spans are each task's own
            let key = span.by.unwrap_or_else(|| format!("\u{0}{i}"));
            match spans.iter_mut().find(|(k, _)| *k == key) {
                Some((_, list)) => list.push((span.from, span.to)),
                None => spans.push((key, vec![(span.from, span.to)])),
            }
        }
    }
    let mut total = 0i64;
    for (_, mut list) in spans {
        list.sort_unstable();
        let mut end: Option<i64> = None;
        for (s, e) in list {
            match end {
                Some(last) if s <= last => {
                    if e > last {
                        total += e - last;
                        end = Some(e);
                    }
                }
                _ => {
                    total += e - s;
                    end = Some(e);
                }
            }
        }
    }
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    // reason: seconds of work, far below 2^52
    let minutes = (total as f64 / 60.0).round_ties_even() as i64;
    minutes
}

/// The overview card's line (T-255): when the project started (its first task's `created_at`, else `meta.created`),
/// how many tasks it has, and the agent time, archived tasks included; an unreadable archive is left out.
fn project_stats(
    project: &Project,
    record: &ProjectRecord,
    vocab: &Vocabulary,
    tasks: &[&Task],
    current: i64,
) -> CardStats {
    let archived = project.store().list_archived().unwrap_or_default();
    let ids: Vec<Option<&str>> = tasks.iter().map(|t| t.id()).collect();
    let mut every: Vec<&Task> = tasks.to_vec();
    every.extend(archived.into_iter().filter(|t| !ids.contains(&t.id())));
    let mut created: Vec<i64> = every
        .iter()
        .filter_map(|t| t.created_at().and_then(parse_iso))
        .collect();
    if created.is_empty() {
        created.extend(record.created().and_then(parse_iso));
    }
    CardStats {
        started: created.iter().min().map(|s| format_iso(*s)),
        tasks: every.len(),
        agent_minutes: agent_minutes(vocab, &every, current),
    }
}

/// The day a time falls on (days since 1970), in UTC.
fn day_of(seconds: i64) -> i64 {
    seconds.div_euclid(86_400)
}

/// A project's numbers for the dashboard's overview and project selector (docs/multi-project-api.md §3.2), by status
/// kind as atm counts them everywhere else: done / (total - skipped), the active and recent sprints, live claims,
/// what needs the user, the latest activity and the completions of the last 14 days, the board and the stats.
///
/// # Errors
/// Task data that can't be read.
#[allow(clippy::too_many_lines)] // reason: one block per part of the summary, as the Python atm's project_summary has them
pub fn project_summary(project: &Project) -> Result<ProjectSummary> {
    let store = project.store();
    let record = store.record()?;
    let vocab = store.vocabulary()?;
    let tasks = store.list_tasks()?;
    let archived = |id: &str| crate::query::archived_task(store, id);
    let runtime = crate::AtmRuntime::of_project(project);
    let foreign = |other: &ForeignReference| crate::foreign::status(&runtime, other);
    let kinds: Vec<Option<Kind>> = tasks.iter().map(|t| t.kind(vocab)).collect();
    let (done, skipped) = (count(&kinds, Kind::Done), count(&kinds, Kind::Skipped));
    let counted = tasks.len() - skipped;
    let overall = if counted > 0 {
        percent(done, counted)
    } else if skipped > 0 {
        100
    } else {
        0
    };

    let current = project.now();
    let claims = store.read_coordination();
    let mut live: Vec<Claim> = claims
        .claims()
        .into_iter()
        .filter(|c| c.runs_at(current))
        .collect();
    live.sort_by(|a, b| {
        a.claimed_at()
            .unwrap_or_default()
            .cmp(b.claimed_at().unwrap_or_default())
    });
    // The last task with an ID, as a dict of them by ID has it
    let by_id = |id: Option<&str>| {
        tasks
            .iter()
            .rev()
            .find(|t| id.is_some() && t.id() == id)
            .copied()
    };
    let working: Vec<AgentAtWork> = live
        .iter()
        .map(|c| {
            let task = by_id(c.task());
            AgentAtWork {
                task: c.task().map(String::from),
                name: capped(task.and_then(Task::name)),
                agent: c.agent().map(String::from),
                branch: c.branch().map(String::from),
                key: key(record, task),
            }
        })
        .collect();
    // A task the summary names (a dependency) as people read it, with task keys: this project's by its key, working
    // or archived, another project's by its key there (ADR-007 §7), else its ID
    let label = |id: &str| {
        let own = by_id(Some(id)).cloned().or_else(|| {
            store
                .get_archived_task(id)
                .ok()
                .flatten()
                .filter(|t| !t.is_empty())
                .cloned()
        });
        match (own, ForeignReference::parse(id)) {
            (Some(t), _) => label_of(&with_key(record, &t).into_value()),
            // One that can't be found there: its project's ID and the UUID's first 8 characters, as the dashboard
            // shortens it
            (None, Some(other)) => crate::foreign::label(&runtime, &other).unwrap_or_else(|| {
                format!(
                    "{}:{}",
                    other.project(),
                    other.task().chars().take(8).collect::<String>()
                )
            }),
            (None, None) => id.to_string(),
        }
    };
    let review_statuses = crate::query::ReviewStatuses::of(project);
    let review = |t: &Task| crate::waiting::review_of(t, &review_statuses.of_task(t));
    let shown = KeyContext {
        vocab,
        record,
        label: &label,
        review: &review,
    };
    // What the loop takes next with its default selection, by the very rule `atm loop next` follows
    let here = store.working_copy().map(atm_common::PathText::shown);
    // Live claims only, as `atm loop next` reads them (ATM-667)
    let live_claims = claims.live(current);
    let order = loop_order(
        vocab,
        record,
        &tasks,
        &live_claims,
        here.as_deref(),
        &Selection::default(),
        None,
        false,
        &archived,
        &foreign,
        current,
    )?;
    let next_up: Vec<NamedTask> = order
        .ready
        .iter()
        .take(NEXT_TASKS)
        .map(|t| NamedTask {
            id: t.id().map(String::from),
            name: capped(t.name()),
            key: key(record, Some(t)),
        })
        .collect();
    let todo = todo_order(vocab, &tasks, &kinds, &order.ready, &archived, &foreign)?;
    let mut last_task: Option<&Task> = None;
    for (t, k) in tasks.iter().zip(&kinds) {
        if *k != Some(Kind::Done) || t.completed_at().and_then(parse_iso).is_none() {
            continue;
        }
        if last_task.is_none_or(|l| t.completed_at() > l.completed_at()) {
            last_task = Some(t);
        }
    }
    let last_done = last_task.map(|t| FinishedTask {
        id: t.id().map(String::from),
        name: capped(t.name()),
        completed_at: t.completed_at().map(String::from),
        key: key(record, Some(t)),
    });

    let mut last: Option<i64> = None;
    for t in &tasks {
        let notes = t.notes().filter_map(|n| time_of(n.get("at")));
        for time in activity_times(t).chain(notes) {
            last = Some(last.map_or(time, |l| l.max(time)));
        }
    }

    let mut completions = [0u64; SUMMARY_DAYS];
    let today = day_of(current);
    for (t, k) in tasks.iter().zip(&kinds) {
        if *k != Some(Kind::Done) {
            continue;
        }
        if let Some(finished) = t.completed_at().and_then(parse_iso) {
            let age = today - day_of(finished);
            if let Ok(age) = usize::try_from(age)
                && age < SUMMARY_DAYS
            {
                completions[SUMMARY_DAYS - 1 - age] += 1;
            }
        }
    }

    // The tasks that need the user, as the dashboard's needsYouReason decides it: in review and waiting for the
    // reviewer, blocked on the user, or to do together with the user now: in the active sprint (any, without one) and
    // ready, its dependencies done (T-347)
    // The code reviews waiting on the user (ATM-606): a task in review whose review is one of them is waited on through
    // it, so it isn't counted again
    let waiting_reviews = crate::review_pages::waiting_reviews(project);
    let waiting_ids: std::collections::HashSet<&str> = waiting_reviews
        .iter()
        .map(|(h, _)| h.id.0.as_str())
        .collect();
    let through_review = |t: &Task| {
        t.code_reviews()
            .filter_map(|l| l.get("id").and_then(Value::as_str))
            .any(|id| waiting_ids.contains(id))
    };
    let active = active_sprint(vocab);
    let mut needs_you_tasks = Vec::new();
    for (t, k) in tasks.iter().zip(&kinds) {
        // atm's one rule (ATM-717, `waiting`), as each task's view has it; its dependencies looked up only for work
        // with the user, the one case they decide
        let with_user = t.is_with_user();
        let waiting_for: Vec<String> = if *k == Some(Kind::Todo) && with_user {
            unfinished_dependencies(vocab, &tasks, t, &archived, &foreign)?
                .into_iter()
                .map(|(d, _)| d)
                .collect()
        } else {
            Vec::new()
        };
        let answer = crate::waiting::of(
            vocab,
            t,
            crate::waiting::Context {
                ready: *k == Some(Kind::Todo) && waiting_for.is_empty(),
                waiting_for: &waiting_for,
                in_scope: crate::waiting::in_active_scope(vocab, t),
            },
        );
        let reason = match answer.needs_you {
            Some(crate::waiting::UserNeed::Review) if through_review(t) => None,
            Some(crate::waiting::UserNeed::Review) => Some(UserNeedReason::Review),
            Some(crate::waiting::UserNeed::Blocked) => Some(UserNeedReason::Blocked),
            Some(crate::waiting::UserNeed::Together) => Some(UserNeedReason::Together),
            None => None,
        };
        if let Some(reason) = reason {
            needs_you_tasks.push(TaskForYou {
                id: t.id().map(String::from),
                name: capped(t.name()),
                reason,
                key: key(record, Some(t)),
            });
        }
    }
    let reasons = |r: UserNeedReason| needs_you_tasks.iter().filter(|n| n.reason == r).count();

    let todo_refs: Vec<&Todo> = todo.iter().collect();
    let sprint_board = active.map(|a| {
        let pairs: Vec<(&Task, Option<Kind>)> = tasks
            .iter()
            .zip(&kinds)
            .filter(|(t, _)| in_sprint(vocab, t, a))
            .map(|(t, k)| (*t, *k))
            .collect();
        let (in_tasks, in_kinds): (Vec<&Task>, Vec<Option<Kind>>) = pairs.into_iter().unzip();
        let in_todo: Vec<&Todo> = todo
            .iter()
            .filter(|e| in_sprint(vocab, e.task, a))
            .collect();
        board(
            &shown, &in_tasks, &in_kinds, &in_todo, current, &live, false,
        )
    });

    Ok(ProjectSummary {
        total: tasks.len(),
        done,
        skipped,
        percent: overall,
        active_sprint: active_sprint_numbers(vocab, &tasks, &kinds, current),
        recent_sprints: recent_sprints(vocab, &tasks, &kinds, current),
        agents_working: live.len(),
        working,
        next: next_up,
        last_done,
        needs_you: NeedsYouCounts {
            review: reasons(UserNeedReason::Review),
            blocked_on_user: reasons(UserNeedReason::Blocked),
            together: reasons(UserNeedReason::Together),
            code_reviews: waiting_reviews.len(),
        },
        needs_you_tasks,
        needs_you_reviews: waiting_reviews
            .iter()
            .map(|(h, why)| ReviewForYou {
                id: h.id.0.clone(),
                reference: h.reference.clone(),
                title: capped(Some(&h.title)),
                why,
            })
            .collect(),
        git: git_summary(project, &tasks),
        description: description(record.description()),
        // Null without one
        key: project_key(record)
            .filter(|k| !k.is_empty())
            .map(String::from),
        last_activity: last.map(format_iso),
        completions_14d: completions,
        board: board(&shown, &tasks, &kinds, &todo_refs, current, &live, true),
        board_active_sprint: sprint_board,
        stats: project_stats(project, record, vocab, &tasks, current),
        // From the summary, no project's tasks loaded for it
        progress: crate::stats::overview(project, current * 1000)?,
        // ATM-761; an inbox that can't be read counts none
        inbox: InboxBadge {
            open: crate::inbox::open_count(project).unwrap_or(0),
            // A person here (ATM-810)
            questions: crate::inbox::questions_waiting(project).unwrap_or(0),
        },
    })
}

#[cfg(test)]
mod tests;
