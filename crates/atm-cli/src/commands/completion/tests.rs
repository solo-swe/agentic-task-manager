//! Completion (ATM-927): which arguments atm completes, and what each completes to in a folder, its project in memory;
//! nothing where there is no project. The shell asking (`COMPLETE=<shell> atm …`) is clap_complete's, and the CLI
//! suite's.

use serde_json::json;

use super::*;
use crate::commands::test_project::{folder, nowhere};

/// A project with two tasks, a sprint of each state, a release with a name and one without, a component with a label
fn planned() -> WorkingFolder<'static> {
    folder(
        json!([{"id": "T-1", "name": "one", "status": "todo"},
               {"id": "T-2", "name": "two", "status": "done"}]),
        json!([]),
        json!({
            "sprints": [
                {"id": "S1", "state": "active", "goal": "ship it"},
                {"id": "S2", "state": "planned"},
                {"id": "S0", "state": "closed"},
            ],
            "releases": [{"id": "1.0", "name": "First", "state": "planned"}, {"id": "0.9", "state": "archived"}],
            "components": [{"id": "ui", "label": "Dashboard", "paths": ["dashboard/**"]}],
        }),
    )
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(v, h)| ((*v).to_owned(), (*h).to_owned()))
        .collect()
}

#[test]
fn values_are_found_by_command_and_argument() {
    // (the command, its argument, what completes it)
    let completer = |path: &str, arg: &str| values_for(path, arg).map(|f| f as usize);
    for (path, arg, values) in [
        ("task state", "next_state", Some(state_targets as Values)),
        ("db unarchive", "ids", None),
        ("task details", "task_ids", Some(task_ids as Values)),
        ("task add", "sprint", Some(sprints as Values)),
        ("sprint close", "carry_to", Some(sprints as Values)),
        ("release notes", "release_id", Some(releases as Values)),
        ("task add", "release", Some(releases as Values)),
        ("component edit", "component_id", Some(components as Values)),
        ("task list", "status", Some(statuses as Values)),
        ("task add", "type_", Some(types as Values)),
        ("task add", "priority", Some(priorities as Values)),
        ("docs", "topic", Some(topics as Values)),
        ("agents install", "harness", Some(harnesses as Values)),
        ("release add", "name", None),
    ] {
        assert_eq!(
            completer(path, arg),
            values.map(|f| f as usize),
            "{path} {arg}"
        );
    }
}

/// Each completes to the project's own values, with their help: the tasks by ID and name, the sprints not closed (by
/// their goal, else their state), the releases (by name, else state), the components (by label)
#[test]
fn each_completes_to_the_projects_values() {
    let mut here = planned();
    assert_eq!(
        task_ids(&mut here),
        pairs(&[("T-1", "one"), ("T-2", "two")])
    );
    assert_eq!(
        sprints(&mut here),
        pairs(&[("S1", "ship it"), ("S2", "planned")])
    );
    assert_eq!(
        releases(&mut here),
        pairs(&[("1.0", "First"), ("0.9", "archived")])
    );
    assert_eq!(components(&mut here), pairs(&[("ui", "Dashboard")]));
    for (values, first) in [
        (statuses as Values, "todo"),
        (types as Values, "feature"),
        (priorities as Values, "P0"),
    ] {
        let listed = values(&mut here);
        assert!(listed.iter().any(|(id, _)| id == first), "{listed:?}");
    }
    assert_eq!(
        state_targets(&mut here)[0],
        ("in_progress".into(), "start".into())
    );
    assert_eq!(state_targets(&mut here).len(), 6);
    assert!(topics(&mut here).iter().any(|(t, _)| t == "rules"));
    assert!(harnesses(&mut here).iter().any(|(h, _)| h == "claude"));
}

/// Where there is no project, the project's values complete to nothing, and the others as anywhere
#[test]
fn nothing_of_a_project_completes_where_there_is_none() {
    for values in [
        task_ids as Values,
        sprints,
        releases,
        components,
        statuses,
        types,
        priorities,
    ] {
        assert_eq!(values(&mut nowhere()), Vec::new());
    }
    assert_eq!(state_targets(&mut nowhere()).len(), 6);
}

/// Candidates carry their help when they have one; a completer that fails completes to nothing
#[test]
fn candidates_carry_their_help_and_a_failure_is_nothing() {
    let shown = candidates_in(components, &mut planned());
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].get_value(), "ui");
    assert_eq!(
        shown[0].get_help().map(ToString::to_string).as_deref(),
        Some("Dashboard")
    );
    let unhelped = candidates_in(|_| pairs(&[("x", "")]), &mut nowhere());
    assert_eq!(unhelped[0].get_help(), None);
    let failing = candidates_in(|_| panic!("a broken task file"), &mut nowhere());
    assert_eq!(failing.len(), 0);
}

/// `settle` keeps each positional where it was and drops the `help` subcommands; the tree shell completion reads has the
/// completers on the arguments, in the runtime it was given (ATM-987), the tree clap parses with none
#[test]
fn the_tree_is_settled_with_its_completers_only_for_completion() {
    let runtime = Ok(atm_lib::runtime::MemoryRuntime::default().runtime());
    let completing = crate::cli::completing_command(&runtime);
    for tree in [crate::cli::cli_command(), completing.clone()] {
        let state = tree
            .find_subcommand("task")
            .and_then(|t| t.find_subcommand("state"))
            .expect("task state");
        let positionals: Vec<&str> = state
            .get_positionals()
            .map(|a| a.get_id().as_str())
            .collect();
        assert_eq!(positionals[..2], ["task_id", "next_state"]);
        assert!(
            tree.find_subcommand("task")
                .and_then(|t| t.find_subcommand("help"))
                .is_none()
        );
    }
    let completer = |tree: &clap::Command| {
        tree.find_subcommand("task")
            .and_then(|t| t.find_subcommand("state"))
            .and_then(|s| s.get_arguments().find(|a| a.get_id() == "task_id"))
            .and_then(|a| {
                a.get::<clap_complete::engine::ArgValueCandidates>()
                    .map(clap_complete::engine::ArgValueCandidates::candidates)
            })
    };
    // The completing tree's completer runs on its runtime (in memory here); the plain tree has none
    assert!(completer(&completing).is_some());
    assert!(completer(&crate::cli::cli_command()).is_none());
}

#[test]
fn each_shell_has_its_line() {
    for (shell, line) in [
        (Shell::Bash, "source <(COMPLETE=bash atm)"),
        (Shell::Zsh, "source <(COMPLETE=zsh atm)"),
        (Shell::Fish, "COMPLETE=fish atm | source"),
        (
            Shell::Powershell,
            "$env:COMPLETE = \"powershell\"; atm | Out-String | Invoke-Expression; Remove-Item Env:\\COMPLETE",
        ),
    ] {
        assert_eq!(shell.activation(), line);
    }
    // Named as the command line names them
    assert_eq!(
        <Shell as clap::ValueEnum>::from_str("powershell", false),
        Ok(Shell::Powershell)
    );
}
