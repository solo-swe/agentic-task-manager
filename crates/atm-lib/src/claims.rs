use std::time::Duration;

use atm_common::task::{Heartbeat, HeartbeatSource};
use atm_common::{
    Actor, Claim, CoordinationRecord, Error, Instant, Kind, ProjectRecord, Result, Task, TaskId,
    Vocabulary,
};
use atm_db::working::ChangeData;

use crate::leases::{check_holder, expire, lease_until, overtaken, own_lease_expired};
use crate::project::Project;

/// `heartbeat --auto`, and every command, renew a claim once its last renewal is this old (CLI-6.2).
pub const AUTO_RENEW_AFTER: Duration = Duration::from_mins(10);

/// A renewed claim: the claim, the lease's length in minutes, and the claims that expired on the way.
#[derive(Debug, Clone)]
pub struct ClaimRenewal {
    /// The claim, with its new lease.
    pub claim: Claim,
    /// The project's lease length, in minutes.
    pub minutes: f64,
    /// The claims whose lease ran out on the way.
    pub expired: Vec<Claim>,
}

fn no_live_claim(task_id: &TaskId, gone: bool) -> Error {
    let why = if gone { " (its lease expired)" } else { "" };
    Error::Conflict(format!("{task_id} has no live claim{why}"))
}

fn renew(
    store: &mut CoordinationRecord,
    task_id: &TaskId,
    record: &ProjectRecord,
    now: Instant,
) -> Option<Claim> {
    let mut claim = store.claim(task_id)?;
    claim.renew(lease_until(record, now), now);
    store.set_claim(task_id, &claim);
    Some(claim)
}

/// Extend the actor's lease on a task (`atm claim heartbeat`; `claim hold`'s watcher with `expire` false: it renews a
/// live claim and lets nothing else expire).
///
/// # Errors
/// Exit code 4 when the task has no live claim (its lease expired: the agent's own says how to go on) or another agent
/// holds it; a store error.
pub fn renew_lease(project: &mut Project, id: &TaskId, expire: bool) -> Result<ClaimRenewal> {
    let task_id = id;
    let agent = project.actor().cloned();
    let agent = agent.as_ref();
    let now = project.now();
    let named = [id.clone()];
    let outcome = crate::changes::change_named(project, &named, |work: &mut ChangeData| {
        if !expire {
            if !work
                .coordination
                .claim(task_id)
                .is_some_and(|c| c.runs_at(now))
            {
                return Err(no_live_claim(task_id, false));
            }
            check_holder(&work.coordination, id, agent, "renew the claim on")?;
            let claim = renew(&mut work.coordination, task_id, &work.record, now)
                .ok_or_else(|| no_live_claim(task_id, false))?;
            return Ok(Some(ClaimRenewal {
                claim,
                minutes: work.record.lease_minutes(),
                expired: Vec::new(),
            }));
        }
        let vocab = Vocabulary::of_record(&work.record)?;
        let expired = crate::leases::expire(work, &vocab, now);
        if work.coordination.claim(task_id).is_none() {
            let own = own_lease_expired(&expired, &work.record, &vocab, id, agent, None)
                .or_else(|| overtaken(&work.record, &vocab, id, agent));
            let gone = expired.iter().any(|c| c.task() == Some(task_id));
            work.defer(own.unwrap_or_else(|| no_live_claim(task_id, gone)));
            return Ok(None);
        }
        check_holder(&work.coordination, id, agent, "heartbeat")?;
        let claim = renew(&mut work.coordination, task_id, &work.record, now)
            .ok_or_else(|| no_live_claim(task_id, false))?;
        Ok(Some(ClaimRenewal {
            claim,
            minutes: work.record.lease_minutes(),
            expired,
        }))
    })?;
    outcome.ok_or_else(|| no_live_claim(task_id, false))
}

fn due(store: &CoordinationRecord, agent: Option<&Actor>, now: Instant) -> Vec<TaskId> {
    store
        .claimed()
        .filter(|task| {
            store.claim(task).is_some_and(|c| {
                c.agent() == agent
                    && c.runs_at(now)
                    && c.renewed_at()
                        .or_else(|| c.claimed_at())
                        .is_none_or(|last| {
                            now.duration_since(last)
                                .is_some_and(|age| age >= AUTO_RENEW_AFTER)
                        })
            })
        })
        .collect()
}

pub(crate) fn beat_due(
    task: &Task,
    agent: Option<&Actor>,
    now: Instant,
    from: HeartbeatSource,
) -> bool {
    task.worker().is_some_and(|w| Some(w.who()) == agent)
        && task.heartbeat().is_some_and(|beat| beat.due_at(now, from))
}

pub(crate) fn beat(
    work: &mut ChangeData,
    agent: Option<&Actor>,
    now: Instant,
    from: HeartbeatSource,
) {
    for task in work.record.tasks_mut() {
        if beat_due(task, agent, now, from) {
            task.beat(Heartbeat::new(now, from));
        }
    }
}

/// `heartbeat --auto`, and every command an agent runs: renew the actor's live claims whose last renewal is ten minutes
/// old, and the heartbeats of the tasks it works on, as old (ATM-1085). Most calls only read them (no change, nothing
/// written). Returns the claims renewed.
///
/// # Errors
/// A store error.
pub fn renew_due_claims(project: &mut Project) -> Result<Vec<Claim>> {
    let agent = project.actor().cloned();
    let agent = agent.as_ref();
    let now = project.now();
    let due_now = |task: &Task| beat_due(task, agent, now, HeartbeatSource::Command);
    let beating: Option<Vec<TaskId>> = active_tasks(project).map(|tasks| {
        tasks
            .iter()
            .filter(|task| due_now(task))
            .filter_map(|task| task.id().cloned())
            .collect()
    });
    let beats = match &beating {
        Some(ids) => !ids.is_empty(),
        None => project
            .store()
            .list_tasks()
            .is_ok_and(|tasks| tasks.into_iter().any(due_now)),
    };
    if !beats && due(&project.local_record().read(), agent, now).is_empty() {
        return Ok(Vec::new());
    }
    let rule = |work: &mut ChangeData| {
        beat(work, agent, now, HeartbeatSource::Command);
        Ok(due(&work.coordination, agent, now)
            .into_iter()
            .filter_map(|task| renew(&mut work.coordination, &task, &work.record, now))
            .collect())
    };
    match beating {
        Some(ids) => crate::changes::change_named(project, &ids, rule),
        None => crate::changes::change_every_task(project, rule),
    }
}

pub(crate) fn active_tasks(project: &Project) -> Option<Vec<Task>> {
    let store = project.store();
    let vocabulary = Vocabulary::of_record(&store.settings_record()?.ok()?).ok()?;
    let query = atm_db::TaskPageQuery {
        statuses: vocabulary
            .statuses_of(Kind::Active)
            .into_iter()
            .cloned()
            .collect(),
        ..atm_db::TaskPageQuery::of(project.collection())
    };
    let page = store.task_page(&query)?.ok()?;
    store.read_tasks(&page.ids)?.ok()
}

/// The live claims, by task, after dropping those whose lease ran out (their tasks back to to do).
#[derive(Debug, Clone)]
pub struct LiveClaims {
    /// The live claims, ordered by task.
    pub claims: Vec<Claim>,
    /// The claims that expired.
    pub expired: Vec<Claim>,
}

/// `atm claim list`: drop the claims whose lease ran out, and give the live ones, by task.
///
/// # Errors
/// A store error.
pub fn expire_claims(project: &mut Project) -> Result<LiveClaims> {
    let now = project.now();
    crate::changes::change_named(project, &[], |work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let expired = expire(work, &vocab, now);
        let mut live = work.coordination.claims();
        live.sort_by(|a, b| a.task().cmp(&b.task()));
        Ok(LiveClaims {
            claims: live,
            expired,
        })
    })
}

#[cfg(test)]
mod tests;
