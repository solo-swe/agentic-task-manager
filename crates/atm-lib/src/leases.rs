//! Claims and their leases (docs/parallel-agents-design.md): when a lease runs out,
//! who holds a claim, an agent's own lease that just expired, and the records a change leaves in the coordination
//! record (a claim, a completion, a task waiting in this working copy).

use std::time::Duration;

use atm_common::coordination::{Completion, Wait, WaitingEntry};
use atm_common::{
    Actor, BranchName, Claim, CoordinationRecord, Error, Instant, Kind, ProjectRecord, Result,
    Task, TaskId, Vocabulary, WorktreePath,
};
use atm_db::working::{ChangeData, WorkLocation};

/// When a lease taken at `now` runs out: the project's lease length (positive, at most a year) later, to the second.
#[must_use]
pub fn lease_until(record: &ProjectRecord, now: Instant) -> Instant {
    now + Duration::try_from_secs_f64(record.lease_minutes() * 60.0).unwrap_or(Duration::ZERO)
}

/// A number of minutes as a message says it: `120`, `0.5`.
fn minutes_text(minutes: f64) -> String {
    minutes.to_string()
}

fn task_at<'a>(record: &'a mut ProjectRecord, task_id: &TaskId) -> Option<&'a mut Task> {
    record
        .tasks_mut()
        .iter_mut()
        .find(|t| t.id() == Some(task_id))
}

/// The expiry every change that reads claims begins with (ATM-681): the change's claims whose lease ran out by `now`
/// are dropped, their tasks back to to do; so are the claims here another working copy's start overtook (ATM-900,
/// [`drop_overtaken_claims`]). Returns the expired claims.
pub(crate) fn expire(work: &mut ChangeData, vocab: &Vocabulary, now: Instant) -> Vec<Claim> {
    let here = work.here().clone();
    drop_overtaken_claims(&work.record, &mut work.coordination, &here, vocab);
    drop_expired_claims(&mut work.record, &mut work.coordination, vocab, now)
}

/// Who works on `task` now: its worker (ATM-1085: on sidedb, the earliest take of two made apart, which its
/// `started_by` alone, the latest write, may not be), else who started it, in a task from before workers.
fn current_worker(task: &Task) -> Option<&Actor> {
    task.worker()
        .map(atm_common::task::Assignment::who)
        .or(task.started_by())
        .filter(|by| **by != "")
}

/// Drop the claims taken in this working copy whose task someone else has started since (ATM-900): on a shared
/// branch, a pull merged another clone's start of the same task over this one's (the merge driver keeps the newer
/// start), so the task is theirs. The task stays as the merge left it; the claim's agent hears of it when it next acts
/// on it ([`overtaken`]). Returns the claims dropped.
pub fn drop_overtaken_claims(
    record: &ProjectRecord,
    store: &mut CoordinationRecord,
    here: &WorkLocation,
    vocab: &Vocabulary,
) -> Vec<Claim> {
    let dropped: Vec<(TaskId, Claim)> = store
        .claims()
        .into_iter()
        .filter_map(|claim| {
            let task_id = claim.task()?.clone();
            let task = record.task(&task_id)?;
            let starter = current_worker(task)?;
            let theirs = claim.worktree() == here.worktree.as_ref()
                && task.kind(vocab) == Some(Kind::Active)
                && claim.agent() != Some(starter);
            theirs.then_some((task_id, claim))
        })
        .collect();
    for (task_id, _) in &dropped {
        store.remove_claim(task_id);
    }
    dropped.into_iter().map(|(_, claim)| claim).collect()
}

/// When `agent`, an agent, acts on `task_id` as its own work and the task is in progress by someone else: started in
/// another working copy since this agent took it, its claim dropped ([`drop_overtaken_claims`]). An error that says
/// so and how to go on (exit code 4); none for a person, who may finish anyone's task.
#[must_use]
pub fn overtaken(
    record: &ProjectRecord,
    vocab: &Vocabulary,
    task_id: &TaskId,
    agent: Option<&Actor>,
) -> Option<Error> {
    let agent = agent.filter(|agent| agent.is_agent())?;
    let task = record.task(task_id)?;
    let starter = current_worker(task)?;
    if task.kind(vocab) != Some(Kind::Active) || starter == agent {
        return None;
    }
    Some(Error::Conflict(format!(
        "{task_id} is in progress by {starter}, who started it in another working copy (a pull merged their start): \
         it is theirs, and your claim on it is dropped. Keep your commits, tell the user, and take the next task \
         (`atm loop next --claim`)"
    )))
}

/// Drop the claims whose lease ran out by `now`; their tasks in this working copy go back to to do, with a failure
/// note. Returns the expired claims, in the order they were taken.
pub fn drop_expired_claims(
    record: &mut ProjectRecord,
    store: &mut CoordinationRecord,
    vocab: &Vocabulary,
    now: Instant,
) -> Vec<Claim> {
    store
        .take_expired(now)
        .into_iter()
        .map(|(task_id, claim)| {
            // The lapse's transition is the machine's (ATM-712, docs/task-review-state-machine.md §3.3)
            if let Some(task) = task_id.as_ref().and_then(|id| task_at(record, id))
                && task.kind(vocab) == Some(Kind::Active)
            {
                crate::lifecycle::lapse(task, vocab, &claim, now);
            }
            claim
        })
        .collect()
}

/// Refuse a change by an agent other than the one holding the task's claim (exit code 4). Expired claims are
/// dropped first ([`expire`]), so a claim here is one whose lease runs.
///
/// # Errors
/// When another agent holds the claim.
pub fn check_holder(
    store: &CoordinationRecord,
    task_id: &TaskId,
    agent: Option<&Actor>,
    command: &str,
) -> Result<()> {
    if let Some(claim) = store.claim(task_id)
        && claim.agent() != agent
    {
        return Err(Error::Conflict(format!(
            "can't {command} {task_id}: it is claimed by {} until {}",
            claim
                .agent()
                .map_or_else(|| "None".to_string(), ToString::to_string),
            claim
                .lease_expires_at()
                .map_or_else(|| "None".to_string(), |until| until.to_string())
        )));
    }
    Ok(())
}

/// When `agent`'s own claim on `task_id` is among the claims that just expired and the task went back to to do: an
/// error that says so and how to go on (`then`, the command to run after starting it again). Exit code 4.
#[must_use]
pub fn own_lease_expired(
    expired: &[Claim],
    record: &ProjectRecord,
    vocab: &Vocabulary,
    task_id: &TaskId,
    agent: Option<&Actor>,
    then: Option<&str>,
) -> Option<Error> {
    let claim = expired
        .iter()
        .find(|c| c.task() == Some(task_id) && c.agent() == agent)?;
    let task = record.task(task_id)?;
    if task.kind(vocab) != Some(Kind::Todo) {
        return None;
    }
    let at = claim.lease_expires_at().map_or_else(String::new, |until| {
        let (_, _, _, hour, minute) = until.civil();
        format!("{hour:02}:{minute:02} UTC")
    });
    let idle = format!("{} min", minutes_text(record.lease_minutes()));
    let kept = if task.commit().is_some() {
        " Your commit is kept."
    } else {
        ""
    };
    let next = match then {
        Some(then) => format!("Run `atm task state {task_id} in_progress`, then `{then}` again."),
        None => format!("Run `atm task state {task_id} in_progress` to claim it again."),
    };
    Some(Error::Conflict(format!(
        "{task_id}: your lease expired at {at} (no heartbeat for {idle}), so it went back to todo.{kept} {next}"
    )))
}

/// A new claim on the task taken at `now`, from this working copy (its worktree and branch, T-202).
#[must_use]
pub fn claim_record(
    here: &WorkLocation,
    record: &ProjectRecord,
    task_id: &TaskId,
    agent: Option<&Actor>,
    now: Instant,
) -> Claim {
    Claim::new(task_id, agent, place(here), now, lease_until(record, now))
}

/// The working copy's folder and branch, as the coordination record's entries record them.
fn place(here: &WorkLocation) -> (Option<&WorktreePath>, Option<&BranchName>) {
    (here.worktree.as_ref(), here.branch.as_ref())
}

/// Done in this working copy at `now`: so `loop next` doesn't hand the task out again in another before the branches
/// merge.
#[must_use]
pub fn completion_record(
    here: &WorkLocation,
    task_id: &TaskId,
    agent: Option<&Actor>,
    now: Instant,
) -> Completion {
    Completion::new(task_id, agent, place(here), now)
}

/// The shared record of a task blocked or sent for review in this working copy at `now` (T-204).
#[must_use]
pub fn waiting_entry(here: &WorkLocation, task: &Task, now: Instant) -> WaitingEntry {
    let questions: Vec<atm_common::task::Question> = task.questions().cloned().collect();
    WaitingEntry::new(
        &Wait {
            task: task.id(),
            status: task.status(),
            waiting_on: task.waiting_on(),
            questions: &questions,
            review_state: task.review_state(),
        },
        place(here),
        now,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn t1() -> TaskId {
        TaskId::parse("T-1").unwrap()
    }

    fn claims(claims: &Value) -> CoordinationRecord {
        serde_json::from_value(json!({ "claims": claims })).expect("a coordination record")
    }

    /// The tests' now: 2026-05-01T08:00:00Z
    const NOW: Instant = Instant::from_unix_seconds(1_777_622_400);

    #[test]
    fn the_tests_now_is_the_one_written() {
        assert_eq!(NOW.to_string(), "2026-05-01T08:00:00Z");
    }

    #[test]
    fn an_expired_claim_sends_its_task_back_and_says_so_to_its_agent() {
        let vocab = Vocabulary::default();
        let mut record = serde_json::from_value::<ProjectRecord>(
            json!({"tasks": [{"id": "T-1", "status": "in_progress", "commit": "abc"}]}),
        )
        .unwrap();
        // T-1's lease ran out at 07:30, T-3's runs out now (gone too), T-2's at 08:01
        let mut store = claims(&json!({
            "T-1": {"task": "T-1", "agent": "a", "lease_expires_at": "2026-05-01T07:30:00Z"},
            "T-2": {"task": "T-2", "agent": "b", "lease_expires_at": "2026-05-01T08:01:00Z"},
            "T-3": {"task": "T-3", "agent": "b", "lease_expires_at": "2026-05-01T08:00:00Z"}
        }));
        let expired = drop_expired_claims(&mut record, &mut store, &vocab, NOW);
        assert_eq!(
            expired
                .iter()
                .map(|c| c.task().map(TaskId::as_str))
                .collect::<Vec<_>>(),
            [Some("T-1"), Some("T-3")]
        );
        let expired = vec![expired[0].clone()];
        assert_eq!(store.claimed().collect::<Vec<_>>(), ["T-2"]);
        assert_eq!(record.tasks()[0].status().unwrap(), "todo");
        assert_eq!(
            record.tasks()[0].notes().next().unwrap().text(),
            Some("lease expired (a)")
        );
        let own = own_lease_expired(
            &expired,
            &record,
            &vocab,
            &t1(),
            Some(&atm_common::Actor::named("a")),
            Some("atm task state T-1 done"),
        )
        .unwrap();
        assert_eq!(
            own.to_string(),
            "T-1: your lease expired at 07:30 UTC (no heartbeat for 120 min), so it went back to todo. Your commit is kept. Run `atm task state T-1 in_progress`, then `atm task state T-1 done` again."
        );
        assert!(
            own_lease_expired(
                &expired,
                &record,
                &vocab,
                &t1(),
                Some(&atm_common::Actor::named("b")),
                None
            )
            .is_none()
        );
        // Taken up again meanwhile: nothing to say
        let restarted = serde_json::from_value::<ProjectRecord>(
            json!({"tasks": [{"id": "T-1", "status": "in_progress"}]}),
        )
        .unwrap();
        let agent = atm_common::Actor::named("a");
        assert!(
            own_lease_expired(&expired, &restarted, &vocab, &t1(), Some(&agent), None).is_none()
        );
    }

    #[test]
    fn another_agents_claim_is_refused_with_exit_code_4() {
        let store =
            claims(&json!({"T-1": {"agent": "a", "lease_expires_at": "2026-05-01T08:30:00Z"}}));
        assert!(check_holder(&store, &t1(), Some(&atm_common::Actor::named("a")), "done").is_ok());
        assert!(
            check_holder(
                &store,
                &TaskId::parse("T-2").unwrap(),
                Some(&atm_common::Actor::named("b")),
                "done"
            )
            .is_ok(),
            "unclaimed"
        );
        let error =
            check_holder(&store, &t1(), Some(&atm_common::Actor::named("b")), "done").unwrap_err();
        assert_eq!(
            (error.to_string(), error.code()),
            (
                "can't done T-1: it is claimed by a until 2026-05-01T08:30:00Z".into(),
                4
            )
        );
        // A claim without an agent is refused to an agent, not to a change without one; a lease's end that isn't a
        // time is none
        let anonymous = claims(&json!({"T-1": {"lease_expires_at": "x"}}));
        assert!(check_holder(&anonymous, &t1(), None, "done").is_ok());
        assert_eq!(
            check_holder(
                &anonymous,
                &t1(),
                Some(&atm_common::Actor::named("b")),
                "done"
            )
            .unwrap_err()
            .to_string(),
            "can't done T-1: it is claimed by None until None"
        );
    }

    #[test]
    fn a_lease_taken_now_runs_the_projects_minutes_and_the_records_are_stamped_now() {
        let here = WorkLocation {
            branch: Some(atm_common::BranchName::parse("dev").unwrap()),
            worktree: Some(atm_common::WorktreePath::parse("/w").unwrap()),
        };
        let record = serde_json::from_value::<ProjectRecord>(
            json!({"meta": {"lease_minutes": 30}, "tasks": []}),
        )
        .unwrap();
        assert_eq!(
            lease_until(&record, NOW).to_string(),
            "2026-05-01T08:30:00Z"
        );
        assert_eq!(
            json!(claim_record(
                &here,
                &record,
                &t1(),
                Some(&atm_common::Actor::named("a")),
                NOW
            )),
            json!({
                "task": "T-1", "agent": "a", "branch": "dev", "worktree": "/w",
                "claimed_at": "2026-05-01T08:00:00Z", "lease_expires_at": "2026-05-01T08:30:00Z"
            })
        );
        assert_eq!(
            json!(completion_record(&here, &t1(), None, NOW)),
            json!({"task": "T-1", "agent": null, "branch": "dev", "worktree": "/w", "completed_at": "2026-05-01T08:00:00Z"})
        );
        let task: Task = serde_json::from_value(
            json!({"id": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Which?"]}),
        )
        .unwrap();
        assert_eq!(
            json!(waiting_entry(&here, &task, NOW)),
            json!({
                "task": "T-1", "status": "blocked", "waiting_on": "user", "questions": ["Which?"],
                "review_state": null, "worktree": "/w", "branch": "dev", "at": "2026-05-01T08:00:00Z"
            })
        );
        // Outside git: no folder, no branch
        let nowhere = WorkLocation {
            branch: None,
            worktree: None,
        };
        let claim = claim_record(&nowhere, &record, &t1(), None, NOW);
        assert_eq!((claim.branch(), claim.worktree()), (None, None));
    }

    /// ATM-1085: a task is someone else's by its worker, the earliest take sidedb kept, over its `started_by`, the
    /// latest write; by who started it in a task from before workers; no one's when neither names anyone
    #[test]
    fn a_task_is_overtaken_by_its_worker_else_its_starter() {
        let vocab = Vocabulary::default();
        let a = atm_common::Actor::named("claude:a");
        let b = atm_common::Actor::named("claude:b");
        let worker = json!({"who": "claude:a", "since": "2026-05-01T07:00:00Z"});
        // (the task's fields, the agent acting, overtaken)
        let cases = [
            (
                json!({"worker": worker, "started_by": "claude:b"}),
                &b,
                true,
            ),
            (
                json!({"worker": worker, "started_by": "claude:b"}),
                &a,
                false,
            ),
            (json!({"started_by": "claude:a"}), &b, true),
            (json!({"started_by": ""}), &b, false),
            (json!({}), &b, false),
        ];
        for (fields, agent, expected) in cases {
            let mut task = json!({"id": "T-1", "status": "in_progress"});
            task.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            let record: ProjectRecord = serde_json::from_value(json!({"tasks": [task]})).unwrap();
            let error = overtaken(&record, &vocab, &t1(), Some(agent));
            assert_eq!(error.is_some(), expected, "{fields} for {agent}");
            let mut store = claims(&json!({"T-1": {"task": "T-1", "agent": agent.to_string()}}));
            let here = WorkLocation {
                branch: None,
                worktree: None,
            };
            let dropped = drop_overtaken_claims(&record, &mut store, &here, &vocab);
            assert_eq!(dropped.len(), usize::from(expected), "{fields} for {agent}");
        }
    }

    #[test]
    fn minutes_print_whole_without_a_fraction() {
        assert_eq!(minutes_text(120.0), "120");
        assert_eq!(minutes_text(0.5), "0.5");
    }
}
