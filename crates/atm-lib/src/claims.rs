//! Claims (the Python atm's `lib/claims.py`): a claim's renewal (`claim heartbeat`, `claim hold`'s watcher), the
//! renewal every command an agent runs makes of its own claims once they are ten minutes old (T-439), and the live
//! claims. Each runs as one change of the store; the loop's next task is [`crate::changes::next_task_for`].

use std::time::Duration;

use atm_common::{
    Claim, CoordinationRecord, Error, Instant, ProjectRecord, Result, TaskId, Vocabulary,
};
use atm_db::working::ChangeData;

use crate::leases::{check_holder, expire, lease_until, own_lease_expired};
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

fn no_live_claim(task_id: &str, gone: bool) -> Error {
    let why = if gone { " (its lease expired)" } else { "" };
    Error::Conflict(format!("{task_id} has no live claim{why}"))
}

/// The claim on `task_id` renewed in the store at `now`, as the project's lease length says.
fn renew(
    store: &mut CoordinationRecord,
    task_id: &str,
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
    // The coordination record keys its claims by the task's stored ID, as text
    let task_id = id.as_str();
    let agent = project.actor().map(ToString::to_string);
    let agent = agent.as_deref();
    let now = project.now();
    // None where the change deferred its error: the store returns that error instead
    let outcome = project.change(|work: &mut ChangeData| {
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
            let own = own_lease_expired(&expired, &work.record, &vocab, id, agent, None);
            let gone = expired.iter().any(|c| c.task() == Some(task_id));
            // The expiry is written first, so `atm task details` agrees with the error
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

/// The actor's live claims whose last renewal (else their start) is ten minutes old or more at `now`, by task.
fn due(store: &CoordinationRecord, agent: Option<&str>, now: Instant) -> Vec<String> {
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
        .map(String::from)
        .collect()
}

/// `heartbeat --auto`, and every command an agent runs: renew the actor's live claims whose last renewal is ten minutes
/// old. Most calls only read the claims (no change, nothing written). Returns the claims renewed.
///
/// # Errors
/// A store error.
pub fn renew_due_claims(project: &mut Project) -> Result<Vec<Claim>> {
    let agent = project.actor().map(ToString::to_string);
    let agent = agent.as_deref();
    let now = project.now();
    if due(&project.store().read_coordination(), agent, now).is_empty() {
        return Ok(Vec::new());
    }
    project.change(|work: &mut ChangeData| {
        Ok(due(&work.coordination, agent, now)
            .into_iter()
            .filter_map(|task| renew(&mut work.coordination, &task, &work.record, now))
            .collect())
    })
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
    project.change(|work: &mut ChangeData| {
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
