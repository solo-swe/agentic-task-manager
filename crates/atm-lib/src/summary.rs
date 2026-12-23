//! A project's summary for the dashboard's overview, project selector and All projects board
//! (docs/multi-project-api.md §3.2): counts by status kind, the active and recent
//! sprints, who works on what, what the loop takes next, what needs the user, the git line, the board's columns and
//! the project's stats. Read-only.

use std::collections::HashMap;
use std::time::Duration;

use atm_common::keys::{key_of, keys_format, label_of, number_of, with_key};
use atm_common::rules::{ForeignDependency, natural_cmp, unfinished_dependencies};
use atm_common::task::{CodeReviewLink, Note};
use atm_common::{
    BlockedOn, Claim, ForeignReference, Instant, Kind, ProjectRecord, Result, Sprint, SprintState,
    Task, TaskHandle, TaskId, TaskKey, TaskReference, Vocabulary,
};

use crate::loop_rules::{Selection, loop_order};
use crate::project::Project;

mod view;
pub use view::{
    ActiveSprint, AgentAtWork, Board, BoardCard, BoardColumn, CardFacts, CardStats, FinishedTask,
    GitLine, InboxBadge, NamedTask, NeedsYouByScope, NeedsYouCounts, ProjectSummary,
    PullRequestLine, PullRequestState, ReviewForYou, SprintNumbers, TaskForYou, UserNeedReason,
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
/// How long a finished task stays on the All projects board.
const BOARD_DONE: Duration = Duration::from_hours(24);

/// The times a task's fields record, each when it has it: what its latest activity is the latest of, with its notes'.
fn activity_times(task: &Task) -> impl Iterator<Item = Instant> {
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
}

/// A name for the summary: at most 80 characters, the last one an ellipsis when cut.
fn capped(name: Option<&str>) -> String {
    let name = name.unwrap_or_default();
    if name.chars().count() <= NAME_CAP {
        return name.to_string();
    }
    name.chars().take(NAME_CAP - 1).collect::<String>() + "…"
}

/// `100 * part / whole`, rounded half to even.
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
pub(crate) fn sprint_numbers(sprint: &Sprint, own: &[Option<Kind>], now: Instant) -> SprintNumbers {
    SprintNumbers {
        id: sprint.id().clone(),
        state: sprint.state(),
        due: sprint.due().cloned(),
        release: sprint.release().cloned(),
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
    now: Instant,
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
    // Newest end first (one without an end last); a stable sort keeps equal ones in order
    ended.sort_by_key(|s| std::cmp::Reverse(s.ended_at()));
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
    now: Instant,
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
    let text = given.map(str::trim).filter(|t| !t.is_empty())?;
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
        let number = pr.number();
        let at = prs
            .iter()
            .position(|p| p.number == number)
            .unwrap_or_else(|| {
                prs.push(PullRequestLine {
                    number,
                    url: None,
                    state: PullRequestState::Open,
                });
                prs.len() - 1
            });
        let entry = &mut prs[at];
        if let Some(url) = pr.url().filter(|u| web_address(u)) {
            entry.url = Some(url.to_string());
        }
        if t.is_merged() {
            entry.state = PullRequestState::Merged;
        }
    }
    GitLine {
        branch: project.store().branch(),
        pr: prs.into_iter().max_by_key(|p| p.number),
    }
}

/// A task's key (ADR-007 §1), as the task views give it, in a keys-format project; none before task keys, or for no
/// task.
fn key(record: &ProjectRecord, task: Option<&Task>) -> Option<TaskKey> {
    task.and_then(|t| key_of(record, t))
}

/// What the summary needs to show tasks by their keys: the record, and how a task it names reads.
struct KeyContext<'a> {
    vocab: &'a Vocabulary,
    record: &'a ProjectRecord,
    /// A task (a dependency) by its label: its key, another project's by its key there, else
    /// its ID.
    label: &'a dyn Fn(&TaskReference) -> String,
    /// A task's code review, as its view's `derived.review` has it, for the review column's cards (ATM-832: All
    /// projects' board and List link it, as a project's cards do)
    review: &'a dyn Fn(&Task) -> Option<crate::waiting::ReviewLink>,
}

/// What a project's Kanban card shows, nothing more, and its column's `facts`.
fn board_card(shown: &KeyContext, task: &Task, facts: CardFacts) -> BoardCard {
    BoardCard {
        id: task.id().cloned(),
        name: capped(task.name()),
        task_type: task.task_type().cloned(),
        sprint: task.sprint().cloned(),
        priority: shown.vocab.priority_of(task),
        labels: task.labels().cloned().collect(),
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
    waits: Vec<TaskReference>,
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
        let waits: Vec<TaskReference> = unfinished_dependencies(vocab, all, t, archived, foreign)?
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
                _ => natural_cmp(shown_id(a.task), shown_id(b.task)),
            }
        })
    });
    Ok(entries)
}

/// A task's ID as the board orders by it: `None` for one without.
fn shown_id(task: &Task) -> &str {
    task.id().map_or("None", TaskId::as_str)
}

/// Since when a task is where it is: the time its state recorded, else when it was last changed.
fn since(task: &Task, recorded: Option<Instant>) -> Option<Instant> {
    recorded.or_else(|| task.updated_at())
}

/// The project's cards for the All projects board (T-257), one rule per column: every to-do task (`todo`, in the
/// board's order); everything in progress (longest running first), in review (longest waiting first) and blocked (on
/// the user first, then longest waiting); what was finished, newest first: in the last 24 hours, or all of it
/// without `recent_done` (a sprint's board shows all its tasks).
#[allow(clippy::too_many_lines)] // reason: one block per column
fn board(
    shown: &KeyContext,
    tasks: &[&Task],
    kinds: &[Option<Kind>],
    todo: &[&Todo],
    current: Instant,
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
            .find(|c| t.id().is_some_and(|id| c.task() == Some(id)))
            .and_then(Claim::agent)
            .filter(|a| **a != "")
            .cloned()
    };
    // Oldest first, one without a time first
    let mut active = of_kind(Kind::Active);
    active.sort_by_key(|t| t.started_at());
    let mut review = of_kind(Kind::Review);
    review.sort_by_key(|t| since(t, t.review_requested_at()));
    let mut blocked = of_kind(Kind::Blocked);
    blocked.sort_by_key(|t| {
        (
            t.waiting_on() != Some(BlockedOn::User),
            since(t, t.blocked_at()),
        )
    });
    let cutoff = current - BOARD_DONE;
    let mut done: Vec<&Task> = of_kind(Kind::Done)
        .into_iter()
        .filter(|t| !recent_done || t.completed_at().is_some_and(|f| f > cutoff))
        .collect();
    // One without a time first, then newest first
    done.sort_by_key(|t| {
        let at = t.completed_at();
        (at.is_some(), std::cmp::Reverse(at))
    });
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
                by: claimed_by(t).or_else(|| t.worked_by().cloned()),
                since: since(t, t.started_at()),
            };
            board_card(shown, t, facts)
        })
        .collect();
    let review_cards = review
        .iter()
        .map(|t| {
            let facts = CardFacts::Review {
                since: since(t, t.review_requested_at()),
                review: (shown.review)(t),
            };
            board_card(shown, t, facts)
        })
        .collect();
    let blocked_cards = blocked
        .iter()
        .map(|t| {
            let facts = CardFacts::Blocked {
                since: since(t, t.blocked_at()),
                waiting_on: t.waiting_on(),
                questions: t.questions().count(),
            };
            board_card(shown, t, facts)
        })
        .collect();
    let done_cards = done
        .iter()
        .map(|t| {
            let facts = CardFacts::Done {
                completed_at: t.completed_at(),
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
fn agent_minutes(vocab: &Vocabulary, tasks: &[&Task], current: Instant) -> i64 {
    let mut spans: Vec<(String, Vec<(Instant, Instant)>)> = Vec::new();
    for (i, t) in tasks.iter().enumerate() {
        let Some(work) = crate::work::work_of(vocab, t, current) else {
            continue;
        };
        for span in work.spans {
            if span.by.as_ref().is_some_and(|by| !by.is_agent()) {
                continue;
            }
            // Unattributed spans are each task's own
            let key = span
                .by
                .map_or_else(|| format!("\u{0}{i}"), |by| by.to_string());
            match spans.iter_mut().find(|(k, _)| *k == key) {
                Some((_, list)) => list.push((span.from, span.to)),
                None => spans.push((key, vec![(span.from, span.to)])),
            }
        }
    }
    let mut total = Duration::ZERO;
    let mut add = |from: Instant, to: Instant| total += to.duration_since(from).unwrap_or_default();
    for (_, mut list) in spans {
        list.sort_unstable();
        let mut end: Option<Instant> = None;
        for (s, e) in list {
            match end {
                Some(last) if s <= last => {
                    if e > last {
                        add(last, e);
                        end = Some(e);
                    }
                }
                _ => {
                    add(s, e);
                    end = Some(e);
                }
            }
        }
    }
    #[allow(clippy::cast_possible_truncation)]
    // reason: minutes of work, far below 2^63
    let minutes = (total.as_secs_f64() / 60.0).round_ties_even() as i64;
    minutes
}

/// The overview card's line (T-255): when the project started (its first task's `created_at`, else `meta.created`),
/// how many tasks it has, and the agent time, archived tasks included; an unreadable archive is left out.
fn project_stats(
    project: &Project,
    record: &ProjectRecord,
    vocab: &Vocabulary,
    tasks: &[&Task],
    current: Instant,
) -> CardStats {
    let archived = project.store().list_archived().unwrap_or_default();
    let ids: Vec<Option<&TaskId>> = tasks.iter().map(|t| t.id()).collect();
    let mut every: Vec<&Task> = tasks.to_vec();
    every.extend(archived.into_iter().filter(|t| !ids.contains(&t.id())));
    let mut created: Vec<Instant> = every.iter().filter_map(|t| t.created_at()).collect();
    if created.is_empty() {
        created.extend(record.created_at());
    }
    CardStats {
        started: created.iter().min().copied(),
        tasks: every.len(),
        agent_minutes: agent_minutes(vocab, &every, current),
    }
}

/// The day a time falls on (days since 1970), in UTC.
fn day_of(at: Instant) -> i64 {
    at.unix_seconds().div_euclid(86_400)
}

/// A project's numbers for the dashboard's overview and project selector (docs/multi-project-api.md §3.2), by status
/// kind as atm counts them everywhere else: done / (total - skipped), the active and recent sprints, live claims,
/// what needs the user, the latest activity and the completions of the last 14 days, the board and the stats.
///
/// # Errors
/// Task data that can't be read.
#[allow(clippy::too_many_lines)] // reason: one block per part of the summary
pub fn project_summary(project: &Project) -> Result<ProjectSummary> {
    let store = project.store();
    let record = store.record()?;
    let vocab = store.vocabulary()?;
    let tasks = store.list_tasks()?;
    let archived = |id: &TaskId| crate::query::archived_task(store, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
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
    let claims = project.local_record().read();
    let mut live: Vec<Claim> = claims
        .claims()
        .into_iter()
        .filter(|c| c.runs_at(current))
        .collect();
    live.sort_by_key(Claim::claimed_at);
    // The last task with an ID, as a dict of them by ID has it
    let by_id = |id: Option<&TaskId>| {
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
                task: c.task().cloned(),
                name: capped(task.and_then(Task::name)),
                agent: c.agent().cloned(),
                branch: c.branch().cloned(),
                key: key(record, task),
            }
        })
        .collect();
    // A task the summary names (a dependency) as people read it, with task keys: this project's by its key, working
    // or archived, another project's by its key there (ADR-007 §7), else its ID
    let label = |reference: &TaskReference| match reference {
        TaskReference::Task(id) => {
            let own = by_id(Some(id)).cloned().or_else(|| {
                store
                    .get_archived_task(id)
                    .ok()
                    .flatten()
                    .filter(|t| !t.is_empty())
                    .cloned()
            });
            own.map_or_else(|| id.to_string(), |t| label_of(&with_key(record, &t)))
        }
        // One that can't be found there: its project's ID and the UUID's first 8 characters, as the dashboard
        // shortens it
        TaskReference::Foreign(other) => {
            crate::foreign::label(runtime, other).unwrap_or_else(|| {
                format!(
                    "{}:{}",
                    other.project(),
                    other.task().as_str().chars().take(8).collect::<String>()
                )
            })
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
    let here = store
        .working_copy()
        .and_then(|folder| atm_common::WorktreePath::of(folder).ok());
    // Live claims only, as `atm loop next` reads them (ATM-667)
    let live_claims = claims.live(current);
    let order = loop_order(
        vocab,
        record,
        &tasks,
        &live_claims,
        here.as_ref(),
        &Selection::default(),
        None,
        false,
        &archived,
        &foreign,
        current,
    );
    let order = order?;
    let next_up: Vec<NamedTask> = order
        .ready
        .iter()
        .take(NEXT_TASKS)
        .map(|t| NamedTask {
            id: t.id().cloned(),
            name: capped(t.name()),
            key: key(record, Some(t)),
        })
        .collect();
    let todo = todo_order(vocab, &tasks, &kinds, &order.ready, &archived, &foreign)?;
    let mut last_task: Option<&Task> = None;
    for (t, k) in tasks.iter().zip(&kinds) {
        if *k != Some(Kind::Done) || t.completed_at().is_none() {
            continue;
        }
        if last_task.is_none_or(|l| t.completed_at() > l.completed_at()) {
            last_task = Some(t);
        }
    }
    let last_done = last_task.map(|t| FinishedTask {
        id: t.id().cloned(),
        name: capped(t.name()),
        completed_at: t.completed_at(),
        key: key(record, Some(t)),
    });

    let mut last: Option<Instant> = None;
    for t in &tasks {
        let notes = t.notes().filter_map(Note::at);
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
        if let Some(finished) = t.completed_at() {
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
    let waiting_ids: std::collections::HashSet<&atm_common::review::ReviewId> = waiting_reviews
        .iter()
        .map(|w| &w.review.identity().id)
        .collect();
    let through_review = |t: &Task| {
        t.code_reviews()
            .filter_map(CodeReviewLink::id)
            .any(|id| waiting_ids.contains(id))
    };
    let active = active_sprint(vocab);
    let mut needs_you_tasks = Vec::new();
    // By Settings' scope (ATM-1094): every task's needs, and the active sprint's
    let mut by_scope = NeedsYouByScope {
        all: NeedsYouCounts::default(),
        active_sprint: NeedsYouCounts::default(),
    };
    for (t, k) in tasks.iter().zip(&kinds) {
        // atm's one rule (ATM-717, `waiting`), as each task's view has it; its dependencies looked up only for work
        // with the user, the one case they decide
        let with_user = t.is_with_user();
        let waiting_for: Vec<TaskReference> = if *k == Some(Kind::Todo) && with_user {
            unfinished_dependencies(vocab, &tasks, t, &archived, &foreign)?
                .into_iter()
                .map(|(d, _)| d)
                .collect()
        } else {
            Vec::new()
        };
        let in_active = crate::waiting::in_active_scope(vocab, t);
        // Asked as if in scope, so work together out of the active sprint is counted in `all` too
        let answer = crate::waiting::of(
            vocab,
            t,
            crate::waiting::Context {
                ready: *k == Some(Kind::Todo) && waiting_for.is_empty(),
                waiting_for: &waiting_for,
                in_scope: true,
            },
        );
        let any_scope = match answer.needs_you {
            Some(crate::waiting::UserNeed::Review) if through_review(t) => None,
            Some(crate::waiting::UserNeed::Review) => Some(UserNeedReason::Review),
            Some(crate::waiting::UserNeed::Blocked) => Some(UserNeedReason::Blocked),
            Some(crate::waiting::UserNeed::Together) => Some(UserNeedReason::Together),
            None => None,
        };
        if let Some(reason) = any_scope {
            by_scope.all.add(reason);
            if in_active {
                by_scope.active_sprint.add(reason);
            }
        }
        // The summary's own list and counts, as before: work together only in the active sprint
        let reason = any_scope.filter(|r| *r != UserNeedReason::Together || in_active);
        if let Some(reason) = reason {
            needs_you_tasks.push(TaskForYou {
                id: t.id().cloned(),
                name: capped(t.name()),
                reason,
                key: key(record, Some(t)),
            });
        }
    }
    let reasons = |r: UserNeedReason| needs_you_tasks.iter().filter(|n| n.reason == r).count();
    by_scope.all.code_reviews = waiting_reviews.len();
    by_scope.active_sprint.code_reviews = match active {
        None => waiting_reviews.len(),
        Some(a) => {
            // A task of the active sprint, by the handle a review names it with: its key, or its ID (`T-1` reads as
            // either)
            let names_sprint_task = |h: &TaskHandle| {
                tasks.iter().any(|t| {
                    in_sprint(vocab, t, a)
                        && (key(record, Some(t)).is_some_and(|k| h.is_named(&k.to_string()))
                            || t.id().is_some_and(|id| h.is_named(id.as_ref())))
                })
            };
            waiting_reviews
                .iter()
                .filter(|w| {
                    w.review.covers().is_empty() || w.review.covers().iter().any(names_sprint_task)
                })
                .count()
        }
    };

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
        needs_you_by_scope: by_scope,
        needs_you_tasks,
        needs_you_reviews: waiting_reviews
            .iter()
            .map(|w| ReviewForYou {
                id: w.review.identity().id.clone(),
                reference: w.review.identity().reference.clone(),
                title: capped(Some(w.review.data().title.as_str())),
                why: w.reason,
            })
            .collect(),
        git: git_summary(project, &tasks),
        description: description(record.description()),
        // Null without one
        key: record.key().cloned(),
        last_activity: last,
        completions_14d: completions,
        board: board(&shown, &tasks, &kinds, &todo_refs, current, &live, true),
        board_active_sprint: sprint_board,
        stats: project_stats(project, record, vocab, &tasks, current),
        // From the summary, no project's tasks loaded for it
        progress: crate::stats::overview(project, current)?,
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
