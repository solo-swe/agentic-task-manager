//! `atm claim` on a project in memory: the live claims and the time left on each, a lease renewed or refused, and
//! what `hold` checks before it starts a watcher (the watcher, a process of its own, is the CLI suite's).

use atm_common::{Error, Result};
use serde_json::{Value, json};

use super::super::test_project::{
    AGENT, DRY, JSON, TEXT, claim, command, folder_with_records, nowhere, printed,
};
use super::{ClaimCommand, format_duration, run, watch_goes_on};
use crate::commands::{Context, WorkingFolder};

fn claims(f: &mut WorkingFolder, words: &[&str], ctx: Context) -> Result<String> {
    run(command::<ClaimCommand>(words), ctx, f)?;
    Ok(printed())
}

/// T-1 claimed by the test's agent, an hour left; T-2 by another, ten minutes left; T-3's lease ran out.
fn three() -> WorkingFolder<'static> {
    folder_with_records(
        json!([
            {"id": "T-1", "status": "in_progress", "type": "feature", "started_by": AGENT},
            {"id": "T-2", "status": "in_progress", "type": "feature", "started_by": "codex:b"},
            {"id": "T-3", "status": "in_progress", "type": "feature", "started_by": "codex:c"}
        ]),
        json!({"claims": {
            "T-1": claim("T-1", AGENT, "2026-01-02T04:04:05Z"),
            "T-2": claim("T-2", "codex:b", "2026-01-02T03:14:05Z"),
            "T-3": claim("T-3", "codex:c", "2026-01-02T00:00:00Z")
        }}),
    )
}

#[test]
fn the_list_is_the_live_claims_with_the_time_left_on_each() {
    let mut f = three();
    assert_eq!(
        claims(&mut f, &["list"], TEXT).unwrap(),
        "T-1  claude:a  main  1h 0m left  (/wt/main)\nT-2  codex:b  main  10m left  (/wt/main)\n"
    );
    let live: Value = serde_json::from_str(&claims(&mut f, &["list"], JSON).unwrap()).unwrap();
    let tasks: Vec<&Value> = live
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["task"])
        .collect();
    assert_eq!(tasks, [&json!("T-1"), &json!("T-2")]);
    let mut none = folder_with_records(json!([]), json!({}));
    assert_eq!(
        claims(&mut none, &["list"], TEXT).unwrap(),
        "No live claims.\n"
    );
}

#[test]
fn a_heartbeat_extends_your_own_lease_and_is_refused_on_anothers() {
    let mut f = three();
    let out = claims(&mut f, &["heartbeat", "T-1"], TEXT).unwrap();
    assert!(
        out.starts_with("T-1: lease extended to 2026-01-02T"),
        "{out}"
    );
    let renewed: Value =
        serde_json::from_str(&claims(&mut f, &["heartbeat", "T-1"], JSON).unwrap()).unwrap();
    assert_eq!(renewed["agent"], json!(AGENT));
    assert!(claims(&mut f, &["heartbeat", "T-2"], TEXT).is_err());
    // As the agent named
    assert!(claims(&mut f, &["heartbeat", "T-2", "--agent", "codex:b"], TEXT).is_ok());
}

#[test]
fn a_heartbeat_needs_a_task_and_a_dry_run_says_what_it_would_renew() {
    assert_eq!(
        claims(&mut nowhere(), &["heartbeat"], TEXT)
            .unwrap_err()
            .to_string(),
        "atm claim heartbeat needs a task ID (or --auto)"
    );
    let mut f = three();
    assert_eq!(
        claims(&mut f, &["heartbeat", "T-1"], DRY).unwrap(),
        "[dry-run] would extend the lease on T-1\n"
    );
    assert_eq!(
        claims(&mut f, &["heartbeat", "--auto"], DRY).unwrap(),
        "[dry-run] would renew claims due for it\n"
    );
}

#[test]
fn hold_refuses_a_max_or_an_interval_out_of_range_and_a_dry_run_starts_nothing() {
    let mut f = three();
    for (words, refusal) in [
        (
            vec!["hold", "T-1", "--max", "0"],
            "--max must be more than 0 and at most 720.0 minutes",
        ),
        (
            vec!["hold", "T-1", "--max", "721"],
            "--max must be more than 0 and at most 720.0 minutes",
        ),
        (
            vec!["hold", "T-1", "--every", "0"],
            "--every must be more than 0 seconds",
        ),
    ] {
        assert_eq!(
            claims(&mut f, &words, TEXT).unwrap_err().to_string(),
            refusal
        );
    }
    assert_eq!(
        claims(&mut f, &["hold", "T-1", "--max", "720"], DRY).unwrap(),
        "[dry-run] would hold the claim on T-1 while this shell runs\n"
    );
    // Another's claim is refused before a watcher is started
    assert!(claims(&mut f, &["hold", "T-2"], TEXT).is_err());
    assert_eq!(printed(), "");
}

#[test]
fn durations_read_as_the_python_atm_writes_them() {
    assert_eq!(format_duration(-5), "0s");
    assert_eq!(format_duration(59), "59s");
    assert_eq!(format_duration(600), "10m");
    assert_eq!(format_duration(7800), "2h 10m");
}

/// ATM-823: a refused renewal ends the watch; one that failed for another reason (the store busy, git slow) is
/// tried again, so a claim doesn't lapse during a long command over a moment's trouble
#[test]
fn the_watch_ends_on_a_refusal_only() {
    let cases: [(Result<()>, bool); 6] = [
        (Ok(()), true),
        (Err(Error::Conflict("T-1 has no live claim".into())), false),
        (Err(Error::Conflict("claimed by bob".into())), false),
        (Err(Error::failed("the task folder is locked")), true),
        (Err(Error::Invalid("claims.json isn't JSON".into())), true),
        (Err(Error::NotFound("no tasks.json".into())), true),
    ];
    for (renewed, goes_on) in cases {
        assert_eq!(watch_goes_on(&renewed), goes_on, "{renewed:?}");
    }
}
