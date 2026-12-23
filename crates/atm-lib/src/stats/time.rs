//! Where the time went (docs/activity-popup-review.md §3.1, §5), the project's numbers (docs/project-stats-proposal.md
//! §4) and the time per task. Work is atm's ([`crate::work`]); agent time adds up parallel agents, each agent's
//! overlapping stretches merged first.

use std::collections::HashMap;

use atm_common::project_info::{Workflow, WorkflowType};
use atm_common::{Actor, BlockedOn, Kind, ProjectRecord, TaskId, TaskKey, Vocabulary};
use serde::Serialize;

use super::Item;
use super::intervals::{Interval, clip, covered, gaps, median, merge, subtract};
use crate::waiting::WaitParty;

/// Shorter pauses (an agent picking up the next task) aren't idle.
pub const MIN_IDLE_MS: i64 = 10 * 60_000;

/// Time split three ways from the first work on: agents working (at least one at work, and the short pauses between
/// tasks), waiting on you (no agent working while a task is in review or blocked on the user), idle (the rest, in
/// stretches of at least [`MIN_IDLE_MS`]).
/// Served with `waiting` and `idle` as `[start, end]` pairs, for a chart's buckets.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TimeUse {
    pub from: i64,
    pub to: i64,
    pub working_ms: i64,
    pub waiting_ms: i64,
    pub idle_ms: i64,
    /// Work time with parallel agents added up.
    pub agent_ms: i64,
    /// The most agents working at the same moment.
    pub max_agents: usize,
    #[serde(serialize_with = "pairs")]
    #[specta(type = Vec<[i64; 2]>)]
    pub waiting: Vec<Interval>,
    #[serde(serialize_with = "pairs")]
    #[specta(type = Vec<[i64; 2]>)]
    pub idle: Vec<Interval>,
}

#[allow(clippy::ptr_arg)] // reason: serde's serialize_with passes a reference to the field
fn pairs<S: serde::Serializer>(list: &Vec<Interval>, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.collect_seq(list.iter().map(|i| [i.start, i.end]))
}

/// When the project ran: from its first start to now while tasks are open, else to its last completion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct ActiveSpan {
    pub from: i64,
    pub to: i64,
    /// Whether tasks are still open.
    pub ongoing: bool,
}

/// The tasks, counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskCounts {
    pub total: usize,
    pub done: usize,
    /// Neither done nor skipped.
    pub open: usize,
    pub skipped: usize,
}

/// The sprints, counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct SprintCounts {
    pub total: usize,
    pub closed: usize,
}

/// The project's numbers over its whole history (T-253).
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct ProjectNumbers {
    /// Its first task's creation, else the task data's.
    pub started: Option<i64>,
    /// None before any task started.
    pub duration: Option<ActiveSpan>,
    pub tasks: TaskCounts,
    pub sprints: SprintCounts,
    /// The tasks with a commit recorded.
    pub task_commits: usize,
    /// The pull requests recorded; none for a project that pushes directly and has none.
    pub pull_requests: Option<usize>,
    /// The agents' time, parallel agents added up: in all, alone, and with you.
    pub agent_ms: i64,
    pub alone_ms: i64,
    pub with_you_ms: i64,
    /// The most agents at work at once.
    pub max_agents: usize,
    /// Agent time over the time any agent worked; none without agent work.
    pub parallelism: Option<f64>,
}

/// A done task's work time, in a histogram's bin or among the slowest.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TimedTask {
    pub id: TaskId,
    pub key: Option<TaskKey>,
    pub name: Option<String>,
    pub minutes: f64,
    /// Done together with the user.
    pub with_you: bool,
}

/// A histogram's bin: the tasks whose minutes are from `from` up to `to` (none: no end), alone and with you apart.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
pub struct TimeBin {
    pub from: u32,
    pub to: Option<u32>,
    pub label: String,
    pub alone: Vec<TimedTask>,
    pub with_you: Vec<TimedTask>,
}

/// Every done task's work time, binned (T-254), with its medians, range, average and the five slowest tasks; tasks with
/// no work are left out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
pub struct Histogram {
    pub bins: Vec<TimeBin>,
    pub median_alone: Option<f64>,
    pub median_with_you: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub average: Option<f64>,
    pub slowest: Vec<TimedTask>,
}

/// When the task waited on you: each review round (`reviews`; the one now while atm says it waits on its reviewer or
/// you) and each block on the user (`blocks`; the one now); a done task's review from files before `reviews`.
fn waiting_intervals(item: &Item, now: i64) -> Vec<Interval> {
    let mut out = Vec::new();
    let mut add = |from: Option<i64>, to: Option<i64>| {
        if let (Some(start), Some(end)) = (from, to)
            && end > start
        {
            out.push(Interval { start, end });
        }
    };
    for r in item.task.review_rounds() {
        add(super::ms(r.from()), super::ms(r.to()));
    }
    for b in item.task.blocks() {
        if b.on() == Some(BlockedOn::User) {
            add(super::ms(b.from()), super::ms(b.to()));
        }
    }
    let requested = item.task.review_requested_at();
    let recorded = item.task.review_rounds().any(|r| r.from() == requested);
    let on_you = matches!(item.waiting_on, Some(WaitParty::Reviewer | WaitParty::User));
    match item.kind {
        Some(Kind::Review) if on_you => add(super::ms(requested), Some(now)),
        Some(Kind::Done) if !recorded => {
            add(super::ms(requested), super::ms(item.task.completed_at()));
        }
        Some(Kind::Blocked) if item.task.waiting_on() == Some(BlockedOn::User) => {
            add(super::ms(item.task.blocked_at()), Some(now));
        }
        _ => {}
    }
    out
}

/// The work of `items` as (who did it, the stretch): the stretch's own `by`, else who started the task, else nobody.
fn work_of(items: &[&Item]) -> Vec<(Option<Actor>, Interval)> {
    items
        .iter()
        .flat_map(|item| {
            item.spans
                .iter()
                .filter(|s| s.1 > s.0)
                .map(move |(start, end, by)| {
                    let who = by.clone().or_else(|| item.started_by().cloned());
                    (
                        who,
                        Interval {
                            start: *start,
                            end: *end,
                        },
                    )
                })
        })
        .collect()
}

/// Each agent's stretches merged (an agent on two tasks counts once; a stretch with nobody is its own), and the most at
/// once.
fn agents_at_work(work: &[(Option<Actor>, Interval)]) -> (Vec<Interval>, usize) {
    let mut per_agent: HashMap<String, Vec<Interval>> = HashMap::new();
    for (n, (who, iv)) in work.iter().enumerate() {
        let key = who
            .as_ref()
            .map(ToString::to_string)
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| format!("\u{0}{n}"));
        per_agent.entry(key).or_default().push(*iv);
    }
    let spans: Vec<Interval> = per_agent.values().flat_map(|l| merge(l)).collect();
    let mut edges: Vec<(i64, i32)> = spans
        .iter()
        .flat_map(|s| [(s.start, 1), (s.end, -1)])
        .collect();
    edges.sort_unstable();
    let (mut current, mut most) = (0i32, 0i32);
    for (_, d) in edges {
        current += d;
        most = most.max(current);
    }
    (spans, usize::try_from(most).unwrap_or(0))
}

/// Where the time went in `period` (none: from the first work to now), or none when no work falls in it.
#[must_use]
pub(super) fn time_use(items: &[&Item], period: Option<Interval>, now: i64) -> Option<TimeUse> {
    let work = work_of(items);
    let first = work.iter().map(|(_, iv)| iv.start).min()?;
    let from = period.map_or(first, |p| p.start.max(first));
    let to = period.map_or(now, |p| p.end.min(now));
    if to <= from {
        return None;
    }
    let stretches: Vec<Interval> = work.iter().map(|(_, iv)| *iv).collect();
    let working = merge(&clip(&stretches, from, to));
    if working.is_empty() {
        return None;
    }
    let all_waiting: Vec<Interval> = items
        .iter()
        .flat_map(|i| waiting_intervals(i, now))
        .collect();
    let waiting = subtract(&merge(&clip(&merge(&all_waiting), from, to)), &working);
    let busy = merge(&[working.clone(), waiting.clone()].concat());
    let idle = gaps(&busy, from, to, MIN_IDLE_MS);
    let clipped: Vec<(Option<Actor>, Interval)> = work
        .iter()
        .flat_map(|(who, iv)| {
            clip(&[*iv], from, to)
                .into_iter()
                .map(move |c| (who.clone(), c))
        })
        .collect();
    let (agent_spans, max_agents) = agents_at_work(&clipped);
    let waiting_ms = covered(&waiting, from, to);
    let idle_ms = covered(&idle, from, to);
    Some(TimeUse {
        from,
        to,
        working_ms: (to - from - waiting_ms - idle_ms).max(0),
        waiting_ms,
        idle_ms,
        agent_ms: agent_spans.iter().map(|s| s.length()).sum(),
        max_agents,
        waiting,
        idle,
    })
}

/// Tasks an agent started, or nobody recorded (before v4): agent work, as the Information's Agents line counts it.
fn agent_tasks<'a>(items: &[&'a Item]) -> Vec<&'a Item> {
    items
        .iter()
        .copied()
        .filter(|i| i.started_by().is_none_or(Actor::is_agent))
        .collect()
}

/// The project's numbers over its whole history (T-253): when it started, how long it ran, its tasks, sprints, commits
/// and pull requests, and its agents' time, alone and with you, at most at once and in parallel.
pub(super) fn project_numbers(
    items: &[&Item],
    record: &ProjectRecord,
    vocab: &Vocabulary,
    now: i64,
) -> ProjectNumbers {
    let min = |values: Vec<Option<i64>>| values.into_iter().flatten().min();
    let created = min(items
        .iter()
        .map(|i| super::ms(i.task.created_at()))
        .collect());
    let meta_created = super::ms(record.created_at());
    let first_start = min(items
        .iter()
        .map(|i| super::ms(i.task.started_at()))
        .collect());
    let finished = |i: &&Item| matches!(i.kind, Some(Kind::Done | Kind::Skipped));
    let open = items.iter().filter(|i| !finished(i)).count();
    let last_done = items
        .iter()
        .filter(|i| i.kind == Some(Kind::Done))
        .filter_map(|i| i.completed_at())
        .max();
    let duration = first_start.map(|from| ActiveSpan {
        from,
        to: if open > 0 {
            now
        } else {
            from.max(last_done.unwrap_or(from))
        },
        ongoing: open > 0,
    });
    let prs: std::collections::HashSet<i64> = items
        .iter()
        .filter_map(|i| i.task.pull_request_number())
        .collect();
    let direct = record.own_workflow().and_then(Workflow::kind) == Some(WorkflowType::Direct);
    let agents = agent_tasks(items);
    let (together, alone): (Vec<&Item>, Vec<&Item>) = agents.iter().partition(|i| i.with_user);
    let use_of = |list: &[&Item]| time_use(list, None, now);
    let all = use_of(&agents);
    let stretches: Vec<Interval> = work_of(&agents).into_iter().map(|(_, iv)| iv).collect();
    let working: i64 = merge(&stretches).iter().map(|i| i.length()).sum();
    let agent_ms = all.as_ref().map_or(0, |u| u.agent_ms);
    #[allow(clippy::cast_precision_loss)] // reason: milliseconds, far below 2^52
    let parallelism = (all.is_some() && working > 0).then(|| agent_ms as f64 / working as f64);
    let count = |kind: Kind| items.iter().filter(|i| i.kind == Some(kind)).count();
    ProjectNumbers {
        started: created.or(meta_created),
        duration,
        tasks: TaskCounts {
            total: items.len(),
            done: count(Kind::Done),
            open,
            skipped: count(Kind::Skipped),
        },
        sprints: SprintCounts {
            total: vocab.sprints.len(),
            closed: vocab
                .sprints
                .iter()
                .filter(|s| s.state() == atm_common::SprintState::Closed)
                .count(),
        },
        task_commits: items.iter().filter(|i| i.task.commit().is_some()).count(),
        pull_requests: (!(prs.is_empty() && direct)).then_some(prs.len()),
        agent_ms,
        alone_ms: use_of(&alone).map_or(0, |u| u.agent_ms),
        with_you_ms: use_of(&together).map_or(0, |u| u.agent_ms),
        max_agents: all.as_ref().map_or(0, |u| u.max_agents),
        parallelism,
    }
}

/// Bins that widen with time, so short and long tasks both read: 0–5 m … 3–4 h, 4 h+.
pub const TIME_BINS: [u32; 11] = [0, 5, 10, 20, 30, 45, 60, 90, 120, 180, 240];

fn bin_label(m: u32) -> String {
    if m < 60 {
        format!("{m} m")
    } else {
        format!("{} h", f64::from(m) / 60.0)
    }
}

pub(super) fn histogram(items: &[&Item]) -> Histogram {
    let timed: Vec<(&Item, f64)> = items
        .iter()
        .filter(|i| i.kind == Some(Kind::Done))
        .filter_map(|i| i.work_minutes().map(|m| (*i, m)))
        .collect();
    let task = |(i, m): &(&Item, f64)| TimedTask {
        id: i.id.clone(),
        key: i.key.clone(),
        name: i.task.name().map(String::from),
        minutes: *m,
        with_you: i.with_user,
    };
    let bins: Vec<TimeBin> = TIME_BINS
        .iter()
        .enumerate()
        .map(|(n, &from)| {
            let to = TIME_BINS.get(n + 1).copied();
            let inside = |m: f64| m >= f64::from(from) && to.is_none_or(|t| m < f64::from(t));
            let own: Vec<&(&Item, f64)> = timed.iter().filter(|(_, m)| inside(*m)).collect();
            let label = to.map_or_else(
                || format!("{}+", bin_label(from)),
                |t| format!("{}–{}", bin_label(from), bin_label(t)),
            );
            TimeBin {
                from,
                to,
                label,
                alone: own
                    .iter()
                    .filter(|(i, _)| !i.with_user)
                    .map(|t| task(t))
                    .collect(),
                with_you: own
                    .iter()
                    .filter(|(i, _)| i.with_user)
                    .map(|t| task(t))
                    .collect(),
            }
        })
        .collect();
    let minutes: Vec<f64> = timed.iter().map(|(_, m)| *m).collect();
    let of = |with: bool| -> Vec<f64> {
        timed
            .iter()
            .filter(|(i, _)| i.with_user == with)
            .map(|(_, m)| *m)
            .collect()
    };
    let mut slowest: Vec<&(&Item, f64)> = timed.iter().collect();
    slowest.sort_by(|a, b| b.1.total_cmp(&a.1));
    #[allow(clippy::cast_precision_loss)] // reason: a count of tasks
    let average = (!minutes.is_empty()).then(|| minutes.iter().sum::<f64>() / minutes.len() as f64);
    Histogram {
        bins,
        median_alone: median(&of(false)),
        median_with_you: median(&of(true)),
        min: minutes.iter().copied().reduce(f64::min),
        max: minutes.iter().copied().reduce(f64::max),
        average,
        slowest: slowest.into_iter().take(5).map(task).collect(),
    }
}
