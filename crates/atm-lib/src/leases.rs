//! Claims and their leases (docs/parallel-agents-design.md; the Python atm's `lib/loop.py`): when a lease runs out,
//! who holds a claim, an agent's own lease that just expired, and the records a change leaves in the claims store
//! (a claim, a completion, a task waiting in this working copy).

use atm_common::py::py_str_opt;
use atm_common::time::{format_iso, parse_iso};
use atm_common::{Error, Kind, Result, Vocabulary};
use atm_db::working::{ChangeData, WorkLocation};
use serde_json::{Map, Value, json};

use crate::loop_rules::lease_minutes;

/// A claim's agent while its lease runs, none once it has run out.
pub(crate) fn holder(claim: &Value, now: i64) -> Option<&str> {
    let until = claim
        .get("lease_expires_at")
        .and_then(Value::as_str)
        .and_then(atm_common::time::parse_iso)?;
    (until > now)
        .then(|| claim.get("agent").and_then(Value::as_str))
        .flatten()
}

/// The claims store as the loop's rule reads it (ATM-667, audit L7): its claims whose lease still runs at `now`, the
/// rest of the store as it is. Read only: `atm project status` and the dashboard's Next up name the task `atm loop
/// next` would, which drops expired claims first (and writes that it did).
#[must_use]
pub fn live_claims(store: &Map<String, Value>, now: i64) -> Map<String, Value> {
    let mut live = store.clone();
    if let Some(Value::Object(claims)) = live.get_mut("claims") {
        claims.retain(|_, claim| holder(claim, now).is_some());
    }
    live
}

/// When a lease taken at `now` runs out.
#[must_use]
pub fn lease_until(document: &Value, now: i64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    // reason: a lease's seconds fit an i64 (at most a year's)
    let seconds = (lease_minutes(document) * 60.0) as i64;
    format_iso(now.saturating_add(seconds))
}

/// `{:g}` of a number of minutes, as the Python atm prints it in messages: `120`, `0.5`.
fn minutes_text(minutes: f64) -> String {
    if minutes.fract() == 0.0 && minutes.abs() < 1e15 {
        #[allow(clippy::cast_possible_truncation)] // reason: a whole number below 1e15
        let whole = minutes as i64;
        whole.to_string()
    } else {
        atm_common::py::py_repr(&json!(minutes))
    }
}

fn task_at<'a>(document: &'a mut Value, task_id: &str) -> Option<&'a mut Map<String, Value>> {
    document["tasks"]
        .as_array_mut()?
        .iter_mut()
        .filter_map(Value::as_object_mut)
        .find(|t| t.get("id").and_then(Value::as_str) == Some(task_id))
}

/// A section of the claims store (`claims`, `completed`, `waiting`, `resolved`, `hints`), made a map when it isn't one.
pub(crate) fn section<'a>(
    store: &'a mut Map<String, Value>,
    key: &str,
) -> &'a mut Map<String, Value> {
    let entry = store.entry(key).or_insert_with(|| json!({}));
    if !entry.is_object() {
        *entry = json!({});
    }
    entry
        .as_object_mut()
        .expect("the section was made an object just above")
}

/// The expiry every change that reads claims begins with (ATM-681): the change's claims whose lease ran out by `now`
/// are dropped, their tasks back to to do. Returns the expired claims.
pub(crate) fn expire(work: &mut ChangeData, vocab: &Vocabulary, now: i64) -> Vec<Value> {
    drop_expired_claims(
        &mut work.document,
        section(&mut work.claims_store, "claims"),
        vocab,
        now,
    )
}

/// Drop the claims whose lease ran out by `now`; their tasks in this working copy go back to to do, with a failure
/// note. Returns the expired claims.
pub fn drop_expired_claims(
    document: &mut Value,
    claims: &mut Map<String, Value>,
    vocab: &Vocabulary,
    now: i64,
) -> Vec<Value> {
    let current = now;
    let ids: Vec<String> = claims.keys().cloned().collect();
    let mut expired = Vec::new();
    for task_id in ids {
        let alive = claims
            .get(&task_id)
            .and_then(|c| c.get("lease_expires_at"))
            .and_then(Value::as_str)
            .and_then(parse_iso)
            .is_some_and(|until| until > current);
        if alive {
            continue;
        }
        let Some(claim) = claims.shift_remove(&task_id) else {
            continue;
        };
        // The lapse's transition is the machine's (ATM-712, docs/task-review-state-machine.md §3.3)
        if let Some(task) = task_at(document, &task_id)
            && vocab.kind_of(task.get("status")) == Some(Kind::Active)
        {
            crate::lifecycle::lapse(task, vocab, &claim, now);
        }
        expired.push(claim);
    }
    expired
}

/// Refuse a change by an agent other than the one holding the task's claim (exit code 4).
///
/// # Errors
/// When another agent holds the claim.
pub fn check_holder(
    claims: &Map<String, Value>,
    task_id: &str,
    agent: Option<&str>,
    command: &str,
) -> Result<()> {
    if let Some(claim) = claims.get(task_id).filter(|c| atm_common::py::truthy(c))
        && claim.get("agent").and_then(Value::as_str) != agent
    {
        return Err(Error::Conflict(format!(
            "can't {command} {task_id}: it is claimed by {} until {}",
            py_str_opt(claim.get("agent")),
            py_str_opt(claim.get("lease_expires_at"))
        )));
    }
    Ok(())
}

/// When `agent`'s own claim on `task_id` is among the claims that just expired and the task went back to to do: an
/// error that says so and how to go on (`then`, the command to run after starting it again). Exit code 4.
#[must_use]
pub fn own_lease_expired(
    expired: &[Value],
    document: &Value,
    vocab: &Vocabulary,
    task_id: &str,
    agent: Option<&str>,
    then: Option<&str>,
) -> Option<Error> {
    let claim = expired.iter().find(|c| {
        c.get("task").and_then(Value::as_str) == Some(task_id)
            && c.get("agent").and_then(Value::as_str) == agent
    })?;
    let task = document["tasks"]
        .as_array()?
        .iter()
        .find(|t| t.get("id").and_then(Value::as_str) == Some(task_id))?;
    if vocab.kind_of(task.get("status")) != Some(Kind::Todo) {
        return None;
    }
    let until = claim
        .get("lease_expires_at")
        .map(atm_common::py::py_str)
        .unwrap_or_default();
    let at = if until.chars().count() >= 16 {
        format!("{} UTC", until.chars().skip(11).take(5).collect::<String>())
    } else {
        until
    };
    let idle = format!("{} min", minutes_text(lease_minutes(document)));
    let kept = if task.get("commit").is_some_and(atm_common::py::truthy) {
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
    document: &Value,
    task_id: &str,
    agent: Option<&str>,
    now: i64,
) -> Value {
    json!({
        "task": task_id,
        "agent": agent,
        "branch": here.branch,
        "worktree": here.worktree,
        "claimed_at": format_iso(now),
        "lease_expires_at": lease_until(document, now),
    })
}

/// Done in this working copy at `now`: so `loop next` doesn't hand the task out again in another before the branches
/// merge.
#[must_use]
pub fn completion_record(
    here: &WorkLocation,
    task_id: &str,
    agent: Option<&str>,
    now: i64,
) -> Value {
    json!({"task": task_id, "agent": agent, "branch": here.branch, "worktree": here.worktree, "completed_at": format_iso(now)})
}

/// The shared record of a task blocked or sent for review in this working copy at `now` (T-204).
#[must_use]
pub fn waiting_entry(here: &WorkLocation, task: &Map<String, Value>, now: i64) -> Value {
    json!({
        "task": task.get("id"),
        "status": task.get("status"),
        "waiting_on": task.get("waiting_on"),
        "questions": task.get("questions").and_then(Value::as_array).cloned().unwrap_or_default(),
        "review_state": task.get("review_state"),
        "worktree": here.worktree,
        "branch": here.branch,
        "at": format_iso(now),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(m) => m,
            other => panic!("not an object: {other}"),
        }
    }

    /// The tests' now: 2026-05-01T08:00:00Z
    const NOW: i64 = 1_777_622_400;

    #[test]
    fn an_expired_claim_sends_its_task_back_and_says_so_to_its_agent() {
        let vocab = Vocabulary::of_meta(&Map::new()).unwrap();
        let mut document =
            json!({"tasks": [{"id": "T-1", "status": "in_progress", "commit": "abc"}]});
        // T-1's lease ran out at 07:30, T-3's runs out now (gone too), T-2's at 08:01
        let mut claims = map(json!({
            "T-1": {"task": "T-1", "agent": "a", "lease_expires_at": "2026-05-01T07:30:00Z"},
            "T-2": {"task": "T-2", "agent": "b", "lease_expires_at": "2026-05-01T08:01:00Z"},
            "T-3": {"task": "T-3", "agent": "b", "lease_expires_at": "2026-05-01T08:00:00Z"}
        }));
        let expired = drop_expired_claims(&mut document, &mut claims, &vocab, NOW);
        assert_eq!(expired.len(), 2);
        let expired = vec![expired[0].clone()];
        assert_eq!(claims.keys().collect::<Vec<_>>(), ["T-2"]);
        assert_eq!(document["tasks"][0]["status"], json!("todo"));
        assert_eq!(
            document["tasks"][0]["notes"][0]["text"],
            json!("lease expired (a)")
        );
        let own = own_lease_expired(
            &expired,
            &document,
            &vocab,
            "T-1",
            Some("a"),
            Some("atm task state T-1 done"),
        )
        .unwrap();
        assert_eq!(
            own.to_string(),
            "T-1: your lease expired at 07:30 UTC (no heartbeat for 120 min), so it went back to todo. Your commit is kept. Run `atm task state T-1 in_progress`, then `atm task state T-1 done` again."
        );
        assert!(own_lease_expired(&expired, &document, &vocab, "T-1", Some("b"), None).is_none());
    }

    #[test]
    fn another_agents_claim_is_refused_with_exit_code_4() {
        let claims = map(json!({"T-1": {"agent": "a", "lease_expires_at": "x"}}));
        assert!(check_holder(&claims, "T-1", Some("a"), "done").is_ok());
        let error = check_holder(&claims, "T-1", Some("b"), "done").unwrap_err();
        assert_eq!(
            (error.to_string(), error.code()),
            ("can't done T-1: it is claimed by a until x".into(), 4)
        );
    }

    #[test]
    fn a_lease_taken_now_runs_the_projects_minutes_and_the_records_are_stamped_now() {
        let here = WorkLocation {
            branch: Some("dev".into()),
            worktree: Some("/w".into()),
        };
        let document = json!({"meta": {"lease_minutes": 30}, "tasks": []});
        assert_eq!(lease_until(&document, NOW), "2026-05-01T08:30:00Z");
        let claim = claim_record(&here, &document, "T-1", Some("a"), NOW);
        assert_eq!(
            [
                &claim["claimed_at"],
                &claim["lease_expires_at"],
                &claim["branch"]
            ],
            [
                &json!("2026-05-01T08:00:00Z"),
                &json!("2026-05-01T08:30:00Z"),
                &json!("dev")
            ]
        );
        assert_eq!(
            completion_record(&here, "T-1", None, NOW)["completed_at"],
            json!("2026-05-01T08:00:00Z")
        );
        let task = map(json!({"id": "T-1", "status": "blocked", "questions": ["Which?"]}));
        let waiting = waiting_entry(&here, &task, NOW);
        assert_eq!(
            [&waiting["at"], &waiting["questions"], &waiting["worktree"]],
            [
                &json!("2026-05-01T08:00:00Z"),
                &json!(["Which?"]),
                &json!("/w")
            ]
        );
    }

    #[test]
    fn the_live_claims_are_those_still_held_at_now() {
        let store = map(json!({"claims": {
            "T-1": {"agent": "a", "lease_expires_at": "2026-05-01T08:00:01Z"},
            "T-2": {"agent": "b", "lease_expires_at": "2026-05-01T08:00:00Z"},
            "T-3": {"agent": "c"}
        }, "completed": {}}));
        let live = live_claims(&store, NOW);
        assert_eq!(
            live["claims"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["T-1"]
        );
        assert_eq!(live["completed"], json!({}));
        assert_eq!(holder(&store["claims"]["T-1"], NOW), Some("a"));
        assert_eq!(holder(&store["claims"]["T-1"], NOW + 1), None);
    }

    #[test]
    fn minutes_print_as_python_g_does() {
        assert_eq!(minutes_text(120.0), "120");
        assert_eq!(minutes_text(0.5), "0.5");
    }
}
