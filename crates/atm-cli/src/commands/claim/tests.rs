//! `atm claim` on a project in memory: the live claims and the time left on each, a lease renewed or refused, what a
//! hook's call tells and the claims its heartbeat renews, what `hold` checks before it starts a watcher, and the
//! watcher's time on the runtime's clock, the hook's input given to the folder (its stdin is the CLI suite's).

use std::path::PathBuf;
use std::sync::Arc;

use atm_common::{Clock, Error, FakeProcesses, Result, TaskId};
use serde_json::{Value, json};

use super::super::test_project::{
    AGENT, DRY, JSON, NOW, TEXT, claim, command, folder_among, folder_with_records,
    folder_with_records_among, nowhere, printed,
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
    three_among(FakeProcesses::default()).0
}

/// The shell atm runs in, in [`with_a_shell`]
const SHELL: u32 = 4321;

/// Processes where atm runs in [`SHELL`], started an hour before the test's time
fn with_a_shell() -> FakeProcesses {
    let started = atm_common::Instant::parse("2026-01-02T02:04:05Z").unwrap();
    FakeProcesses::default()
        .with_process(SHELL, started, None)
        .run_from(SHELL)
}

/// [`three`], among `processes`
fn three_among(processes: FakeProcesses) -> (WorkingFolder<'static>, Arc<FakeProcesses>) {
    folder_with_records_among(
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
        processes,
    )
}

/// `hold` starts its watcher, atm itself as `atm _claim-watch`, following the shell that ran atm by its pid and start
/// time, until the time `--max` gives, renewing every third of the lease (a minute at least) or `--every`; it says
/// so, or gives what it holds as JSON
#[test]
fn hold_starts_a_watcher_following_this_shell() {
    let (mut f, processes) = three_among(with_a_shell());
    let said = claims(&mut f, &["hold", "T-1", "--max", "30"], TEXT).unwrap();
    assert!(
        said.starts_with("T-1: holding the claim while this shell runs (pid 4321), until 20"),
        "{said}"
    );
    assert!(said.contains("; lease now to 2026-01-02T"), "{said}");
    let held: Value =
        serde_json::from_str(&claims(&mut f, &["hold", "T-1", "--every", "90"], JSON).unwrap())
            .unwrap();
    assert_eq!(
        (&held["task"], &held["watching"]),
        (&json!("T-1"), &json!(SHELL))
    );
    // The fake's first two pids
    assert_eq!(held["watcher"], json!(1001));
    let started = processes.started_processes();
    let arguments = |i: usize| -> Vec<String> {
        started[i]
            .line
            .arguments
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    };
    let first = arguments(0);
    assert_eq!(
        first[..6],
        [
            "_claim-watch",
            "T-1",
            "--shell",
            "4321",
            "--started",
            "2026-01-02T02:04:05Z"
        ]
    );
    assert_eq!(
        (first[6].as_str(), first[8].as_str(), first[9].as_str()),
        ("--until", "--every", "2400"),
        "a third of the two hours' lease"
    );
    assert_eq!(first[10..], ["--agent", AGENT]);
    assert_eq!(arguments(1)[9], "90");
    assert_eq!(started[0].line.program, std::env::current_exe().unwrap());
    assert_eq!(
        (started[0].folder.as_path(), started[0].log.as_deref()),
        (f.path(), None)
    );
}

/// Seconds since 1970 by the wall clock, as `--until` is
fn wall() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
}

/// While its shell lives (its pid, started when the watcher was told), the watcher tries to renew at each interval: a
/// project it can't open is tried again until its time is up; a renewal refused (no claim to hold) ends it
#[test]
fn the_watcher_renews_while_its_shell_lives() {
    let shell_started = atm_common::Instant::parse("2026-01-02T02:04:05Z").unwrap();
    let args = |until_in: f64| WatchArgs {
        task_id: "T-1".into(),
        shell: SHELL,
        started: shell_started,
        until: wall() + until_in,
        every: 60.0,
        agent: AGENT.into(),
    };
    let (f, _) = three_among(with_a_shell());
    let clock = Arc::clone(f.runtime().unwrap().clock());
    let start = clock.now().unix_seconds();
    watch(&args(150.0), &f);
    let waited = clock.now().unix_seconds() - start;
    assert!((149..=150).contains(&waited), "never renewed: {waited}");

    // A project that can't be opened (its settings name a store atm doesn't know): tried again until the time is up
    let unopened = atm_common::test_dir::TestDir::new();
    let (f, runtime) = folder_among(&unopened, with_a_shell());
    unopened.with_file(".agentic-task-manager/config", "store = cloud\n");
    let start = runtime.clock().now().unix_seconds();
    watch(&args(150.0), &f);
    let waited = runtime.clock().now().unix_seconds() - start;
    assert!((149..=150).contains(&waited), "never opened: {waited}");

    let dir = atm_common::test_dir::TestDir::new();
    let (f, runtime) = folder_among(&dir, with_a_shell());
    dir.with_file(
        ".agentic-task-manager/tasks.json",
        r#"{"tasks": [{"id": "T-1", "name": "One", "status": "todo", "type": "feature"}]}"#,
    );
    let start = runtime.clock().now().unix_seconds();
    watch(&args(600.0), &f);
    assert_eq!(
        runtime.clock().now().unix_seconds(),
        start + 60,
        "refused at its first renewal"
    );
}

/// A shell whose start time can't be read, or a watcher that can't be started: refused, said why
#[test]
fn hold_is_refused_without_the_shells_start_or_a_watcher() {
    let mut f = three();
    let refused = claims(&mut f, &["hold", "T-1"], TEXT)
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with(
            "can't read when this shell (pid 0) started, so the claim on T-1 can't be held"
        ),
        "{refused}"
    );
    let (mut f, _) = three_among(with_a_shell().failing_to_start());
    let refused = claims(&mut f, &["hold", "T-1"], TEXT)
        .unwrap_err()
        .to_string();
    assert!(
        refused.starts_with("can't start the claim's watcher: "),
        "{refused}"
    );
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

/// `heartbeat --auto` renews the claims of the session its hook's input names, of the agent `--agent` names before it,
/// in the folder the input names; a folder there without a project renews nothing, and nothing is said
#[test]
fn the_hooks_heartbeat_renews_for_the_session_its_input_names() {
    // Read afresh, as the heartbeat renewed them through a project of its own
    let renewed = |f: &mut WorkingFolder, task: &str| {
        f.elsewhere(f.path())
            .project()
            .unwrap()
            .store()
            .read_coordination()
            .claim(&TaskId::parse(task).unwrap())
            .is_some_and(|c| c.renewed_at().is_some())
    };
    let session = r#"{"session_id": "a", "hook_event_name": "PostToolUse"}"#;
    let mut f = three().given_input(session);
    claims(&mut f, &["heartbeat", "--auto"], TEXT).unwrap();
    assert!(
        renewed(&mut f, "T-1") && !renewed(&mut f, "T-2"),
        "claude:a's"
    );
    let mut f = three().given_input(session);
    claims(&mut f, &["heartbeat", "--auto", "--agent", "codex:b"], TEXT).unwrap();
    assert!(
        !renewed(&mut f, "T-1") && renewed(&mut f, "T-2"),
        "codex:b's"
    );
    let elsewhere = atm_common::test_dir::TestDir::new();
    let input = json!({"session_id": "a", "cwd": elsewhere.path()}).to_string();
    let mut f = three().given_input(&input);
    assert_eq!(claims(&mut f, &["heartbeat", "--auto"], TEXT).unwrap(), "");
    assert!(!renewed(&mut f, "T-1"), "no project where the call ran");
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
/// one, and after its first pause when the shell it follows is gone (no process has the largest pid).
#[test]
fn the_watcher_ends_when_its_time_is_up_or_its_shell_is_gone() {
    let f = three();
    let clock = Arc::clone(f.runtime().unwrap().clock());
    let now = || clock.now().unix_seconds();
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
