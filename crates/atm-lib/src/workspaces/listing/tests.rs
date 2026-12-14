//! A workspace's projects as the dashboard lists them (each with its parts, a missing one as missing, the summaries
//! kept while nothing changed), read side by side, and search across them.

use serde_json::{Value, json};

use super::super::test_support::{
    a_project, a_project_with, in_folder, listing_in_default, project_named,
};
use super::super::{SEARCH_QUERY_CAP, Workspaces};
use super::{par_map, remote_entries};
use crate::machines::MachineAddress;
use crate::runtime::MemoryRuntime;
use atm_common::test_dir::TestDir;
use atm_common::{Machine, MachineGroup, MachineHost, MachineId, RemoteEntry, WorkspaceId};

#[test]
fn par_map_keeps_the_order_for_none_one_and_more_than_the_threads() {
    let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    for n in [0, 1, 2, threads, threads * 3 + 1] {
        let items: Vec<usize> = (0..n).collect();
        assert_eq!(
            par_map(&items, |i| i * 2),
            (0..n).map(|i| i * 2).collect::<Vec<_>>(),
            "{n} items"
        );
    }
}

#[test]
fn par_map_passes_a_panic_on_to_its_caller() {
    let items: Vec<usize> = (0..8).collect();
    let result = std::panic::catch_unwind(|| {
        par_map(&items, |&i| {
            assert!(i != 5, "item five");
            i
        })
    });
    assert!(result.is_err());
}

#[test]
fn a_missing_project_is_listed_as_missing_and_never_searched() {
    let home = TestDir::new();
    let nowhere = home.path().join("nowhere");
    listing_in_default(
        home.path(),
        &json!([{"id": "gone", "name": "Gone", "path": nowhere.to_string_lossy()}]),
    );
    let workspace = in_folder(home.path()).default_workspace();
    let projects = workspace.listing().projects();
    assert_eq!(projects.len(), 1);
    // Served whole, in its order, with nothing but its entry's
    assert_eq!(
        json!(projects[0]).to_string(),
        format!(
            r#"{{"id":"gone","name":"Gone","path":{},"missing":true,"summary":null,"worktrees":[],"logo":null}}"#,
            json!(nowhere.to_string_lossy())
        )
    );
    assert_eq!(projects[0].shown_name(), "Gone");
    assert!(workspace.search("anything").is_empty());
    assert!(
        workspace.find(&project_named("gone")).is_some()
            && workspace.find(&project_named("x")).is_none()
    );
    assert!(workspace.members()[0].missing);
}

#[test]
fn a_listing_of_several_projects_read_side_by_side_keeps_each_ones_parts_with_it() {
    let home = TestDir::new();
    let mut entries = Vec::new();
    // Project i has i + 1 tasks; the third is missing
    for i in 0..5usize {
        let name = format!("p{i}");
        let folder = if i == 2 {
            home.path().join(&name)
        } else {
            let tasks: Vec<Value> = (0..=i)
                .map(|t| json!({"id": format!("T-{}", t + 1), "name": format!("Task {t}")}))
                .collect();
            a_project_with(home.path(), &name, &Value::Array(tasks))
        };
        entries.push(
            json!({"id": name, "name": name.to_uppercase(), "path": folder.to_string_lossy()}),
        );
    }
    listing_in_default(home.path(), &Value::Array(entries));
    let workspace = in_folder(home.path()).default_workspace();
    let listing = workspace.listing();
    let projects = listing.projects();
    let seen: Vec<(&str, bool, Option<usize>)> = projects
        .iter()
        .map(|p| {
            (
                p.id.as_ref().unwrap().as_str(),
                p.missing,
                p.summary.as_ref().map(|s| s.total),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            ("p0", false, Some(1)),
            ("p1", false, Some(2)),
            ("p2", true, None),
            ("p3", false, Some(4)),
            ("p4", false, Some(5)),
        ]
    );
    // Without a short name, shown by its name
    assert_eq!(projects[0].shown_name(), "P0");
    // Asked again with nothing changed: the same list and stamp, from the summaries kept
    let again = workspace.listing();
    assert_eq!((again.projects(), &again.stamp), (projects, &listing.stamp));
}

#[test]
fn a_projects_summary_is_worked_out_again_once_its_task_data_changed() {
    let home = TestDir::new();
    let folder = a_project_with(home.path(), "app", &json!([{"id": "T-1", "name": "One"}]));
    listing_in_default(
        home.path(),
        &json!([{"id": "app", "name": "App", "path": folder.to_string_lossy()}]),
    );
    let workspace = in_folder(home.path()).default_workspace();
    let total = || {
        workspace.listing().projects()[0]
            .summary
            .as_ref()
            .unwrap()
            .total
    };
    assert_eq!(total(), 1);
    let tasks = json!([{"id": "T-1", "name": "One"}, {"id": "T-2", "name": "Two"}]);
    std::fs::write(
        folder.join(atm_common::TASK_DIR).join("tasks.json"),
        json!({"meta": {"id": "app-id", "project": "app"}, "tasks": tasks}).to_string(),
    )
    .unwrap();
    assert_eq!(total(), 2);
}

/// ATM-920: the day the summaries are counted by is the runtime's clock's, read on each listing: a new day is a new
/// stamp, though nothing else changed
#[test]
fn a_listing_counts_by_its_runtimes_day() {
    let store = atm_db::MemoryStore::new(Vec::new(), Vec::new(), &serde_json::Map::new()).unwrap();
    let clock = std::sync::Arc::new(atm_common::FixedClock::at_iso("2026-05-01T23:59:00Z"));
    let runtime = crate::runtime::MemoryRuntime::of(store)
        .runtime()
        .with_clock(clock.clone());
    let workspace = Workspaces::of(runtime).default_workspace();
    let day = || {
        workspace.listing().stamp.summaries[0]
            .as_ref()
            .unwrap()
            .day
            .clone()
    };
    assert_eq!(day(), "2026-05-01");
    clock.advance(std::time::Duration::from_mins(1));
    assert_eq!(day(), "2026-05-02");
}

#[test]
fn a_project_is_shown_by_its_short_name_else_its_name_else_its_id() {
    let home = TestDir::new();
    let folder = a_project(home.path(), "app");
    let with_key = |key: &str| {
        std::fs::write(
            folder.join(atm_common::TASK_DIR).join("tasks.json"),
            json!({"meta": {"id": "app-id", "project": "app", "key": key}, "tasks": []})
                .to_string(),
        )
        .unwrap();
    };
    listing_in_default(
        home.path(),
        &json!([
            {"id": "app", "name": "App", "path": folder.to_string_lossy()},
            {"id": "nameless", "path": home.path().join("nowhere").to_string_lossy()}
        ]),
    );
    let workspace = in_folder(home.path()).default_workspace();
    let shown = || -> Vec<String> {
        let projects = workspace.listing().projects();
        projects
            .iter()
            .map(|p| p.shown_name().to_string())
            .collect()
    };
    with_key("APP");
    assert_eq!(shown(), ["APP", "nameless"]);
    // An empty short name is none
    with_key("");
    assert_eq!(shown(), ["App", "nameless"]);
}

#[test]
fn a_workspace_search_finds_each_projects_tasks_and_ignores_a_blank_query() {
    let home = TestDir::new();
    let folder = a_project_with(
        home.path(),
        "one",
        &json!([{"id": "T-1", "name": "Parse config"}, {"id": "T-2", "name": "Other"}]),
    );
    let workspaces = in_folder(home.path());
    let workspace = workspaces.default_workspace();
    workspace
        .add_project(Some(&folder.to_string_lossy()), home.path())
        .unwrap();
    assert_eq!(
        json!(workspace.search("CONFIG")),
        json!({"one-id": ["T-1"]})
    );
    assert!(workspace.search("   ").is_empty());
    assert!(workspace.search("nothing-matches").is_empty());
    // Past the query's cap, the rest doesn't count
    let long = format!("config{}", " ".repeat(SEARCH_QUERY_CAP)) + "nothing-matches";
    assert_eq!(json!(workspace.search(&long)), json!({"one-id": ["T-1"]}));
    // The project's name counts as part of every task's text
    assert_eq!(
        json!(workspace.search("one other")),
        json!({"one-id": ["T-2"]})
    );
    // Listed twice under one ID: its results once; listed without an ID: none to give them by
    let two = a_project_with(
        home.path(),
        "two",
        &json!([{"id": "T-1", "name": "Config too"}]),
    );
    let path = |p: &std::path::Path| p.to_string_lossy().to_string();
    listing_in_default(
        home.path(),
        &json!([
            {"id": "one-id", "name": "One", "path": path(&folder)},
            {"id": "one-id", "name": "One", "path": path(&folder)},
            {"name": "Two", "path": path(&two)},
        ]),
    );
    let workspace = in_folder(home.path()).default_workspace();
    assert_eq!(
        json!(workspace.search("config")),
        json!({"one-id": ["T-1"]})
    );
}

/// A machine's group as a workspace's file keeps it: `entries` each as JSON
fn group(machine: &str, entries: &Value) -> MachineGroup {
    serde_json::from_value(json!({"machine": machine, "projects": entries})).unwrap()
}

fn a_machine(id: &str, name: &str) -> Machine {
    Machine::new(
        MachineId::parse(id).unwrap(),
        name,
        MachineHost::parse("box.lan").unwrap(),
        None,
        None,
        MemoryRuntime::NOW,
    )
}

/// ATM-1043: each remote entry is listed with its machine's name (its ID when the machine isn't listed), a project with
/// its ID and name there, all of a workspace's with neither; one of a kind this atm doesn't know is left out
#[test]
fn remote_entries_are_listed_with_their_machines_names() {
    let groups = [
        group(
            "box",
            &json!([
                {"workspace": "work", "id": "atm", "name": "ATM", "path": "/src/atm"},
                {"all": true, "id": "ignored", "name": "ignored"},
                {"kind": "a newer one"},
            ]),
        ),
        group("gone", &json!([{"path": "/p"}])),
    ];
    let listed = remote_entries(&groups, &[a_machine("box", "Build box")]);
    assert_eq!(
        json!(listed),
        json!([
            {"machine": "box", "machine_name": "Build box", "workspace": "work", "all": false, "id": "atm", "name": "ATM"},
            {"machine": "box", "machine_name": "Build box", "workspace": "default", "all": true, "id": null, "name": null},
            {"machine": "gone", "machine_name": "gone", "workspace": "default", "all": false, "id": null, "name": null},
        ])
    );
    assert_eq!(remote_entries(&[], &[a_machine("box", "Build box")]), []);
}

/// ATM-1043: a workspace's listing has its remote projects, and its stamp moves when they or their machine's name do
#[test]
fn a_workspaces_listing_has_its_remote_projects_and_its_stamp_follows_them() {
    let memory = MemoryRuntime::default();
    let runtime = memory.runtime();
    let workspace = WorkspaceId::default_workspace();
    let address = MachineAddress {
        host: MachineHost::parse("box.lan").unwrap(),
        user: None,
        port: None,
    };
    runtime
        .machines()
        .keep(&address, Some("Build box"))
        .unwrap();
    let box_id = MachineId::parse("box").unwrap();
    let before = runtime.workspaces().default_workspace().listing().stamp;
    assert_eq!(before.remote, []);
    let all = RemoteEntry::all(workspace.clone(), MemoryRuntime::NOW);
    runtime
        .machines()
        .add_to_workspace(&workspace, &box_id, &all)
        .unwrap();
    let default = runtime.workspaces().default_workspace();
    // ATM-1053: the Workspaces screen's read of them, as the listing has them, and counted with its projects
    assert_eq!(default.remote_members(), default.listing().remote());
    assert_eq!(runtime.workspaces().summary().workspaces[0].projects, 1);
    let listing = default.listing();
    assert_eq!(listing.projects(), []);
    assert_eq!(
        json!(listing.remote()),
        json!([{"machine": "box", "machine_name": "Build box", "workspace": "default", "all": true, "id": null, "name": null}])
    );
    assert_ne!(listing.stamp, before);
    runtime.machines().rename(&box_id, "Builder").unwrap();
    let renamed = runtime.workspaces().default_workspace().listing().stamp;
    assert_ne!(renamed, listing.stamp, "a machine renamed");
    assert_eq!(renamed.remote[0].machine_name, "Builder");
}
