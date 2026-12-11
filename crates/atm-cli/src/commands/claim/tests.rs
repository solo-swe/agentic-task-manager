//! `atm claim` on a project in memory: the live claims and the time left on each, a lease renewed or refused, what a
//! hook's call tells and the claims its heartbeat renews, what `hold` checks before it starts a watcher, and the
//! watcher's time on the runtime's clock (starting it, a process of its own, and the hook's stdin are the CLI suite's).

use std::path::PathBuf;

use atm_common::{Error, Result, TaskId};
use serde_json::{Value, json};

use super::super::test_project::{
    AGENT, DRY, JSON, NOW, TEXT, claim, command, folder_with_records, nowhere, printed,
};
use super::{
    ClaimCommand, HookCall, WatchArgs, format_duration, renew_due_claims_of, run, watch,
    watch_goes_on,
};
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
fn durations_are_written_in_the_largest_units() {
    let seconds = std::time::Duration::from_secs;
    assert_eq!(format_duration(std::time::Duration::ZERO), "0s");
    assert_eq!(format_duration(seconds(59)), "59s");
    assert_eq!(format_duration(seconds(600)), "10m");
    assert_eq!(format_duration(seconds(7800)), "2h 10m");
}

/// What a hook's stdin tells: the folder and the session when it names them as text; nothing from anything that isn't a
/// JSON object, or from empty texts or values that aren't text
#[test]
fn a_hooks_call_is_read_from_its_json() {
    let call = |folder: Option<&str>, session: Option<&str>| HookCall {
        folder: folder.map(PathBuf::from),
        session: session.map(String::from),
    };
    for (text, read) in [
        (
            r#"{"session_id": "abc123", "cwd": "/work/wt", "tool_name": "Bash"}"#,
            call(Some("/work/wt"), Some("abc123")),
        ),
        (r#"{"cwd": "/work"}"#, call(Some("/work"), None)),
        (r#"{"session_id": 42}"#, call(None, None)),
        (r#"{"session_id": "", "cwd": ""}"#, call(None, None)),
        (r#"{"session_id": null, "cwd": 7}"#, call(None, None)),
        ("", call(None, None)),
        ("   ", call(None, None)),
        ("not json", call(None, None)),
        ("[1]", call(None, None)),
    ] {
        assert_eq!(HookCall::read(text), read, "{text}");
    }
}

/// CLI-6.2: the hook renews its agent's own claims due for it, and nobody else's; where there is no project, nothing
/// happens and nothing is said
#[test]
fn the_hook_renews_only_its_agents_due_claims() {
    let renewed = |f: &mut WorkingFolder, task: &str| {
        f.project()
            .unwrap()
            .store()
            .read_coordination()
            .claim(&TaskId::parse(task).unwrap())
            .and_then(|c| c.renewed_at().map(|at| at.to_string()))
    };
    let mut f = three();
    renew_due_claims_of(&AGENT.into(), &mut f);
    assert_eq!(renewed(&mut f, "T-1").as_deref(), Some(NOW));
    assert_eq!(renewed(&mut f, "T-2"), None, "another agent's");
    let mut f = three();
    renew_due_claims_of(&"codex:b".into(), &mut f);
    assert_eq!(
        (renewed(&mut f, "T-1"), renewed(&mut f, "T-2").as_deref()),
        (None, Some(NOW))
    );
    renew_due_claims_of(&AGENT.into(), &mut nowhere());
    assert_eq!(printed(), "");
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

/// The watcher's deadline is the wall clock's (`claim hold` sets it so, whatever `ATM_NOW` says); it pauses on the
/// runtime's clock, counting its time down by each pause: it ends at once when its time is up or its task can't be
/// one, and after its first pause when the shell it follows is gone (no process has the largest pid). Its renewals
/// while the shell lives wait for the runtime's processes (ATM-954).
#[test]
fn the_watcher_ends_when_its_time_is_up_or_its_shell_is_gone() {
    let f = three();
    let clock = std::sync::Arc::clone(f.runtime().unwrap().clock());
    let now = || clock.now().unix_seconds();
    let wall = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs_f64()
    };
    let args = |task: &str, until_in: f64| WatchArgs {
        task_id: task.into(),
        shell: u32::MAX,
        started: atm_common::Instant::EPOCH,
        until: wall() + until_in,
        every: 60.0,
        agent: AGENT.into(),
    };
    let start = now();
    watch(&args("T-1", -1.0), &f);
    watch(&args("not a task", 600.0), &f);
    assert_eq!(now(), start, "no time waited");
    watch(&args("T-1", 600.0), &f);
    assert_eq!(now(), start + 60, "one pause, then the shell is gone");
    // Less time left than an interval: it waits only that long (a fixed clock counts whole seconds)
    watch(&args("T-1", 20.0), &f);
    assert!(
        (start + 79..=start + 80).contains(&now()),
        "{}",
        now() - start
    );
}
