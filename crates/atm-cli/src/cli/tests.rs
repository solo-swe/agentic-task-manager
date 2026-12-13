//! The command line read before clap and by it: `--dir` before the command, `--json` anywhere, global options
//! anywhere, `--agent` and whether it is a filter; what each command does around itself (the command table), how a
//! parse error and an error are reported, and the claims renewed and the reminder given around a command, in a folder
//! in memory (ATM-927). The process itself (its arguments, current folder, exit code and stack) is the CLI suite's.

use serde_json::json;

use super::*;
use crate::commands::test_project::{
    AGENT, NOW, claim, folder, folder_with_records, nowhere, printed, printed_err,
};

fn args(list: &[&str]) -> Vec<OsString> {
    list.iter().map(OsString::from).collect()
}

/// The command these words name, as atm parses them
fn command(line: &[&str]) -> Command {
    Cli::try_parse_from(std::iter::once("atm").chain(line.iter().copied()))
        .unwrap_or_else(|e| panic!("{line:?}: {e}"))
        .command
}

#[test]
fn dir_is_read_only_before_the_command() {
    let line = args(&["--dir", "x", "task", "details"]);
    let (dir, rest) = leading_dir(&line);
    assert_eq!(dir, Some(OsString::from("x")));
    assert_eq!(rest, &args(&["task", "details"])[..]);
    let line = args(&["--dir=y", "version"]);
    assert_eq!(leading_dir(&line).0, Some(OsString::from("y")));
    let line = args(&["--dir"]);
    assert_eq!(leading_dir(&line), (Some(OsString::new()), &[][..]));
    let line = args(&["service", "--dir", "x"]);
    assert_eq!(leading_dir(&line).0, None);
    assert_eq!(leading_dir(&[]), (None, &[][..]));
}

#[test]
fn json_is_wanted_anywhere_before_a_double_dash() {
    assert!(wants_json(&args(&["task", "details", "T-1", "-j"])));
    assert!(wants_json(&args(&["--json", "version"])));
    assert!(!wants_json(&args(&["x", "--", "--json"])));
    assert!(!wants_json(&args(&["task", "list"])));
}

#[test]
fn global_options_go_anywhere_on_the_line() {
    let cli = Cli::try_parse_from(["atm", "task", "details", "T-1", "--json", "-n"]).unwrap();
    assert!(cli.json && cli.dry_run);
    let cli = Cli::try_parse_from(["atm", "-j", "version"]).unwrap();
    assert!(cli.json);
}

/// `--agent NAME` or `--agent=NAME` before any `--`, empty when it has no name; run as someone else when there is one
#[test]
fn agent_is_read_before_a_double_dash() {
    for (line, agent) in [
        (
            vec!["task", "state", "T-1", "done", "--agent", "claude:b"],
            Some("claude:b"),
        ),
        (
            vec!["task", "state", "T-1", "done", "--agent=claude:c"],
            Some("claude:c"),
        ),
        (vec!["task", "state", "--agent"], Some("")),
        (vec!["task", "note", "T-1", "--", "--agent", "x"], None),
        (vec!["version"], None),
    ] {
        let line = args(&line);
        assert_eq!(agent_arg(&line).as_deref(), agent, "{line:?}");
        assert_eq!(as_someone_else(&line), agent.is_some(), "{line:?}");
    }
}

/// What each command does around itself: whether its `--agent` is a filter, whether it brings an outdated server
/// along, renews its caller's claims, and reminds an agent to watch its reviews. One row per kind of command
#[test]
fn each_command_does_what_it_should_around_itself() {
    // (the line, its --agent a filter, refreshes the server, renews claims, reminds to watch)
    for (line, filter, refreshes, renews, reminds) in [
        (vec!["task", "list", "--agent", "x"], true, true, true, true),
        (vec!["task", "details", "T-1"], false, true, true, true),
        (vec!["loop", "next"], false, true, true, true),
        (
            vec!["claim", "heartbeat", "--auto"],
            false,
            true,
            false,
            false,
        ),
        (vec!["review", "watch"], false, true, true, false),
        (vec!["doctor"], false, true, true, true),
        (
            vec!["db", "merge-driver", "a", "b", "c"],
            false,
            false,
            false,
            false,
        ),
        (vec!["service", "status"], false, false, false, false),
        (vec!["_serve", "/state", "7781"], false, false, false, false),
        (vec!["completion", "zsh"], false, false, false, false),
        (vec!["docs"], false, false, false, false),
        (vec!["version"], false, false, false, false),
        (vec!["help"], false, false, false, false),
        (vec!["_lock-test"], false, false, false, false),
        (
            vec![
                "_claim-watch",
                "T-1",
                "--shell",
                "1",
                "--started",
                "1970-01-01T00:00:01Z",
                "--until",
                "1",
                "--every",
                "1",
                "--agent",
                "claude:a",
            ],
            false,
            false,
            false,
            false,
        ),
    ] {
        let parsed = command(&line);
        assert_eq!(
            (
                parsed.agent_is_a_filter(),
                parsed.refreshes_server(),
                parsed.renews_claims(),
                parsed.reminds_to_watch()
            ),
            (filter, refreshes, renews, reminds),
            "{line:?}"
        );
    }
}

/// An error as atm reports it: `atm: <message>` for people, `{"error", "code"}` exactly with `--json`
#[test]
fn an_error_is_reported_as_text_or_json() {
    report("no task T-9", 3, false);
    assert_eq!(printed_err(), "atm: no task T-9\n");
    report("no task T-9", 3, true);
    let line = printed_err();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&line).unwrap(),
        json!({"error": "no task T-9", "code": 3})
    );
    assert!(line.ends_with("}\n"));
    assert_eq!(printed(), "");
}

/// A line clap refuses: exit code 2, clap's words, as text (with its tip) or as one JSON line; help asked for, or a
/// group given without its command: the help on stdout, exit code 0
#[test]
fn a_parse_error_is_reported_with_its_exit_code() {
    let refused = |line: &[&str]| {
        Cli::try_parse_from(std::iter::once("atm").chain(line.iter().copied()))
            .expect_err("refused")
    };
    let unknown = refused(&["nope"]);
    assert_eq!(parse_error(&unknown, false), 2);
    let text = printed_err();
    assert!(
        text.starts_with("atm: unrecognized subcommand 'nope'"),
        "{text}"
    );
    assert!(text.contains("Usage:"), "{text}");
    assert_eq!(parse_error(&unknown, true), 2);
    let as_json: serde_json::Value = serde_json::from_str(&printed_err()).unwrap();
    assert_eq!(as_json["code"], json!(2));
    let message = as_json["error"].as_str().unwrap();
    assert!(
        message.starts_with("unrecognized subcommand 'nope'"),
        "{message}"
    );
    assert!(
        !message.contains('\n') && !message.contains("Usage:"),
        "{message}"
    );
    // A group alone: its help, on stdout
    assert_eq!(parse_error(&refused(&["task"]), true), 0);
    assert!(printed().contains("Usage:"));
    assert_eq!(printed_err(), "");
}

/// T-439: a command renews its caller's own live claims due for renewal (ten minutes since the last), not another
/// agent's, not one whose lease ran out; with no project there, nothing happens and nothing is said
#[test]
fn a_command_renews_its_callers_due_claims() {
    let later = "2026-01-02T04:00:00Z";
    let mut folder = folder_with_records(
        json!([{"id": "T-1", "name": "a", "status": "in_progress"},
               {"id": "T-2", "name": "b", "status": "in_progress"},
               {"id": "T-3", "name": "c", "status": "in_progress"}]),
        json!({"claims": {
            "T-1": claim("T-1", AGENT, later),
            "T-2": claim("T-2", "claude:other", later),
            "T-3": claim("T-3", AGENT, "2026-01-02T01:00:00Z"),
        }}),
    );
    renew_own_claims(&mut folder);
    let claims = folder.project().unwrap().store().read_coordination();
    let renewed = |task: &str| {
        claims
            .claim(&atm_common::TaskId::parse(task).unwrap())
            .and_then(|c| c.renewed_at().map(|at| at.to_string()))
    };
    assert_eq!(renewed("T-1").as_deref(), Some(NOW));
    assert_eq!(renewed("T-2"), None, "another agent's");
    assert_eq!(renewed("T-3"), None, "its lease ran out");
    renew_own_claims(&mut nowhere());
    assert_eq!(printed_err(), "");
}

/// The folder atm runs in: the current one, in its real form; `--dir` refused, or a current folder that can't be read,
/// reported (as JSON with `--json`) with its exit code
#[test]
fn atm_runs_in_the_current_folder_or_says_why_not() {
    let here = std::env::temp_dir();
    assert_eq!(
        working_folder(&args(&["version"]), None, Ok(here.clone())),
        Ok(atm_common::pathtext::real(&here))
    );
    let refused = working_folder(&args(&["version"]), Some(OsStr::new("x")), Ok(here.clone()));
    assert_eq!(
        (refused, printed_err()),
        (Err(2), "atm: --dir: no folder 'x'\n".into())
    );
    // A folder of several parts, named as atm shows a path, `/` between every part (T-480, ATM-995)
    let nested = std::path::Path::new("parent").join("child");
    let refused = working_folder(
        &args(&["version"]),
        Some(nested.as_os_str()),
        Ok(here.clone()),
    );
    assert_eq!(
        (refused, printed_err()),
        (Err(2), "atm: --dir: no folder 'parent/child'\n".into())
    );
    let refused = working_folder(&args(&["-j", "version"]), Some(OsStr::new("")), Ok(here));
    let answer: serde_json::Value = serde_json::from_str(&printed_err()).unwrap();
    assert_eq!(
        (refused, answer),
        (Err(2), json!({"error": "--dir: no folder ''", "code": 2}))
    );
    let gone = std::io::Error::from(std::io::ErrorKind::NotFound);
    assert_eq!(working_folder(&args(&["version"]), None, Err(gone)), Err(1));
    assert!(printed_err().starts_with("atm: can't read the current folder: "));
}

/// The line clap reads, else its exit code: 2 for a line atm can't read, 0 for help asked for
#[test]
fn a_line_is_parsed_or_ends_with_its_exit_code() {
    assert!(matches!(parse(&args(&["-j", "version"])), Ok(cli) if cli.json));
    assert!(matches!(parse(&args(&["nope"])), Err(2)));
    assert!(printed_err().starts_with("atm: unrecognized subcommand 'nope'"));
    // Help printed by clap itself, as it is asked for
    assert!(matches!(parse(&args(&["--help"])), Err(0)));
}

/// A line run in a folder: its command's exit code, its error reported as text or as JSON with its code
#[test]
fn a_command_ends_with_its_exit_code_and_its_error_reported() {
    let run_line = |words: &[&str], folder: &mut commands::WorkingFolder| {
        let line = args(words);
        let cli = parse(&line).unwrap_or_else(|code| panic!("{words:?}: {code}"));
        run(cli, &line, folder)
    };
    let mut f = folder(json!([]), json!([]), json!({}));
    assert_eq!(run_line(&["version"], &mut f), 0);
    assert_eq!(printed(), format!("{}\n", atm_common::VERSION));
    assert_eq!(run_line(&["loop", "next"], &mut f), 3, "no task available");
    let _ = printed();
    let code = run_line(&["task", "details", "T-9"], &mut f);
    assert_ne!(code, 0);
    assert!(printed_err().starts_with("atm: "));
    let code = run_line(&["task", "details", "T-9", "--json"], &mut f);
    let answer: serde_json::Value = serde_json::from_str(&printed_err()).unwrap();
    assert_eq!(answer["code"], json!(code));
}

/// An agent harness's session can't run a command as a person (ATM-660), but may filter by one
#[test]
fn an_agents_session_is_refused_a_persons_name() {
    let memory =
        atm_lib::runtime::MemoryRuntime::of(atm_lib::MemoryStore::without_data()).in_environment(
            atm_common::FakeEnvironment::of(&[("CLAUDE_CODE_SESSION_ID", "abc")]),
        );
    let mut f = commands::WorkingFolder::with(
        crate::commands::test_project::nowhere_folder(),
        memory.runtime(),
        memory.open("p1"),
    );
    let line = args(&["task", "state", "T-1", "done", "--agent", "Hakan"]);
    assert_eq!(run(parse(&line).unwrap(), &line, &mut f), 2);
    assert!(printed_err().starts_with("atm: claude:abc is an agent's session"));
    let line = args(&["task", "list", "--agent", "Hakan"]);
    assert_eq!(run(parse(&line).unwrap(), &line, &mut f), 0, "a filter");
}

/// ATM-642: a person is never reminded, nor anyone where there is no project; an agent with nothing open and nothing
/// unread is told nothing
#[test]
fn only_an_agent_with_something_to_watch_is_reminded() {
    let memory = atm_lib::runtime::MemoryRuntime::of(atm_lib::MemoryStore::without_data());
    let mut as_person = commands::WorkingFolder::with(
        crate::commands::test_project::nowhere_folder(),
        memory.runtime(),
        memory.open("p1").with_actor(Some("Hakan".into())),
    );
    remind_to_watch(&mut as_person);
    remind_to_watch(&mut nowhere());
    remind_to_watch(&mut folder(json!([]), json!([]), json!({})));
    // A project that can't be opened (its settings name a store atm doesn't know): nowhere to look
    let dir = atm_common::test_dir::TestDir::new();
    let mut unopened = crate::commands::test_project::project_folder_in(&dir);
    dir.with_file(".agentic-task-manager/config", "store = cloud\n");
    remind_to_watch(&mut unopened);
    assert_eq!(printed_err(), "");
}

/// ATM-642, ATM-708: an agent with a review of its work open, and no watch, is reminded after its command, and told
/// of what a person said that it hasn't read
#[test]
fn an_agent_with_an_open_review_and_no_watch_is_reminded() {
    let dir = atm_common::test_dir::TestDir::new();
    let mut f = crate::commands::test_project::folder_with_review(&dir);
    let listing = args(&["task", "list"]);
    assert_eq!(run(parse(&listing).unwrap(), &listing, &mut f), 0);
    let told = printed_err();
    assert!(
        told.starts_with("atm: you aren't watching your reviews (1 open: CR-1)"),
        "{told}"
    );
    let line = args(&[
        "review",
        "comment",
        "CR-1",
        "--body",
        "Why?",
        "--agent",
        crate::commands::test_project::PERSON,
    ]);
    assert_eq!(run(parse(&line).unwrap(), &line, &mut f), 0);
    let _ = (printed(), printed_err());
    assert_eq!(run(parse(&listing).unwrap(), &listing, &mut f), 0);
    let told = printed_err();
    assert!(
        told.starts_with("atm: 1 unread about your work"),
        "not reminded again so soon: {told}"
    );
}

/// `_serve` whose configuration can't be loaded in the folder's environment: said, ending with 1, no server started.
/// One that serves runs till it is stopped: the CLI suite's `atm service` runs it
#[test]
fn a_server_whose_configuration_cant_be_loaded_ends_with_1() {
    let memory =
        atm_lib::runtime::MemoryRuntime::of(atm_lib::MemoryStore::without_data()).in_environment(
            atm_common::FakeEnvironment::of(&[("ATM_WORKSPACES_STORE", "cloud")]),
        );
    let mut f = commands::WorkingFolder::with(
        crate::commands::test_project::nowhere_folder(),
        memory.runtime(),
        memory.open("p1"),
    );
    let line = args(&["_serve", "/state", "7781"]);
    assert_eq!(run(parse(&line).unwrap(), &line, &mut f), 1);
    let said = printed_err();
    assert!(said.starts_with("atm: workspaces.store = cloud"), "{said}");
}

/// Each command group reaches its command: a line of each, read-only, run on a project in memory ends with its exit
/// code and prints what its command prints, or refuses as it does. Not here: `_serve` that serves (a server till it is
/// stopped), and `_claim-watch` holding a claim (a watcher till its shell ends), which the CLI suite runs
#[test]
fn each_command_reaches_its_own() {
    let mut f = folder(
        json!([{"id": "T-1", "name": "One", "type": "feature", "status": "todo"}]),
        json!([]),
        json!({}),
    );
    for (words, code, prints) in [
        (&["task", "list"][..], 0, "T-1"),
        (&["project", "status"], 0, "1"),
        (&["sprint", "list"], 0, ""),
        (&["release", "list"], 0, ""),
        (&["component", "list"], 0, ""),
        (&["label", "rename", "ui", "web", "--dry-run"], 0, ""),
        (&["inbox", "list"], 0, ""),
        (&["loop", "next"], 0, "T-1"),
        (&["claim", "list"], 0, ""),
        (&["review", "list"], 0, ""),
        (&["workspace", "list"], 0, "default"),
        (
            &[
                "vcs",
                "pr",
                "T-1",
                "--number",
                "3",
                "--url",
                "https://example.com/pr/3",
                "--dry-run",
            ],
            0,
            "",
        ),
        (&["db", "archive", "--dry-run"], 0, ""),
        (&["doctor"], 0, ""),
        (&["agents", "status"], 0, ""),
        (&["version"], 0, atm_common::VERSION),
        (&["service", "status"], 0, ""),
        (&["_lock-test"], 2, "no task files to maintain"),
        (&["docs"], 0, "rules"),
        (&["help"], 0, "Usage"),
        (&["completion", "zsh"], 0, "atm"),
        // A watch whose time is long past ends at once
        (
            &[
                "_claim-watch",
                "T-1",
                "--shell",
                "1",
                "--started",
                "1970-01-01T00:00:01Z",
                "--until",
                "1",
                "--every",
                "1",
                "--agent",
                "claude:a",
            ],
            0,
            "",
        ),
    ] {
        let line = args(words);
        let cli = parse(&line).unwrap_or_else(|c| panic!("{words:?}: {c}"));
        let ended = run(cli, &line, &mut f);
        let (out, err) = crate::output::printed();
        let out = out + &err;
        assert_eq!(ended, code, "{words:?}: {out}");
        assert!(out.contains(prints), "{words:?}: {out}");
    }
}
