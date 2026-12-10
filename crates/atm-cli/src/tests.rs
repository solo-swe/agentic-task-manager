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
            .claim(task)
            .and_then(|c| c.renewed_at().map(|at| at.to_string()))
    };
    assert_eq!(renewed("T-1").as_deref(), Some(NOW));
    assert_eq!(renewed("T-2"), None, "another agent's");
    assert_eq!(renewed("T-3"), None, "its lease ran out");
    renew_own_claims(&mut nowhere());
    assert_eq!(printed_err(), "");
}

/// ATM-642: a person is never reminded, nor anyone where there is no project; an agent with nothing open and nothing
/// unread is told nothing
#[test]
fn only_an_agent_with_something_to_watch_is_reminded() {
    let memory = atm_lib::runtime::MemoryRuntime::of(atm_lib::schemes::MemoryProject::new(
        atm_lib::MemoryStore::without_data(),
    ));
    let mut as_person = commands::WorkingFolder::with(
        Path::new("/no/project/here"),
        memory.runtime(),
        memory.open("p1").with_actor(Some("Hakan".into())),
    );
    remind_to_watch(&mut as_person);
    remind_to_watch(&mut nowhere());
    remind_to_watch(&mut folder(json!([]), json!([]), json!({})));
    assert_eq!(printed_err(), "");
}
