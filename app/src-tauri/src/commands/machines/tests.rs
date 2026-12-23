//! The machines' commands' unit tests (ATM-1036), on Tauri's mock runtime: each called as the page calls it, on a mock
//! app whose state is an atm of memory parts, its machine `box` reached through a fake connection. What each keeps,
//! and that a refusal or a failed connection keeps nothing; the rules themselves are atm-lib's tests'. Reaching a
//! machine for real is atm-api's integration tests'.

use std::sync::Arc;
use std::time::Duration;

use atm_lib::remote::{FakeLinkOpener, FakeMachineLink};
use atm_lib::runtime::MemoryRuntime;
use atm_protocol::{Call, HttpBody, HttpHeaders, HttpStatus, Reply};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::async_runtime::block_on;

use super::super::tests::{app_on, json_of, recorded};
use super::*;

/// An answer as the page reads it
fn sent(answer: &impl Serialize) -> Value {
    serde_json::to_value(answer).expect("an answer serializes")
}

fn box_id() -> MachineId {
    MachineId::parse("box").unwrap()
}

fn reply(status: u16, body: &str) -> Reply {
    Reply::Http {
        status: HttpStatus::new(status).unwrap(),
        headers: HttpHeaders::new(Vec::new()).unwrap(),
        body: HttpBody::new(body.as_bytes().to_vec()).unwrap(),
    }
}

/// `atm service` on `box`: whoami as atm 0.50.0, its workspace `default` listing the project `ATM` at `/src/atm`
fn atm_there() -> Arc<FakeMachineLink> {
    Arc::new(FakeMachineLink::answering(|call| {
        let Call::Http { path, .. } = call;
        Ok(match path.as_str() {
            "__atm/whoami" => reply(200, r#"{"atm": true, "version": "0.50.0"}"#),
            "api/v2/workspaces" => reply(200, r#"{"workspaces": [{"id": "default"}]}"#),
            "api/v2/workspaces/default/projects" => reply(
                200,
                r#"{"projects": [{"id": "atm", "name": "ATM", "path": "/src/atm"}]}"#,
            ),
            _ => reply(404, ""),
        })
    }))
}

/// An atm whose `box` is reached through `link`
fn reaching(link: &Arc<FakeMachineLink>) -> MemoryRuntime {
    MemoryRuntime::default().reaching(FakeLinkOpener::default().with(&box_id(), Arc::clone(link)))
}

fn form(host: &str) -> MachineForm {
    MachineForm {
        host: host.into(),
        user: None,
        port: None,
        name: Some("Build box".into()),
    }
}

/// The machines the app lists, by ID
fn listed(app: &tauri::App<tauri::test::MockRuntime>) -> Vec<Value> {
    let machines = block_on(list_machines(app.state())).unwrap();
    sent(&machines)["machines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].clone())
        .collect()
}

/// Add `box` as the page does, telling a channel nobody reads
fn add(
    app: &tauri::App<tauri::test::MockRuntime>,
    form: MachineForm,
    fingerprint: Option<&str>,
) -> Result<MachineAddition, AppError> {
    let (channel, _) = recorded();
    block_on(add_machine(
        app.state(),
        form,
        fingerprint.map(str::to_string),
        channel,
    ))
}

/// A machine is added once atm answers there, the connection's state told on the channel with its words naming it as
/// the user typed it, and then listed
#[test]
fn a_machine_is_added_once_atm_answers_and_then_listed() {
    let link = atm_there();
    let atm = reaching(&link);
    let app = app_on(&atm);
    assert_eq!(listed(&app), Vec::<Value>::new());
    let (channel, told) = recorded();
    let added = sent(&block_on(add_machine(app.state(), form("box"), None, channel)).unwrap());
    assert_eq!(added["outcome"], "added");
    assert_eq!(added["version"], "0.50.0");
    assert_eq!(added["machine"]["name"], "Build box");
    assert_eq!(
        json_of(told.recv_timeout(Duration::from_secs(10)).expect("told")),
        json!({"state": {"kind": "connected"}, "words": null})
    );
    assert_eq!(listed(&app), [json!("box")]);
}

/// ATM-1037: the dialog's suggestions, the `Host` aliases of `~/.ssh/config` in the user's home folder
#[test]
fn the_hosts_of_the_users_ssh_config_are_suggested() {
    use atm_common::test_dir::TestDir;
    use atm_common::{FakeEnvironment, PathText};
    let home = TestDir::new();
    home.with_file(".ssh/config", "Host box\nHost *\n");
    let environment = FakeEnvironment::of(&[("HOME", &home.path().shown())]);
    let atm = MemoryRuntime::default().in_environment(environment);
    let app = app_on(&atm);
    let suggested = block_on(machine_suggestions(app.state())).unwrap();
    assert_eq!(
        sent(&suggested),
        json!({"suggestions": [{"host": "box", "source": "ssh_config"}]})
    );
}

/// What the user typed is checked before any machine is reached: a host or user that could be an option, port 0, a
/// blank name
#[test]
fn a_form_that_isnt_a_machine_is_refused_before_reaching_one() {
    let link = atm_there();
    let atm = reaching(&link);
    let app = app_on(&atm);
    let forms = [
        ("an option for a host", form("-oProxyCommand=x")),
        (
            "an option for a user",
            MachineForm {
                user: Some("-l".into()),
                ..form("box")
            },
        ),
        (
            "port 0",
            MachineForm {
                port: Some(0),
                ..form("box")
            },
        ),
        (
            "a blank name",
            MachineForm {
                name: Some("  ".into()),
                ..form("box")
            },
        ),
    ];
    for (case, form) in forms {
        let refused = add(&app, form, None).unwrap_err();
        assert!(
            matches!(refused, AppError::Invalid(_)),
            "{case}: {refused:?}"
        );
    }
    assert!(link.calls().is_empty(), "no machine reached");
    assert_eq!(atm.link_opener().opened(), Vec::<MachineId>::new());
    assert_eq!(listed(&app), Vec::<Value>::new());
}

/// A new host key stops the adding with its fingerprint, keeping nothing; added again with that fingerprint, it is
/// trusted and the machine kept
#[test]
fn a_new_host_key_is_confirmed_by_adding_again_with_its_fingerprint() {
    let link = atm_there();
    link.set_state(LinkState::HostKeyUnknown {
        fingerprint: "SHA256:abc".into(),
    });
    let atm = reaching(&link);
    let app = app_on(&atm);
    let stopped = add(&app, form("box"), None).unwrap();
    assert_eq!(
        sent(&stopped),
        json!({"outcome": "host_key_unknown", "fingerprint": "SHA256:abc"})
    );
    assert_eq!(listed(&app), Vec::<Value>::new());
    let added = sent(&add(&app, form("box"), Some("SHA256:abc")).unwrap());
    assert_eq!(added["outcome"], "added");
    assert_eq!(link.trusted(), ["SHA256:abc"]);
    assert_eq!(listed(&app), [json!("box")]);
}

/// A machine that can't be reached, or something other than atm answering, keeps nothing and says why (a failed
/// connection's words are atm-lib's to test)
#[test]
fn an_unreached_machine_or_another_server_keeps_nothing() {
    let atm = MemoryRuntime::default();
    let app = app_on(&atm);
    let failed = add(&app, form("box"), None).unwrap_err();
    assert!(matches!(failed, AppError::Failed(_)), "{failed:?}");
    assert_eq!(listed(&app), Vec::<Value>::new());

    let other = Arc::new(FakeMachineLink::answering(|_| Ok(reply(404, ""))));
    let atm = reaching(&other);
    let app = app_on(&atm);
    let refused = add(&app, form("box"), None).unwrap_err();
    assert!(matches!(refused, AppError::Failed(_)), "{refused:?}");
    assert_eq!(listed(&app), Vec::<Value>::new());
}

/// A machine is renamed, then removed from every workspace and the list; an unknown one is refused
#[test]
fn a_machine_is_renamed_and_removed() {
    let link = atm_there();
    let atm = reaching(&link);
    let app = app_on(&atm);
    add(&app, form("box"), None).unwrap();
    let renamed = block_on(rename_machine(app.state(), box_id(), "Builder".into())).unwrap();
    assert_eq!(sent(&renamed)["name"], "Builder");
    let blank = block_on(rename_machine(app.state(), box_id(), " ".into())).unwrap_err();
    assert!(matches!(blank, AppError::Invalid(_)), "{blank:?}");
    block_on(add_remote_projects(
        app.state(),
        WorkspaceId::default_workspace(),
        box_id(),
        WorkspaceId::default_workspace(),
        None,
    ))
    .unwrap();
    // ATM-1042: the list says which workspaces use it, and for what
    let machines = block_on(list_machines(app.state())).unwrap();
    assert_eq!(
        sent(&machines)["uses"],
        json!([{"workspace": "default", "entries": [{"machine": "box", "machine_name": "Builder",
            "workspace": "default", "all": true, "id": null, "name": null}]}])
    );
    let removed = sent(&block_on(remove_machine(app.state(), box_id())).unwrap());
    assert_eq!(removed["machine"]["id"], "box");
    assert_eq!(removed["workspaces"], json!(["default"]));
    assert_eq!(listed(&app), Vec::<Value>::new());
    let machines = block_on(list_machines(app.state())).unwrap();
    assert_eq!(sent(&machines)["uses"], json!([]), "none once it is gone");
    let gone = block_on(remove_machine(app.state(), box_id())).unwrap_err();
    assert!(matches!(gone, AppError::NotFound(_)), "{gone:?}");
    let gone = block_on(rename_machine(app.state(), box_id(), "X".into())).unwrap_err();
    assert!(matches!(gone, AppError::NotFound(_)), "{gone:?}");
}

/// A machine's workspaces and projects are read through its connection, those listed here marked; chosen projects
/// are added here, and nothing chosen writes nothing
#[test]
fn a_machines_projects_are_read_and_chosen_ones_added_here() {
    let link = atm_there();
    let atm = reaching(&link);
    let app = app_on(&atm);
    add(&app, form("box"), None).unwrap();
    let here = WorkspaceId::default_workspace();
    let read = || sent(&block_on(machine_projects(app.state(), box_id(), here.clone())).unwrap());
    assert_eq!(
        read(),
        json!({"workspaces": [{"id": "default", "name": null, "all_listed": false, "projects": [
            {"id": "atm", "name": "ATM", "key": null, "path": "/src/atm", "missing": false, "listed": false}
        ]}]})
    );
    let picked = || {
        Some(vec![PickedProject {
            id: ProjectId::parse("atm").unwrap(),
            name: "ATM".into(),
            path: "/src/atm".into(),
        }])
    };
    let added = block_on(add_remote_projects(
        app.state(),
        here.clone(),
        box_id(),
        WorkspaceId::default_workspace(),
        picked(),
    ))
    .unwrap();
    assert_eq!(sent(&added), json!({"added": 1}));
    assert_eq!(read()["workspaces"][0]["projects"][0]["listed"], true);
    let nothing = block_on(add_remote_projects(
        app.state(),
        here.clone(),
        box_id(),
        WorkspaceId::default_workspace(),
        Some(Vec::new()),
    ))
    .unwrap_err();
    assert!(matches!(nothing, AppError::Invalid(_)), "{nothing:?}");
    let unknown = block_on(machine_projects(
        app.state(),
        MachineId::parse("gone").unwrap(),
        here,
    ))
    .unwrap_err();
    assert!(matches!(unknown, AppError::NotFound(_)), "{unknown:?}");
}

/// ATM-1092: a remote project moves within its machine's group, as the sidebar's header per machine shows it; one it
/// doesn't list is refused and nothing moves
#[test]
fn a_remote_project_moves_within_its_machines_group() {
    use crate::commands::workspaces::move_remote_project;
    let link = atm_there();
    let atm = reaching(&link);
    let app = app_on(&atm);
    add(&app, form("box"), None).unwrap();
    let here = WorkspaceId::default_workspace();
    let picked = |id: &str| PickedProject {
        id: ProjectId::parse(id).unwrap(),
        name: id.into(),
        path: format!("/src/{id}"),
    };
    block_on(add_remote_projects(
        app.state(),
        here.clone(),
        box_id(),
        here.clone(),
        Some(vec![picked("a"), picked("b")]),
    ))
    .unwrap();
    let order = || {
        let machines = block_on(list_machines(app.state())).unwrap();
        sent(&machines)["uses"][0]["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["id"].clone())
            .collect::<Vec<_>>()
    };
    let pid = |id: &str| ProjectId::parse(id).unwrap();
    let moved = block_on(move_remote_project(
        app.handle().clone(),
        app.state(),
        here.clone(),
        box_id(),
        here.clone(),
        pid("b"),
        Some(pid("a")),
    ))
    .unwrap();
    assert_eq!(sent(&moved), json!({"moved": true}));
    assert_eq!(order(), [json!("b"), json!("a")]);

    let unknown = block_on(move_remote_project(
        app.handle().clone(),
        app.state(),
        here.clone(),
        box_id(),
        here,
        pid("z"),
        None,
    ))
    .unwrap_err();
    assert!(matches!(unknown, AppError::NotFound(_)), "{unknown:?}");
    assert_eq!(order(), [json!("b"), json!("a")], "nothing moved");
}

/// ATM-1107: a remote project leaves a workspace by its ID on the machine, all of a workspace's by none; one the
/// workspace doesn't list is no change, and the machine stays
#[test]
fn a_remote_project_is_removed_from_a_workspace() {
    use crate::commands::workspaces::remove_remote_project;
    let link = atm_there();
    let atm = reaching(&link);
    let app = app_on(&atm);
    add(&app, form("box"), None).unwrap();
    let here = WorkspaceId::default_workspace();
    let picked = |id: &str| PickedProject {
        id: ProjectId::parse(id).unwrap(),
        name: id.into(),
        path: format!("/src/{id}"),
    };
    block_on(add_remote_projects(
        app.state(),
        here.clone(),
        box_id(),
        here.clone(),
        Some(vec![picked("a"), picked("b")]),
    ))
    .unwrap();
    block_on(add_remote_projects(
        app.state(),
        here.clone(),
        box_id(),
        here.clone(),
        None,
    ))
    .unwrap();
    let entries = || {
        let machines = block_on(list_machines(app.state())).unwrap();
        sent(&machines)["uses"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|u| u["entries"].as_array().unwrap().clone())
            .map(|e| e["id"].clone())
            .collect::<Vec<_>>()
    };
    let remove = |project: Option<&str>| {
        block_on(remove_remote_project(
            app.handle().clone(),
            app.state(),
            here.clone(),
            box_id(),
            here.clone(),
            project.map(|id| ProjectId::parse(id).unwrap()),
        ))
    };
    assert_eq!(sent(&remove(Some("a")).unwrap()), json!({"removed": true}));
    assert_eq!(entries(), [json!("b"), Value::Null]);
    assert_eq!(sent(&remove(Some("z")).unwrap()), json!({"removed": false}));
    assert_eq!(
        sent(&remove(None).unwrap()),
        json!({"removed": true}),
        "all of its"
    );
    assert_eq!(entries(), [json!("b")]);
    let machines = block_on(list_machines(app.state())).unwrap();
    assert_eq!(
        sent(&machines)["machines"][0]["id"],
        "box",
        "the machine stays"
    );

    let nowhere = block_on(remove_remote_project(
        app.handle().clone(),
        app.state(),
        WorkspaceId::parse("nowhere").unwrap(),
        box_id(),
        here.clone(),
        None,
    ))
    .unwrap_err();
    assert!(matches!(nowhere, AppError::NotFound(_)), "{nowhere:?}");
}
