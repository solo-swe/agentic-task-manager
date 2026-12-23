//! The machines' calls on a runtime of memory parts: what each keeps in the machines' store and in the workspaces,
//! and that a refusal keeps nothing.

use std::num::NonZeroU16;
use std::sync::Arc;

use atm_common::{
    Error, Instant, MachineHost, MachineId, MachineOs, MachineUser, ProjectId, RemoteEntry,
    RemoteEntryKey, WorkspaceId,
};

use super::{
    ChosenProject, MachineAddition, MachineAddress, MachineRemoval, RemoteChoice, by_id_or_name,
};
use crate::AtmRuntime;
use crate::remote::{
    FakeLinkOpener, FakeMachineLink, LinkState, RemoteReply, RemoteRequest, RemoteWatch,
};
use crate::runtime::MemoryRuntime;
use atm_protocol::{Call, HttpBody, HttpHeaders, HttpStatus, Reply};
use corridor::Error as CorridorError;

fn address(host: &str) -> MachineAddress {
    MachineAddress {
        host: MachineHost::parse(host).unwrap(),
        user: None,
        port: None,
    }
}

fn id(text: &str) -> MachineId {
    MachineId::parse(text).unwrap()
}

fn workspace(text: &str) -> WorkspaceId {
    WorkspaceId::parse(text).unwrap()
}

fn project_id(text: &str) -> ProjectId {
    ProjectId::parse(text).unwrap()
}

fn project(path: &str) -> RemoteEntry {
    RemoteEntry::project(
        WorkspaceId::default_workspace(),
        ProjectId::parse("p1").unwrap(),
        "P1",
        path,
        MemoryRuntime::NOW,
    )
}

fn all_of(server_workspace: &str) -> RemoteEntry {
    RemoteEntry::all(workspace(server_workspace), MemoryRuntime::NOW)
}

/// One runtime for a test: its workspaces in memory are its own, its machines shared with `memory`.
fn runtime(memory: &MemoryRuntime) -> AtmRuntime {
    memory.runtime()
}

fn ids(runtime: &AtmRuntime) -> Vec<String> {
    runtime
        .machines()
        .list()
        .iter()
        .map(|m| m.id().to_string())
        .collect()
}

/// `workspace`'s groups, each machine with how many entries it has.
fn groups(runtime: &AtmRuntime, workspace: &WorkspaceId) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    runtime
        .workspace_store()
        .update(workspace, &mut |record| {
            found = record
                .machine_groups()
                .iter()
                .map(|g| (g.machine().to_string(), g.entries().len()))
                .collect();
            Ok(false)
        })
        .unwrap();
    found
}

#[test]
fn a_machine_is_added_with_an_id_from_its_host_and_what_reaches_it() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    assert_eq!(runtime.machines().list().len(), 0);

    let full = MachineAddress {
        host: MachineHost::parse("build-box.lan").unwrap(),
        user: Some(MachineUser::parse("me").unwrap()),
        port: NonZeroU16::new(2222),
    };
    let added = runtime.machines().keep(&full, Some("Build box")).unwrap();
    assert_eq!(
        (
            added.id().as_str(),
            added.name(),
            added.host().as_str(),
            added.user().map(MachineUser::as_str),
            added.port()
        ),
        (
            "build-box",
            "Build box",
            "build-box.lan",
            Some("me"),
            NonZeroU16::new(2222)
        )
    );
    assert_eq!(added.added_at(), Some(MemoryRuntime::NOW));

    let again = runtime
        .machines()
        .keep(&address("build-box"), None)
        .unwrap();
    assert_eq!(
        (again.id().as_str(), again.name()),
        ("build-box-2", "build-box-2"),
        "a free ID, its name without one"
    );
    assert_eq!(ids(&runtime), ["build-box", "build-box-2"]);
    assert_eq!(runtime.machines().get(&id("build-box")).unwrap(), added);
    assert!(
        memory
            .machine_store()
            .text()
            .contains("machines.0.host = build-box.lan\n"),
        "kept in its store"
    );
}

#[tokio::test]
async fn a_name_that_isnt_one_is_refused_and_nothing_kept() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    let refused = runtime
        .machines()
        .keep(&address("box"), Some("  "))
        .unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
    let refused = runtime
        .machines()
        .add(&address("box"), Some("  "), None, |_| {})
        .await
        .unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
    assert_eq!(runtime.machines().list().len(), 0);
    assert_eq!(memory.machine_store().text(), "");
    assert!(memory.link_opener().opened().is_empty(), "nothing reached");
}

#[test]
fn a_machine_is_renamed_and_an_unknown_one_refused() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    assert_eq!(
        runtime
            .machines()
            .rename(&id("box"), "The box")
            .unwrap()
            .name(),
        "The box"
    );
    assert_eq!(
        runtime.machines().get(&id("box")).unwrap().name(),
        "The box"
    );

    let refused = runtime.machines().rename(&id("box"), "a\nb").unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
    for refused in [
        runtime.machines().rename(&id("gone"), "Gone").unwrap_err(),
        runtime.machines().get(&id("gone")).unwrap_err(),
    ] {
        assert_eq!(
            refused.to_string(),
            Error::NotFound("no machine gone (see `atm machine list`)".into()).to_string()
        );
    }
}

#[test]
fn remote_entries_are_added_to_a_workspace_for_a_machine_it_has() {
    let memory = MemoryRuntime::default().with_workspace("work");
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let default = WorkspaceId::default_workspace();

    assert!(
        runtime
            .machines()
            .add_to_workspace(&default, &id("box"), &project("/a"))
            .unwrap()
    );
    assert!(
        runtime
            .machines()
            .add_to_workspace(&default, &id("box"), &all_of("work"))
            .unwrap()
    );
    assert!(
        !runtime
            .machines()
            .add_to_workspace(&default, &id("box"), &project("/a"))
            .unwrap(),
        "listed already"
    );
    assert_eq!(groups(&runtime, &default), [("box".to_string(), 2)]);
    assert_eq!(groups(&runtime, &workspace("work")).len(), 0);

    let unknown = runtime
        .machines()
        .add_to_workspace(&default, &id("gone"), &project("/a"))
        .unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    let nowhere = runtime
        .machines()
        .add_to_workspace(&workspace("nowhere"), &id("box"), &project("/b"))
        .unwrap_err();
    assert!(matches!(nowhere, Error::NotFound(_)), "{nowhere}");
    let unusable: RemoteEntry = serde_json::from_str("{\"kind\":\"later\"}").unwrap();
    let refused = runtime
        .machines()
        .add_to_workspace(&default, &id("box"), &unusable)
        .unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
    assert_eq!(
        groups(&runtime, &default),
        [("box".to_string(), 2)],
        "nothing kept by a refusal"
    );
}

/// ATM-1107: an entry leaves a workspace by its key in its server workspace, the others staying, and the machine stays
#[test]
fn a_remote_entry_leaves_a_workspace_by_its_key_in_its_server_workspace() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let default = WorkspaceId::default_workspace();
    let entry = |id: &str| {
        RemoteEntry::project(
            WorkspaceId::default_workspace(),
            project_id(id),
            id,
            &format!("/{id}"),
            MemoryRuntime::NOW,
        )
    };
    let machines = runtime.machines();
    for added in [entry("a"), entry("b"), all_of("work"), all_of("default")] {
        machines
            .add_to_workspace(&default, &id("box"), &added)
            .unwrap();
    }
    let a = project_id("a");
    let project_a = RemoteEntryKey::Project(&a);

    let cases: [(&str, &WorkspaceId, RemoteEntryKey<'_>, bool, usize); 5] = [
        (
            "in another server workspace",
            &workspace("work"),
            project_a,
            false,
            4,
        ),
        ("a project by its ID", &default, project_a, true, 3),
        ("gone already", &default, project_a, false, 3),
        (
            "all of one server workspace's",
            &workspace("work"),
            RemoteEntryKey::All,
            true,
            2,
        ),
        (
            "all of a workspace not listed",
            &workspace("home"),
            RemoteEntryKey::All,
            false,
            2,
        ),
    ];
    for (case, server_workspace, key, removed, left) in cases {
        assert_eq!(
            machines
                .remove_from_workspace(&default, &id("box"), server_workspace, key)
                .unwrap(),
            removed,
            "{case}"
        );
        assert_eq!(
            groups(&runtime, &default),
            [("box".to_string(), left)],
            "{case}"
        );
    }
    let unknown = project_id("zz");
    assert!(
        !machines
            .remove_from_workspace(
                &default,
                &id("gone"),
                &default,
                RemoteEntryKey::Project(&unknown)
            )
            .unwrap(),
        "a machine the workspace doesn't list"
    );

    let b = project_id("b");
    machines
        .remove_from_workspace(&default, &id("box"), &default, RemoteEntryKey::Project(&b))
        .unwrap();
    machines
        .remove_from_workspace(&default, &id("box"), &default, RemoteEntryKey::All)
        .unwrap();
    assert!(
        groups(&runtime, &default).is_empty(),
        "the group goes with its last entry"
    );
    assert_eq!(ids(&runtime), ["box"], "the machine stays listed");
    let nowhere = machines
        .remove_from_workspace(&workspace("nowhere"), &id("box"), &default, project_a)
        .unwrap_err();
    assert!(matches!(nowhere, Error::NotFound(_)), "{nowhere}");
}

/// ATM-1092: a remote project moves within its machine's group, and a move the record refuses writes nothing
#[test]
fn a_remote_project_moves_within_its_machine_and_a_refusal_writes_nothing() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let default = WorkspaceId::default_workspace();
    let named = |id: &str| {
        RemoteEntry::project(
            WorkspaceId::default_workspace(),
            ProjectId::parse(id).unwrap(),
            id,
            &format!("/{id}"),
            MemoryRuntime::NOW,
        )
    };
    for entry in [named("a"), named("b")] {
        runtime
            .machines()
            .add_to_workspace(&default, &id("box"), &entry)
            .unwrap();
    }
    let order = || {
        let mut found = Vec::new();
        runtime
            .workspace_store()
            .update(&default, &mut |record| {
                found = record.machine_groups()[0]
                    .entries()
                    .iter()
                    .map(|e| e.id().unwrap().to_string())
                    .collect();
                Ok(false)
            })
            .unwrap();
        found
    };
    let pid = |id: &str| ProjectId::parse(id).unwrap();
    let machines = runtime.machines();
    assert!(
        machines
            .move_in_workspace(&default, &id("box"), &default, &pid("b"), Some(&pid("a")))
            .unwrap()
    );
    assert_eq!(order(), ["b", "a"]);
    assert!(
        !machines
            .move_in_workspace(&default, &id("box"), &default, &pid("a"), None)
            .unwrap(),
        "last already"
    );

    for (what, on, project) in [
        ("an unknown project", "default", "z"),
        ("no such workspace", "nowhere", "a"),
    ] {
        let refused = machines
            .move_in_workspace(&workspace(on), &id("box"), &default, &pid(project), None)
            .unwrap_err();
        assert!(matches!(refused, Error::NotFound(_)), "{what}: {refused}");
        assert_eq!(order(), ["b", "a"], "{what}");
    }
}

#[test]
fn a_machine_removed_leaves_every_workspace_first() {
    let memory = MemoryRuntime::default()
        .with_workspace("home")
        .with_workspace("work");
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    runtime.machines().keep(&address("other"), None).unwrap();
    let (default, work) = (WorkspaceId::default_workspace(), workspace("work"));
    runtime
        .machines()
        .add_to_workspace(&default, &id("box"), &project("/a"))
        .unwrap();
    runtime
        .machines()
        .add_to_workspace(&work, &id("box"), &all_of("default"))
        .unwrap();
    runtime
        .machines()
        .add_to_workspace(&work, &id("other"), &project("/b"))
        .unwrap();

    let removal = runtime.machines().remove(&id("box")).unwrap();
    let MachineRemoval {
        machine,
        workspaces,
    } = removal;
    assert_eq!(machine.id().as_str(), "box");
    assert_eq!(
        workspaces,
        [default.clone(), work.clone()],
        "those that listed it, not home"
    );
    assert_eq!(ids(&runtime), ["other"]);
    assert_eq!(groups(&runtime, &default).len(), 0);
    assert_eq!(groups(&runtime, &work), [("other".to_string(), 1)]);

    let refused = runtime.machines().remove(&id("box")).unwrap_err();
    assert!(matches!(refused, Error::NotFound(_)), "{refused}");
}

/// ATM-1042: the workspaces that list remote projects, each with them named by their machine's name, in the
/// workspaces' order; one listing none left out, and none at all with no machine used
#[test]
fn the_uses_are_each_workspaces_remote_entries_in_order() {
    let memory = MemoryRuntime::default()
        .with_workspace("home")
        .with_workspace("work");
    let runtime = runtime(&memory);
    assert_eq!(runtime.machines().uses(), []);
    runtime
        .machines()
        .keep(&address("box"), Some("Build box"))
        .unwrap();
    runtime
        .machines()
        .add_to_workspace(&workspace("work"), &id("box"), &all_of("default"))
        .unwrap();
    runtime
        .machines()
        .add_to_workspace(
            &WorkspaceId::default_workspace(),
            &id("box"),
            &project("/a"),
        )
        .unwrap();

    let uses = runtime.machines().uses();
    let shown: Vec<_> = uses
        .iter()
        .map(|u| {
            let entries: Vec<_> = u
                .entries
                .iter()
                .map(|e| {
                    (
                        e.machine.to_string(),
                        e.machine_name.clone(),
                        e.all,
                        e.name.clone(),
                    )
                })
                .collect();
            (u.workspace.to_string(), entries)
        })
        .collect();
    let in_order: Vec<_> = runtime
        .workspace_store()
        .workspaces(atm_common::Order::Display)
        .into_iter()
        .map(|w| w.to_string())
        .filter(|w| w != "home")
        .collect();
    assert_eq!(
        shown.iter().map(|(w, _)| w.clone()).collect::<Vec<_>>(),
        in_order,
        "home lists none"
    );
    let of = |w: &str| shown.iter().find(|(id, _)| id == w).unwrap().1.clone();
    assert_eq!(
        of("default"),
        [("box".into(), "Build box".into(), false, Some("P1".into()))]
    );
    assert_eq!(of("work"), [("box".into(), "Build box".into(), true, None)]);
}

/// ATM-1035: a machine's connection is opened on first use and kept for every runtime of the same atm; an unknown
/// machine has none, and one removed has its connection closed
#[test]
fn a_machines_connection_is_opened_on_first_use_kept_and_closed_when_it_goes() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let first = runtime.machines().link(&id("box")).unwrap();
    let again = memory.runtime().machines().link(&id("box")).unwrap();
    assert!(Arc::ptr_eq(&first, &again), "kept for every runtime");
    assert_eq!(memory.link_opener().opened(), [id("box")]);
    let unknown = runtime.machines().link(&id("gone")).err().unwrap();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    assert_eq!(
        memory.link_opener().opened(),
        [id("box")],
        "nothing opened for it"
    );

    runtime.machines().remove(&id("box")).unwrap();
    runtime.machines().keep(&address("box"), None).unwrap();
    runtime.machines().link(&id("box")).unwrap();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box"), id("box")],
        "a new connection for the machine added again"
    );
}

/// ATM-1039: *Retry now* opens a new connection to the machine, the one kept from then on; an unknown machine opens
/// none
#[test]
fn a_retry_opens_a_new_connection_kept_from_then_on() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let first = runtime.machines().link(&id("box")).unwrap();

    runtime.machines().retry(&id("box")).unwrap();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box"), id("box")],
        "a new connection, opened at once"
    );
    runtime.machines().link(&id("box")).unwrap();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box"), id("box")],
        "the new one is kept"
    );
    drop(first);

    let unknown = runtime.machines().retry(&id("gone")).unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    assert_eq!(
        memory.link_opener().opened().len(),
        2,
        "nothing opened for it"
    );
}

fn whoami() -> RemoteRequest {
    RemoteRequest {
        method: "GET".into(),
        path: "__atm/whoami".into(),
        headers: Vec::new(),
        body: Vec::new(),
    }
}

/// ATM-1035: a request goes through the machine's connection and comes back as a browser's answer; one that can't be
/// carried, or for a machine that isn't listed, reaches none
#[tokio::test]
async fn a_request_goes_through_the_machines_connection() {
    let link = Arc::new(FakeMachineLink::answering(|_| {
        Ok(Reply::Http {
            status: HttpStatus::new(403).unwrap(),
            headers: HttpHeaders::new(Vec::new()).unwrap(),
            body: HttpBody::new(b"refused".to_vec()).unwrap(),
        })
    }));
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let reply = runtime
        .machines()
        .request(&id("box"), whoami())
        .await
        .unwrap();
    assert_eq!(
        reply,
        RemoteReply {
            status: 403,
            headers: Vec::new(),
            body: b"refused".to_vec(),
        }
    );
    assert_eq!(link.calls(), [whoami().call().unwrap()]);

    let bad = RemoteRequest {
        method: "TRACE".into(),
        ..whoami()
    };
    let invalid = runtime
        .machines()
        .request(&id("box"), bad)
        .await
        .unwrap_err();
    assert!(matches!(invalid, Error::Invalid(_)), "{invalid}");
    let unknown = runtime
        .machines()
        .request(&id("gone"), whoami())
        .await
        .unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    assert_eq!(link.calls().len(), 1, "neither sent");
    assert_eq!(memory.link_opener().opened(), [id("box")]);
}

/// A connection's failure is the request's, in the words of what the user can do, naming the machine as they do
#[tokio::test]
async fn a_connections_failure_is_the_requests_in_words_naming_the_machine() {
    let link = Arc::new(FakeMachineLink::answering(|_| {
        Err(CorridorError::EndpointUnavailable {
            reason: "no socket".into(),
        })
    }));
    let memory =
        MemoryRuntime::default().reaching(FakeLinkOpener::default().with(&id("box"), link));
    let runtime = runtime(&memory);
    runtime
        .machines()
        .keep(&address("box"), Some("Build box"))
        .unwrap();
    let failed = runtime
        .machines()
        .request(&id("box"), whoami())
        .await
        .unwrap_err();
    let words = LinkState::EndpointUnavailable.words("Build box").unwrap();
    assert_eq!(failed, Error::failed(words));
}

/// ATM-1054: a request lost under a connection that stopped on a changed host key says so, not that it was lost
#[tokio::test]
async fn a_request_lost_under_a_stopped_connection_says_why_it_stopped() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::LinkLost)));
    link.set_state(LinkState::HostKeyChanged);
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime
        .machines()
        .keep(&address("box"), Some("Build box"))
        .unwrap();
    let failed = runtime
        .machines()
        .request(&id("box"), whoami())
        .await
        .unwrap_err();
    let words = LinkState::HostKeyChanged.words("Build box").unwrap();
    assert_eq!(failed, Error::failed(words));
}

/// ATM-1057: a request lost while the connection tries again (a machine restarting, its sshd not listening yet) says
/// the machine isn't answering, not that the link was lost
#[tokio::test]
async fn a_request_lost_while_the_connection_retries_says_the_machine_isnt_answering() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::LinkLost)));
    link.set_state(LinkState::Reconnecting {
        retry_in: 2,
        why: "Connection refused".into(),
    });
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime
        .machines()
        .keep(&address("box"), Some("Build box"))
        .unwrap();
    let failed = runtime
        .machines()
        .request(&id("box"), whoami())
        .await
        .unwrap_err();
    assert_eq!(
        failed,
        Error::failed("Build box isn't answering (Connection refused): try again once it is back")
    );
}

#[tokio::test]
async fn a_machines_connection_state_is_told_and_an_unknown_machine_has_none() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let (sender, mut told) = tokio::sync::mpsc::unbounded_channel();
    let _subscription = runtime
        .machines()
        .watch_link(&id("box"), move |state| sender.send(state).unwrap())
        .unwrap();
    assert_eq!(told.recv().await, Some(LinkState::Connected));
    link.set_state(LinkState::EndpointUnavailable);
    assert_eq!(told.recv().await, Some(LinkState::EndpointUnavailable));
    let unknown = runtime
        .machines()
        .watch_link(&id("gone"), |_| {})
        .unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
}

/// ATM-1092: once connected, the system a machine says it runs is kept on it, and listed with its workspace's remote
/// entries; one that hasn't said keeps what was kept
#[tokio::test]
async fn a_connected_machines_system_is_kept_and_listed() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    link.set_state(LinkState::Connecting);
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().keep(&address("box"), None).unwrap();
    let default = WorkspaceId::default_workspace();
    runtime
        .machines()
        .add_to_workspace(&default, &id("box"), &all_of("default"))
        .unwrap();
    let (sender, mut told) = tokio::sync::mpsc::unbounded_channel();
    let _subscription = runtime
        .machines()
        .watch_link(&id("box"), move |state| sender.send(state).unwrap())
        .unwrap();
    assert_eq!(told.recv().await, Some(LinkState::Connecting));
    assert_eq!(
        runtime.machines().get(&id("box")).unwrap().os(),
        None,
        "not said yet"
    );

    link.set_os(MachineOs::Macos);
    link.set_state(LinkState::Connected);
    assert_eq!(told.recv().await, Some(LinkState::Connected));
    assert_eq!(
        runtime.machines().get(&id("box")).unwrap().os(),
        Some(MachineOs::Macos)
    );
    let uses = runtime.machines().uses();
    assert_eq!(uses[0].entries[0].machine_os, Some(MachineOs::Macos));

    // Away, and back without saying: what was kept stays
    link.set_state(LinkState::Offline);
    assert_eq!(told.recv().await, Some(LinkState::Offline));
    assert_eq!(
        runtime.machines().get(&id("box")).unwrap().os(),
        Some(MachineOs::Macos)
    );
    // Back, saying the same: kept as it is
    link.set_state(LinkState::Connected);
    assert_eq!(told.recv().await, Some(LinkState::Connected));
    assert_eq!(
        runtime.machines().get(&id("box")).unwrap().os(),
        Some(MachineOs::Macos)
    );
}

/// ATM-1048: a subscription to a machine's project goes through its connection, as the protocol's, and each update
/// (a change, a resubscription after a reconnect) is told; dropped, it ends there; one the machine ends tells nothing
/// more
#[tokio::test]
async fn a_machines_project_is_watched_through_its_connection_until_dropped() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let runtime = runtime(&reaching(&link));
    runtime.machines().keep(&address("box"), None).unwrap();
    let (sender, mut told) = tokio::sync::mpsc::unbounded_channel();
    let watch = RemoteWatch::Project(workspace("default"), project_id("atm"));
    let subscription = runtime
        .machines()
        .subscribe(
            &id("box"),
            &watch,
            Arc::new(move || sender.send(()).unwrap()),
        )
        .unwrap();
    assert_eq!(link.subscriptions(), [watch.subscription().unwrap()]);
    link.tell_change();
    link.tell_resubscribed();
    assert_eq!(told.recv().await, Some(()));
    assert_eq!(told.recv().await, Some(()));
    drop(subscription);
    tokio::task::yield_now().await;
    assert_eq!(link.subscriptions(), [], "dropped: ended there");

    let (sender, mut told) = tokio::sync::mpsc::unbounded_channel();
    let _ended = runtime
        .machines()
        .subscribe(
            &id("box"),
            &watch,
            Arc::new(move || sender.send(()).unwrap()),
        )
        .unwrap();
    link.end_subscriptions();
    assert_eq!(told.recv().await, None, "ended: its callback dropped");
}

/// ATM-1048: an unknown machine, or a connection that can't open a subscription, is refused and nothing watched
#[tokio::test]
async fn a_subscription_is_refused_for_an_unknown_machine_or_a_closed_connection() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let runtime = runtime(&reaching(&link));
    let watch = RemoteWatch::Workspace(workspace("default"));
    let unknown = runtime
        .machines()
        .subscribe(&id("box"), &watch, Arc::new(|| {}))
        .unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    runtime.machines().keep(&address("box"), None).unwrap();
    link.close();
    let closed = runtime
        .machines()
        .subscribe(&id("box"), &watch, Arc::new(|| {}))
        .unwrap_err();
    assert!(matches!(closed, Error::Failed { .. }), "{closed}");
    assert_eq!(link.subscriptions(), []);
}

/// ATM-1037: the dialog's suggestions are `~/.ssh/config`'s aliases in the home folder, but a machine's own host; none
/// without a home folder or that file, or with one that isn't text
#[test]
fn suggestions_are_the_ssh_configs_aliases_not_yet_machines() {
    use crate::machines::suggestions::{MachineSuggestion, SuggestionSource};
    use atm_common::{FakeEnvironment, PathText, test_dir::TestDir};
    let home = TestDir::new();
    let environment = FakeEnvironment::of(&[("HOME", &home.path().shown())]);
    let memory = MemoryRuntime::default().in_environment(environment);
    let at_home = runtime(&memory);
    assert_eq!(at_home.machines().suggestions(), [], "no file");
    home.with_file(".ssh/config", "Host box.lan\nHost gpu-vm *.lan\n");
    at_home.machines().keep(&address("box.lan"), None).unwrap();
    assert_eq!(
        at_home.machines().suggestions(),
        [MachineSuggestion {
            host: "gpu-vm".into(),
            source: SuggestionSource::SshConfig,
        }]
    );
    home.with_file(".ssh/config", [0xff_u8, 0xfe, 0x00].as_slice());
    assert_eq!(at_home.machines().suggestions(), [], "not text");
    let homeless = MemoryRuntime::default().in_environment(FakeEnvironment::of(&[]));
    assert_eq!(runtime(&homeless).machines().suggestions(), [], "no home");
}

#[test]
fn machines_a_newer_atm_kept_are_listed_and_kept() {
    let newer = "machines.0 = phone\nmachines.0.host = phone\nmachines.0.route = direct\n\
                 machines.0.added_at = 2026-12-01T00:00:00Z\n";
    let memory = MemoryRuntime::default().with_machines_text(newer);
    let runtime = runtime(&memory);
    let listed = runtime.machines().list();
    assert_eq!(
        (listed[0].id().as_str(), listed[0].route()),
        ("phone", None)
    );
    assert_eq!(listed[0].added_at(), Instant::parse("2026-12-01T00:00:00Z"));
    runtime.machines().rename(&id("phone"), "Phone").unwrap();
    assert!(
        memory
            .machine_store()
            .text()
            .contains("machines.0.route = direct\n")
    );
}

/// A reply of `status` with `body`
fn reply(status: u16, body: &str) -> Reply {
    Reply::Http {
        status: HttpStatus::new(status).unwrap(),
        headers: HttpHeaders::new(Vec::new()).unwrap(),
        body: HttpBody::new(body.as_bytes().to_vec()).unwrap(),
    }
}

/// A machine's `atm service` answering whoami as atm 0.50.0
fn atm_there() -> Arc<FakeMachineLink> {
    Arc::new(FakeMachineLink::answering(|_| {
        Ok(reply(
            200,
            r#"{"atm": true, "version": "0.50.0", "pid": 7}"#,
        ))
    }))
}

/// A runtime whose machine `box` is reached through `link`
fn reaching(link: &Arc<FakeMachineLink>) -> MemoryRuntime {
    MemoryRuntime::default().reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(link)))
}

/// ATM-1036: a machine is added once atm answers whoami there: kept with what reaches it, its version said, its
/// connection's states told meanwhile, and kept open for its later requests
#[tokio::test]
async fn a_machine_is_added_once_atm_answers_there() {
    let link = atm_there();
    let memory = reaching(&link);
    let runtime = runtime(&memory);
    let (sender, mut told) = tokio::sync::mpsc::unbounded_channel();
    let added = runtime
        .machines()
        .add(&address("box"), Some("Build box"), None, move |state| {
            let _ = sender.send(state);
        })
        .await
        .unwrap();
    let kept = runtime.machines().get(&id("box")).unwrap();
    assert_eq!(kept.name(), "Build box");
    assert_eq!(
        added,
        MachineAddition::Added {
            machine: Box::new(kept),
            version: "0.50.0".into()
        }
    );
    assert_eq!(told.recv().await, Some(LinkState::Connected));
    assert_eq!(link.calls(), [whoami().call().unwrap()]);
    runtime
        .machines()
        .request(&id("box"), whoami())
        .await
        .unwrap();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box")],
        "the same connection"
    );
}

/// ATM-1036: what keeps a machine from being added keeps nothing, and closes the connection it opened: no atm
/// answering there (another server, an error), the connection failing, a machine this atm can't reach
#[tokio::test]
async fn a_machine_that_doesnt_answer_as_atm_is_refused_and_nothing_kept() {
    let cases: [(&str, Reply); 3] = [
        ("not found", reply(404, "")),
        ("another server", reply(200, r#"{"atm": false}"#)),
        ("not JSON", reply(200, "<html>")),
    ];
    for (case, answer) in cases {
        let link = Arc::new(FakeMachineLink::answering(move |_| Ok(answer.clone())));
        let memory = reaching(&link);
        let runtime = runtime(&memory);
        let refused = runtime
            .machines()
            .add(&address("box"), None, None, |_| {})
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("box answered, but not as atm"),
            "{case}: {refused}"
        );
        assert_eq!(runtime.machines().list().len(), 0, "{case}");
        assert_eq!(memory.machine_store().text(), "", "{case}");
        runtime
            .machines()
            .add(&address("box"), None, None, |_| {})
            .await
            .unwrap_err();
        assert_eq!(
            memory.link_opener().opened(),
            [id("box"), id("box")],
            "{case}: its connection closed, a new one for the next try"
        );
    }

    let failing = Arc::new(FakeMachineLink::answering(|_| {
        Err(CorridorError::EndpointUnavailable {
            reason: "no socket".into(),
        })
    }));
    let memory = reaching(&failing);
    let failed_on = runtime(&memory);
    let failed = failed_on
        .machines()
        .add(&address("box"), Some("Build box"), None, |_| {})
        .await
        .unwrap_err();
    let words = LinkState::EndpointUnavailable.words("Build box").unwrap();
    assert_eq!(failed, Error::failed(words));
    assert_eq!(failed_on.machines().list().len(), 0);

    let memory = MemoryRuntime::default();
    let unreached = runtime(&memory);
    let unreachable = unreached
        .machines()
        .add(&address("box"), None, None, |_| {})
        .await
        .unwrap_err();
    assert!(
        unreachable.to_string().contains("can't be reached"),
        "{unreachable}"
    );
    assert_eq!(unreached.machines().list().len(), 0);
}

/// ATM-1060: a first connection lost as it opens says the step ssh failed at, from the state it went on to, never
/// *the link to the remote was lost*; nothing is kept and its connection is closed
#[tokio::test]
async fn a_machine_whose_connection_cant_be_opened_says_which_step_failed() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::LinkLost)));
    link.set_state(LinkState::Reconnecting {
        retry_in: 0,
        why: "ssh: Could not resolve hostname box: Name or service not known".into(),
    });
    let memory = reaching(&link);
    let runtime = runtime(&memory);
    let failed = runtime
        .machines()
        .add(&address("box"), Some("Build box"), None, |_| {})
        .await
        .unwrap_err();
    assert_eq!(
        failed,
        Error::failed(
            "Build box wasn't found (ssh: Could not resolve hostname box: Name or service not known): check its \
             name, or the Host entry for it in ~/.ssh/config"
        )
    );
    assert_eq!(runtime.machines().list().len(), 0);
    runtime
        .machines()
        .add(&address("box"), None, None, |_| {})
        .await
        .unwrap_err();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box"), id("box")],
        "its connection closed, a new one for the next try"
    );
}

/// ATM-1036: a machine kept under the ID an adding one would have, while that one waits for atm to answer, keeps it:
/// the one added takes the next free ID, and the connection it opened isn't left as the other one's
#[tokio::test]
async fn a_machine_kept_meanwhile_under_its_id_keeps_it_and_its_connection_is_its_own() {
    let meanwhile: Arc<std::sync::OnceLock<AtmRuntime>> = Arc::default();
    let other = Arc::clone(&meanwhile);
    let link = Arc::new(FakeMachineLink::answering(move |_| {
        let runtime = other.get().expect("the runtime");
        runtime
            .machines()
            .keep(&address("box"), Some("Other"))
            .unwrap();
        Ok(reply(200, r#"{"atm": true}"#))
    }));
    let memory = reaching(&link);
    let _ = meanwhile.set(runtime(&memory));
    let runtime = runtime(&memory);
    let added = runtime
        .machines()
        .add(&address("box"), None, None, |_| {})
        .await
        .unwrap();
    let MachineAddition::Added { machine, version } = added else {
        panic!("added: {added:?}");
    };
    assert_eq!((machine.id().as_str(), version.as_str()), ("box-2", ""));
    assert_eq!(ids(&runtime), ["box", "box-2"]);
    runtime.machines().link(&id("box")).unwrap();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box"), id("box")],
        "the other machine's connection is opened for it"
    );
}

/// ATM-1036: a host key not seen before stops the adding with its fingerprint, keeping nothing; adding again trusting
/// another fingerprint is refused, trusting that one trusts it on the same connection and adds the machine
#[tokio::test]
async fn an_unknown_host_key_is_confirmed_before_the_machine_is_added() {
    let link = atm_there();
    let fingerprint = "SHA256:abc";
    link.set_state(LinkState::HostKeyUnknown {
        fingerprint: fingerprint.into(),
    });
    let memory = reaching(&link);
    let runtime = runtime(&memory);
    let machines = runtime.machines();
    let stopped = machines
        .add(&address("box"), None, None, |_| {})
        .await
        .unwrap();
    assert_eq!(
        stopped,
        MachineAddition::HostKeyUnknown {
            fingerprint: fingerprint.into()
        }
    );
    assert_eq!(machines.list().len(), 0, "nothing kept");

    let other = machines
        .add(&address("box"), None, Some("SHA256:other"), |_| {})
        .await
        .unwrap_err();
    assert!(matches!(other, Error::Invalid(_)), "{other}");
    assert_eq!(link.trusted(), Vec::<String>::new(), "nothing trusted");
    assert_eq!(machines.list().len(), 0);

    let added = machines
        .add(&address("box"), None, Some(fingerprint), |_| {})
        .await
        .unwrap();
    assert!(matches!(added, MachineAddition::Added { .. }), "{added:?}");
    assert_eq!(link.trusted(), [fingerprint]);
    assert_eq!(ids(&runtime), ["box"]);
    assert_eq!(
        memory.link_opener().opened(),
        [id("box")],
        "the connection that stopped on the key"
    );
}

/// A connection answering each read by its path, as `atm service` there would
fn answering_by_path(
    answers: &'static [(&'static str, u16, &'static str)],
) -> Arc<FakeMachineLink> {
    Arc::new(FakeMachineLink::answering(move |call| {
        let Call::Http { path, .. } = call;
        let (_, status, body) = answers
            .iter()
            .find(|(p, _, _)| *p == path.as_str())
            .expect("a path the test answers");
        Ok(reply(*status, body))
    }))
}

/// ATM-1036: a machine's catalog is its workspaces, each with its projects, in its order; those the workspace here
/// lists marked (by their folder, or all of their workspace's); what isn't a workspace or a project left out
#[tokio::test]
async fn a_machines_catalog_is_its_workspaces_and_their_projects_marked_when_listed_here() {
    let link = answering_by_path(&[
        (
            "api/v2/workspaces",
            200,
            r#"{"workspaces": [{"id": "default"}, {"id": "work", "name": "Work"}, {"id": "not one!"}]}"#,
        ),
        (
            "api/v2/workspaces/default/projects",
            200,
            r#"{"projects": [
                {"id": "p1", "name": "One", "path": "/src/one", "missing": false, "summary": {"key": "ONE"}},
                {"id": "p2", "path": "/src/two", "missing": true, "summary": null},
                {"id": "p3", "name": "No folder"}
            ]}"#,
        ),
        (
            "api/v2/workspaces/work/projects",
            200,
            r#"{"projects": [{"id": "w1", "name": "W", "path": "/w"}]}"#,
        ),
    ]);
    let memory = reaching(&link);
    let runtime = runtime(&memory);
    let machines = runtime.machines();
    machines.keep(&address("box"), None).unwrap();
    let here = WorkspaceId::default_workspace();
    machines
        .add_to_workspace(&here, &id("box"), &project("/src/one"))
        .unwrap();
    machines
        .add_to_workspace(&here, &id("box"), &all_of("work"))
        .unwrap();
    let catalog = machines.catalog(&id("box"), &here).await.unwrap();
    assert_eq!(
        serde_json::to_value(&catalog).unwrap(),
        serde_json::json!([
            {"id": "default", "name": null, "all_listed": false, "projects": [
                {"id": "p1", "name": "One", "key": "ONE", "path": "/src/one", "missing": false, "listed": true},
                {"id": "p2", "name": "p2", "key": null, "path": "/src/two", "missing": true, "listed": false},
            ]},
            {"id": "work", "name": "Work", "all_listed": true, "projects": [
                {"id": "w1", "name": "W", "key": null, "path": "/w", "missing": false, "listed": true},
            ]},
        ])
    );
    assert_eq!(link.calls().len(), 3);
}

/// ATM-1036: a catalog for a machine or a workspace here that isn't there reaches no machine; a read the machine
/// answers with an error is a failure naming it
#[tokio::test]
async fn a_catalog_is_refused_for_what_isnt_there_and_fails_on_an_error_answer() {
    let link = answering_by_path(&[("api/v2/workspaces", 503, "busy")]);
    let memory = reaching(&link);
    let runtime = runtime(&memory);
    let machines = runtime.machines();
    machines.keep(&address("box"), Some("Build box")).unwrap();
    let here = WorkspaceId::default_workspace();
    let unknown = machines.catalog(&id("gone"), &here).await.unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    let no_workspace = machines
        .catalog(&id("box"), &workspace("nowhere"))
        .await
        .unwrap_err();
    assert!(matches!(no_workspace, Error::NotFound(_)), "{no_workspace}");
    assert!(link.calls().is_empty(), "neither reached the machine");
    let failed = machines.catalog(&id("box"), &here).await.unwrap_err();
    assert_eq!(
        failed,
        Error::failed("Build box answered 503 to api/v2/workspaces")
    );
}

fn chosen(id: &str, name: &str, path: &str) -> ChosenProject {
    ChosenProject {
        id: ProjectId::parse(id).unwrap(),
        name: name.into(),
        path: path.into(),
    }
}

/// ATM-1036: chosen projects, or all of a machine's workspace, are added to a workspace here as one change, those it
/// lists already counted out; nothing chosen, a project without a folder, or a machine that isn't there writes nothing
#[test]
fn chosen_projects_are_added_to_a_workspace_here_and_a_refusal_writes_nothing() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    let machines = runtime.machines();
    machines.keep(&address("box"), None).unwrap();
    let here = WorkspaceId::default_workspace();
    let theirs = workspace("work");
    let two = RemoteChoice::Projects(vec![chosen("p1", "One", "/one"), chosen("p2", "", "/two")]);
    assert_eq!(
        machines.add_projects(&here, &id("box"), &theirs, &two),
        Ok(2)
    );
    assert_eq!(
        machines.add_projects(&here, &id("box"), &theirs, &two),
        Ok(0),
        "listed already"
    );
    assert_eq!(
        machines.add_projects(&here, &id("box"), &theirs, &RemoteChoice::All),
        Ok(1)
    );
    let groups = runtime.workspace_store().machine_groups(&here);
    let listed: Vec<_> = groups[0]
        .entries()
        .iter()
        .map(|e| {
            (
                e.workspace().to_string(),
                e.name().map(str::to_string),
                e.kind().is_some(),
            )
        })
        .collect();
    assert_eq!(
        listed,
        [
            ("work".into(), Some("One".into()), true),
            ("work".into(), Some("p2".into()), true),
            ("work".into(), None, true),
        ],
        "a project without a name is called by its ID"
    );

    let before = groups;
    for (case, choice) in [
        ("nothing chosen", RemoteChoice::Projects(Vec::new())),
        (
            "no folder",
            RemoteChoice::Projects(vec![
                chosen("p9", "Nine", "/nine"),
                chosen("p3", "Three", ""),
            ]),
        ),
    ] {
        let refused = machines
            .add_projects(&here, &id("box"), &theirs, &choice)
            .unwrap_err();
        assert!(matches!(refused, Error::Invalid(_)), "{case}: {refused}");
        assert_eq!(
            runtime.workspace_store().machine_groups(&here),
            before,
            "{case}"
        );
    }
    let unknown = machines
        .add_projects(&here, &id("gone"), &theirs, &RemoteChoice::All)
        .unwrap_err();
    assert!(matches!(unknown, Error::NotFound(_)), "{unknown}");
    let nowhere = machines
        .add_projects(
            &workspace("nowhere"),
            &id("box"),
            &theirs,
            &RemoteChoice::All,
        )
        .unwrap_err();
    assert!(matches!(nowhere, Error::NotFound(_)), "{nowhere}");
    assert_eq!(runtime.workspace_store().machine_groups(&here), before);
}

// ATM-1056: what the user names is an ID, else a name that is one item's, case aside
#[test]
fn an_item_is_named_by_its_id_else_by_a_name_only_it_has() {
    let items = [
        ("box", Some("Build box")),
        ("box2", Some("Twin")),
        ("box3", Some("twin")),
        ("lab", None),
        ("Twin", Some("Other")),
    ];
    let pick = |given: &str| {
        by_id_or_name(&items, given, |i| i.0, |i| i.1, "machines").map(|found| found.map(|i| i.0))
    };
    // (given, found)
    for (given, found) in [
        ("box", Some("box")),
        ("Build box", Some("box")),
        ("BUILD BOX", Some("box")),
        ("lab", Some("lab")),
        ("Twin", Some("Twin")),
        ("Other", Some("Twin")),
        ("nothing", None),
        ("", None),
    ] {
        assert_eq!(pick(given).unwrap(), found, "{given}");
    }
    let several = pick("twin").unwrap_err();
    assert_eq!(
        several,
        Error::Invalid("twin is the name of 2 machines: box2, box3; name one by its ID".into())
    );
    assert_eq!(
        by_id_or_name(
            &[] as &[(&str, Option<&str>)],
            "x",
            |i| i.0,
            |i| i.1,
            "machines"
        )
        .unwrap(),
        None
    );
}

#[test]
fn a_machine_is_named_by_its_id_or_its_name() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    runtime
        .machines()
        .keep(&address("box"), Some("Build box"))
        .unwrap();
    runtime.machines().keep(&address("lab"), None).unwrap();
    assert_eq!(runtime.machines().named("box").unwrap(), id("box"));
    assert_eq!(runtime.machines().named("build box").unwrap(), id("box"));
    assert_eq!(runtime.machines().named("lab").unwrap(), id("lab"));
    let none = runtime.machines().named("home").unwrap_err();
    assert_eq!(
        none,
        Error::NotFound("no machine home (see `atm machine list`)".into())
    );
    // A name two machines have names neither
    runtime
        .machines()
        .keep(&address("other"), Some("Build box"))
        .unwrap();
    let both = runtime.machines().named("build box").unwrap_err();
    assert!(matches!(both, Error::Invalid(_)), "{both}");
}
