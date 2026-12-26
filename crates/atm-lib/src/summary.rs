use std::collections::HashMap;
use std::time::Duration;

use atm_common::keys::{key_of, keys_format, label_of, number_of, with_key};
use atm_common::rules::{ForeignDependency, natural_cmp, unfinished_dependencies};
use atm_common::task::Note;
use atm_common::task_page::ListCount;
use atm_common::{
    BlockedOn, Claim, ForeignReference, Instant, Kind, ProjectRecord, Result, Sprint, SprintId,
    SprintState, Task, TaskHandle, TaskId, TaskKey, TaskReference, Vocabulary,
};
use atm_db::{Dao, Field, FieldValue, Query};

use crate::loop_rules::{Selection, loop_order};
use crate::project::Project;
use crate::work::Span;

mod history;
mod view;
pub use history::ProjectHistory;
pub(crate) use history::TaskFacts;
pub use view::{
    ActiveSprint, AgentAtWork, Board, BoardCard, BoardColumn, CardFacts, CardStats, FinishedTask,
    GitLine, InboxBadge, NamedTask, NeedsYouByScope, NeedsYouCounts, ProjectSummary,
    PullRequestLine, PullRequestState, ReviewForYou, SprintNumbers, TaskForYou, UserNeedReason,
};

const SUMMARY_DAYS: usize = 14;
const RECENT_SPRINTS: usize = 4;
const NEXT_TASKS: usize = 2;
const NAME_CAP: usize = 80;
const DESCRIPTION_CAP: usize = 200;
const BOARD_CAP: usize = 30;
const BOARD_READY_CAP: usize = 10;
const BOARD_DONE: Duration = Duration::from_hours(24);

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

fn last_activity_of(task: &Task) -> Option<Instant> {
    activity_times(task)
        .chain(task.notes().filter_map(Note::at))
        .max()
}

fn capped_to(name: &str, cap: usize) -> String {
    if name.chars().count() <= cap {
        return name.to_string();
    }
    name.chars().take(cap - 1).collect::<String>() + "…"
}

fn capped(name: Option<&str>) -> String {
    capped_to(name.unwrap_or_default(), NAME_CAP)
}

pub(crate) fn percent(part: usize, whole: usize) -> i64 {
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    let value = (100.0 * part as f64 / whole as f64).round_ties_even() as i64;
    value
}

pub(crate) fn sprint_numbers(sprint: &Sprint, own: &[Option<Kind>], now: Instant) -> SprintNumbers {
    SprintNumbers {
        id: sprint.id().clone(),
        state: sprint.state(),
        due: sprint.due().cloned(),
        release: sprint.release().cloned(),
        progress: crate::sprints::SprintProgress::of(own),
        deadline: crate::sprints::SprintDeadline::of(sprint, now),
    }
}

type SprintKind = (Option<SprintId>, Option<Kind>);

fn kinds_by_sprint(placed: &[SprintKind]) -> HashMap<SprintId, Vec<Option<Kind>>> {
    let mut own: HashMap<SprintId, Vec<Option<Kind>>> = HashMap::new();
    for (sprint, kind) in placed {
        if let Some(sprint) = sprint {
            own.entry(sprint.clone()).or_default().push(*kind);
        }
    }
    own
}

fn recent_sprints(
    vocab: &Vocabulary,
    placed: &[SprintKind],
    now: Instant,
) -> Option<Vec<SprintNumbers>> {
    if vocab.sprints.is_empty() {
        return None;
    }
    let own = kinds_by_sprint(placed);
    let with_tasks: Vec<&Sprint> = vocab
        .sprints
        .iter()
        .filter(|s| own.contains_key(s.id()))
        .collect();
    let closed = |s: &Sprint| s.state() == SprintState::Closed;
    let mut chosen: Vec<&SprintId> = with_tasks
        .iter()
        .filter(|s| !closed(s))
        .take(RECENT_SPRINTS)
        .map(|s| s.id())
        .collect();
    let mut ended: Vec<&Sprint> = with_tasks.iter().copied().filter(|s| closed(s)).collect();
    ended.sort_by_key(|s| std::cmp::Reverse(s.ended_at()));
    let room = RECENT_SPRINTS - chosen.len();
    chosen.extend(ended.iter().take(room).map(|s| s.id()));
    Some(
        with_tasks
            .iter()
            .filter(|s| chosen.contains(&s.id()))
            .map(|s| sprint_numbers(s, &own[s.id()], now))
            .collect(),
    )
}

fn active_sprint_numbers(
    vocab: &Vocabulary,
    placed: &[SprintKind],
    now: Instant,
) -> Option<ActiveSprint> {
    let active = vocab.active_sprint()?;
    let own: Vec<Option<Kind>> = placed
        .iter()
        .filter(|(sprint, _)| sprint.as_ref() == Some(active.id()))
        .map(|(_, kind)| *kind)
        .collect();
    Some(ActiveSprint {
        numbers: sprint_numbers(active, &own, now),
        goal: active.goal().map(String::from),
    })
}

fn sprint_id_of(vocab: &Vocabulary, task: &Task) -> Option<SprintId> {
    vocab.sprint_of(task).map(|s| s.id().clone())
}

fn description(given: Option<&str>) -> Option<String> {
    let text = given.map(str::trim).filter(|t| !t.is_empty())?;
    if text.chars().count() <= DESCRIPTION_CAP {
        return Some(text.to_string());
    }
    Some(text.chars().take(DESCRIPTION_CAP - 1).collect::<String>() + "…")
}

use atm_common::repository::web_address;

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

fn key(record: &ProjectRecord, task: Option<&Task>) -> Option<TaskKey> {
    task.and_then(|t| key_of(record, t))
}

struct KeyContext<'a> {
    vocab: &'a Vocabulary,
    record: &'a ProjectRecord,
    label: &'a dyn Fn(&TaskReference) -> String,
    review: &'a dyn Fn(&Task) -> Option<crate::waiting::ReviewLink>,
}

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

fn board_column(cards: Vec<BoardCard>, cap: usize) -> BoardColumn {
    BoardColumn {
        count: cards.len(),
        cards: cards.into_iter().take(cap).collect(),
    }
}

struct Todo<'t> {
    task: &'t Task,
    waits: Vec<TaskReference>,
}

fn todo_order<'t>(
    vocab: &Vocabulary,
    open: &[&'t Task],
    all: &[&Task],
    kinds: &[Option<Kind>],
    loop_ready: &[&Task],
    archived: &atm_common::rules::ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Vec<Todo<'t>>> {
    let rank = |t: &Task| loop_ready.iter().position(|r| r.id() == t.id());
    let mut entries = Vec::new();
    for (t, k) in open.iter().zip(kinds) {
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
        key(a)
            .cmp(&key(b))
            .then_with(|| match (number_of(a.task), number_of(b.task)) {
                (Some(x), Some(y)) => x.cmp(&y),
                _ => natural_cmp(shown_id(a.task), shown_id(b.task)),
            })
    });
    Ok(entries)
}

fn shown_id(task: &Task) -> &str {
    task.id().map_or("None", TaskId::as_str)
}

fn since(task: &Task, recorded: Option<Instant>) -> Option<Instant> {
    recorded.or_else(|| task.updated_at())
}

struct DoneColumn {
    count: usize,
    tasks: Vec<Task>,
}

fn board(
    shown: &KeyContext,
    open: &[&Task],
    kinds: &[Option<Kind>],
    todo: &[&Todo],
    live: &[Claim],
    done: &DoneColumn,
) -> Board {
    let of_kind = |kind: Kind| -> Vec<&Task> {
        open.iter()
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
    let todo_cards = todo
        .iter()
        .map(|e| {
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
        .tasks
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
        done: BoardColumn {
            count: done.count,
            cards: done_cards,
        },
    }
}

fn done_column(
    project: &Project,
    history: &ProjectHistory,
    keeps: impl Fn(&TaskFacts) -> bool,
) -> Result<DoneColumn> {
    let mut done: Vec<&TaskFacts> = history
        .tasks()
        .filter(|f| !f.archived && f.kind == Some(Kind::Done) && keeps(f))
        .collect();
    done.sort_by(|a, b| {
        let at = |f: &TaskFacts| {
            let at = f.task.completed_at();
            (at.is_some(), std::cmp::Reverse(at))
        };
        at(a)
            .cmp(&at(b))
            .then_with(|| shown_id(&a.task).cmp(shown_id(&b.task)))
    });
    let shown: Vec<TaskId> = done
        .iter()
        .take(BOARD_CAP)
        .filter_map(|f| f.id().cloned())
        .collect();
    let read = project.data().tasks_with_ids(&shown)?;
    let tasks = shown
        .iter()
        .filter_map(|id| read.iter().find(|t| t.id() == Some(id)).cloned())
        .collect();
    Ok(DoneColumn {
        count: done.len(),
        tasks,
    })
}

fn agent_minutes<'s>(works: impl Iterator<Item = &'s [Span]>) -> i64 {
    let mut spans: Vec<(String, Vec<(Instant, Instant)>)> = Vec::new();
    for (i, work) in works.enumerate() {
        for span in work {
            if span.by.as_ref().is_some_and(|by| !by.is_agent()) {
                continue;
            }
            let key = span
                .by
                .as_ref()
                .map_or_else(|| format!("\u{0}{i}"), ToString::to_string);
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
    let minutes = (total.as_secs_f64() / 60.0).round_ties_even() as i64;
    minutes
}

fn day_of(at: Instant) -> i64 {
    at.unix_seconds().div_euclid(86_400)
}

fn count_of(project: &Project, query: &Query) -> Result<usize> {
    let counted: ListCount = project.data().view().task_dao()?.count(query)?;
    Ok(usize::try_from(counted.get()).unwrap_or(usize::MAX))
}

fn open_tasks(project: &Project, vocab: &Vocabulary) -> Result<Vec<Task>> {
    let data = project.data();
    let open = [Kind::Todo, Kind::Active, Kind::Review, Kind::Blocked]
        .into_iter()
        .flat_map(|kind| vocab.statuses_of(kind))
        .map(|status| FieldValue::Text(status.as_str().to_owned()))
        .collect();
    let status = Field::named("status");
    let mut tasks = data.tasks(&Query::new().one_of(status, open))?;
    tasks.extend(data.tasks(&Query::new().empty(status))?);
    Ok(tasks)
}

fn waiting_answers(
    vocab: &Vocabulary,
    open: &[&Task],
    kinds: &[Option<Kind>],
    waits_of: &dyn Fn(&Task) -> Vec<TaskReference>,
) -> Vec<crate::waiting::Answer> {
    open.iter()
        .zip(kinds)
        .map(|(t, k)| {
            let waiting_for = if *k == Some(Kind::Todo) {
                waits_of(t)
            } else {
                Vec::new()
            };
            crate::waiting::of(
                vocab,
                t,
                crate::waiting::Context {
                    ready: *k == Some(Kind::Todo) && waiting_for.is_empty(),
                    waiting_for: &waiting_for,
                    in_scope: true,
                },
            )
        })
        .collect()
}

#[cfg(test)]
pub(crate) fn progress_at(
    project: &Project,
    now: Instant,
) -> Result<crate::stats::ProgressOverview> {
    let history = ProjectHistory::read(project)?;
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let open_held = open_tasks(project, vocab)?;
    let open: Vec<&Task> = open_held.iter().collect();
    let kinds: Vec<Option<Kind>> = open.iter().map(|t| t.kind(vocab)).collect();
    let archived = |id: &TaskId| crate::query::archived_task(&data, id);
    let none = |_: &ForeignReference| None;
    let waits_of = |t: &Task| -> Vec<TaskReference> {
        unfinished_dependencies(vocab, &open, t, &archived, &none)
            .unwrap_or_default()
            .into_iter()
            .map(|(d, _)| d)
            .collect()
    };
    let answers = waiting_answers(vocab, &open, &kinds, &waits_of);
    let open_ids: Vec<Option<&TaskId>> = open.iter().map(|t| t.id()).collect();
    let finished: Vec<&TaskFacts> = history
        .tasks()
        .filter(|f| !open_ids.contains(&f.id()))
        .collect();
    crate::stats::overview(
        project,
        crate::stats::OverviewTasks {
            open: &open,
            answers: &answers,
            finished: &finished,
        },
        now,
    )
}

/// A project's numbers for the dashboard's overview and project selector (docs/multi-project-api.md §3.2), by status
/// kind as atm counts them everywhere else, read whole.
///
/// # Errors
/// Task data that can't be read.
pub fn project_summary(project: &Project) -> Result<ProjectSummary> {
    project_summary_of(project, &ProjectHistory::read(project)?)
}

/// A project's numbers for the dashboard's overview and project selector (docs/multi-project-api.md §3.2), by status
/// kind as atm counts them everywhere else: done / (total - skipped), the active and recent sprints, live claims,
/// what needs the user, the latest activity and the completions of the last 14 days, the board and the stats. Its
/// finished tasks are `history`'s; only its unfinished tasks are read, and the few finished ones its boards show.
///
/// # Errors
/// Task data that can't be read.
#[allow(clippy::too_many_lines, reason = "one block per part of the summary")]
pub fn project_summary_of(project: &Project, history: &ProjectHistory) -> Result<ProjectSummary> {
    let data = project.data();
    let vocab = &data.vocabulary()?;
    let record = &data.settings()?;
    let open_held = open_tasks(project, vocab)?;
    let open: Vec<&Task> = open_held.iter().collect();
    let dependencies = data.dependencies_of(&open_held)?;
    let mut all: Vec<&Task> = open.clone();
    all.extend(
        dependencies
            .iter()
            .filter(|d| !open.iter().any(|t| t.id() == d.id())),
    );
    let finished: Vec<&TaskFacts> = history.tasks().filter(|f| !f.archived).collect();
    let archived = |id: &TaskId| crate::query::archived_task(&data, id);
    let runtime = project.runtime();
    let foreign = |other: &ForeignReference| crate::foreign::status(runtime, other);
    let kinds: Vec<Option<Kind>> = open.iter().map(|t| t.kind(vocab)).collect();
    let total = count_of(project, &Query::new())?;
    let done = count_of(project, &crate::query::of_statuses(vocab, Kind::Done))?;
    let skipped = count_of(project, &crate::query::of_statuses(vocab, Kind::Skipped))?;
    let counted = total - skipped.min(total);
    let overall = if counted > 0 {
        percent(done, counted)
    } else if skipped > 0 {
        100
    } else {
        0
    };
    let placed: Vec<SprintKind> = open
        .iter()
        .zip(&kinds)
        .map(|(t, k)| (sprint_id_of(vocab, t), *k))
        .chain(finished.iter().map(|f| (f.sprint.clone(), f.kind)))
        .collect();

    let current = project.now();
    let claims = project.local_record().read();
    let mut live: Vec<Claim> = claims
        .claims()
        .into_iter()
        .filter(|c| c.runs_at(current))
        .collect();
    live.sort_by_key(Claim::claimed_at);
    let by_id = |id: Option<&TaskId>| {
        all.iter()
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
    let label = |reference: &TaskReference| match reference {
        TaskReference::Task(id) => {
            let own = by_id(Some(id))
                .cloned()
                .or_else(|| crate::query::archived_task(&data, id).ok().flatten());
            own.map_or_else(|| id.to_string(), |t| label_of(&with_key(record, &t)))
        }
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
    let review_statuses = crate::query::ReviewStatuses::of(project, &open);
    let review = |t: &Task| crate::waiting::review_of(t, &review_statuses.of_task(t));
    let shown = KeyContext {
        vocab,
        record,
        label: &label,
        review: &review,
    };
    let here = data
        .store()
        .working_copy()
        .and_then(|folder| atm_common::WorktreePath::of(folder).ok());
    let live_claims = claims.live(current);
    let order = loop_order(
        vocab,
        record,
        &all,
        &live_claims,
        here.as_ref(),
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
            id: t.id().cloned(),
            name: capped(t.name()),
            key: key(record, Some(t)),
        })
        .collect();
    let todo = todo_order(
        vocab,
        &open,
        &all,
        &kinds,
        &order.ready,
        &archived,
        &foreign,
    )?;
    let last_done = finished
        .iter()
        .filter(|f| f.kind == Some(Kind::Done) && f.task.completed_at().is_some())
        .max_by_key(|f| f.task.completed_at())
        .map(|f| FinishedTask {
            id: f.id().cloned(),
            name: capped(f.task.name()),
            completed_at: f.task.completed_at(),
            key: f.key.clone(),
        });

    let last = open
        .iter()
        .filter_map(|t| last_activity_of(t))
        .chain(finished.iter().filter_map(|f| f.last_activity))
        .max();

    let mut completions = [0u64; SUMMARY_DAYS];
    let today = day_of(current);
    for f in &finished {
        if f.kind != Some(Kind::Done) {
            continue;
        }
        if let Some(at) = f.task.completed_at() {
            let age = today - day_of(at);
            if let Ok(age) = usize::try_from(age)
                && age < SUMMARY_DAYS
            {
                completions[SUMMARY_DAYS - 1 - age] += 1;
            }
        }
    }

    let waiting_reviews = crate::review_pages::waiting_reviews(project);
    let waiting_ids: std::collections::HashSet<&atm_common::review::ReviewId> = waiting_reviews
        .iter()
        .map(|w| &w.review.identity().id)
        .collect();
    let through_review = |t: &Task| {
        t.code_reviews()
            .filter_map(atm_common::task::CodeReviewLink::id)
            .any(|id| waiting_ids.contains(id))
    };
    let active = vocab.active_sprint();
    let mut needs_you_tasks = Vec::new();
    let mut by_scope = NeedsYouByScope {
        all: NeedsYouCounts::default(),
        active_sprint: NeedsYouCounts::default(),
    };
    let waits_of = |t: &Task| -> Vec<TaskReference> {
        todo.iter()
            .find(|e| e.task.id() == t.id())
            .map(|e| e.waits.clone())
            .unwrap_or_default()
    };
    let answers = waiting_answers(vocab, &open, &kinds, &waits_of);
    for (t, answer) in open.iter().zip(&answers) {
        let in_active = crate::waiting::in_active_scope(vocab, t);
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
            let in_sprint: Vec<(Option<TaskKey>, Option<&TaskId>)> = open
                .iter()
                .filter(|t| sprint_id_of(vocab, t).as_ref() == Some(a.id()))
                .map(|t| (key(record, Some(t)), t.id()))
                .chain(
                    finished
                        .iter()
                        .filter(|f| f.sprint.as_ref() == Some(a.id()))
                        .map(|f| (f.key.clone(), f.id())),
                )
                .collect();
            let names_sprint_task = |h: &TaskHandle| {
                in_sprint.iter().any(|(k, id)| {
                    k.as_ref().is_some_and(|k| h.is_named(&k.to_string()))
                        || id.is_some_and(|id| h.is_named(id.as_ref()))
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
    let cutoff = current - BOARD_DONE;
    let recent = done_column(project, history, |f| {
        f.task.completed_at().is_some_and(|at| at > cutoff)
    })?;
    let sprint_board = match active {
        None => None,
        Some(a) => {
            let in_active = |t: &Task| sprint_id_of(vocab, t).as_ref() == Some(a.id());
            let pairs: Vec<(&Task, Option<Kind>)> = open
                .iter()
                .zip(&kinds)
                .filter(|(t, _)| in_active(t))
                .map(|(t, k)| (*t, *k))
                .collect();
            let (in_tasks, in_kinds): (Vec<&Task>, Vec<Option<Kind>>) = pairs.into_iter().unzip();
            let in_todo: Vec<&Todo> = todo.iter().filter(|e| in_active(e.task)).collect();
            let sprint_done = done_column(project, history, |f| f.sprint.as_ref() == Some(a.id()))?;
            Some(board(
                &shown,
                &in_tasks,
                &in_kinds,
                &in_todo,
                &live,
                &sprint_done,
            ))
        }
    };

    let with_prs: Vec<&Task> = open
        .iter()
        .copied()
        .chain(finished.iter().map(|f| &f.task))
        .collect();
    let open_ids: Vec<Option<&TaskId>> = open.iter().map(|t| t.id()).collect();
    let every: Vec<&TaskFacts> = history
        .tasks()
        .filter(|f| !open_ids.contains(&f.id()))
        .collect();
    let open_work: Vec<Vec<Span>> = open
        .iter()
        .map(|t| {
            crate::work::work_of(vocab, t, current)
                .map(|w| w.spans)
                .unwrap_or_default()
        })
        .collect();
    let mut created: Vec<Instant> = open
        .iter()
        .filter_map(|t| t.created_at())
        .chain(every.iter().filter_map(|f| f.task.created_at()))
        .collect();
    if created.is_empty() {
        created.extend(record.created_at());
    }
    let stats = CardStats {
        started: created.iter().min().copied(),
        tasks: open.len() + every.len(),
        agent_minutes: agent_minutes(
            every
                .iter()
                .map(|f| f.spans.as_slice())
                .chain(open_work.iter().map(Vec::as_slice)),
        ),
    };
    let progress = crate::stats::overview(
        project,
        crate::stats::OverviewTasks {
            open: &open,
            answers: &answers,
            finished: &every,
        },
        current,
    )?;

    Ok(ProjectSummary {
        total,
        done,
        skipped,
        percent: overall,
        active_sprint: active_sprint_numbers(vocab, &placed, current),
        recent_sprints: recent_sprints(vocab, &placed, current),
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
        git: git_summary(project, &with_prs),
        description: description(record.description()),
        key: record.key().cloned(),
        last_activity: last,
        completions_14d: completions,
        board: board(&shown, &open, &kinds, &todo_refs, &live, &recent),
        board_active_sprint: sprint_board,
        stats,
        progress,
        inbox: InboxBadge {
            open: crate::inbox::open_count(project).unwrap_or(0),
            questions: crate::inbox::questions_waiting(project).unwrap_or(0),
        },
    })
}

#[cfg(test)]
mod tests;
