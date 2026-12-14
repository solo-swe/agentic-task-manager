//! The machines' calls on a runtime of memory parts: what each keeps in the machines' store and in the workspaces,
//! and that a refusal keeps nothing.

use std::num::NonZeroU16;
use std::sync::Arc;

use atm_common::{
    Error, Instant, MachineHost, MachineId, MachineUser, ProjectId, RemoteEntry, RemoteEntryKind,
    WorkspaceId,
};

use super::{MachineAddress, MachineRemoval};
use crate::AtmRuntime;
use crate::remote::{FakeLinkOpener, FakeMachineLink, LinkState, RemoteReply, RemoteRequest};
use crate::runtime::MemoryRuntime;
use atm_protocol::{HttpBody, HttpHeaders, HttpStatus, Reply};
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
    let added = runtime.machines().add(&full, Some("Build box")).unwrap();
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

    let again = runtime.machines().add(&address("build-box"), None).unwrap();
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
            .contains("\"host\": \"build-box.lan\""),
        "kept in its store"
    );
}

#[test]
fn a_name_that_isnt_one_is_refused_and_nothing_kept() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    let refused = runtime
        .machines()
        .add(&address("box"), Some("  "))
        .unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
    assert_eq!(runtime.machines().list().len(), 0);
    assert_eq!(memory.machine_store().text(), "");
}

#[test]
fn a_machine_is_renamed_and_an_unknown_one_refused() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    runtime.machines().add(&address("box"), None).unwrap();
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
    runtime.machines().add(&address("box"), None).unwrap();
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

#[test]
fn a_remote_entry_leaves_a_workspace_by_its_server_workspace_and_kind() {
    let memory = MemoryRuntime::default();
    let runtime = runtime(&memory);
    runtime.machines().add(&address("box"), None).unwrap();
    let default = WorkspaceId::default_workspace();
    runtime
        .machines()
        .add_to_workspace(&default, &id("box"), &project("/a"))
        .unwrap();
    runtime
        .machines()
        .add_to_workspace(&default, &id("box"), &all_of("work"))
        .unwrap();

    let machines = runtime.machines();
    let path_a = RemoteEntryKind::Project { path: "/a" };
    assert!(
        !machines
            .remove_from_workspace(&default, &id("box"), &workspace("work"), path_a)
            .unwrap(),
        "another server workspace"
    );
    assert!(
        machines
            .remove_from_workspace(&default, &id("box"), &default, path_a)
            .unwrap()
    );
    assert!(
        !machines
            .remove_from_workspace(&default, &id("box"), &default, path_a)
            .unwrap(),
        "gone already"
    );
    assert!(
        machines
            .remove_from_workspace(
                &default,
                &id("box"),
                &workspace("work"),
                RemoteEntryKind::All
            )
            .unwrap()
    );
    assert!(
        groups(&runtime, &default).is_empty(),
        "the group goes with its last entry"
    );
    let nowhere = machines
        .remove_from_workspace(&workspace("nowhere"), &id("box"), &default, path_a)
        .unwrap_err();
    assert!(matches!(nowhere, Error::NotFound(_)), "{nowhere}");
}

#[test]
fn a_machine_removed_leaves_every_workspace_first() {
    let memory = MemoryRuntime::default()
        .with_workspace("home")
        .with_workspace("work");
    let runtime = runtime(&memory);
    runtime.machines().add(&address("box"), None).unwrap();
    runtime.machines().add(&address("other"), None).unwrap();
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

/// ATM-1035: a machine's connection is opened on first use and kept for every runtime of the same atm; an unknown
/// machine has none, and one removed has its connection closed
#[test]
fn a_machines_connection_is_opened_on_first_use_kept_and_closed_when_it_goes() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().add(&address("box"), None).unwrap();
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
    runtime.machines().add(&address("box"), None).unwrap();
    runtime.machines().link(&id("box")).unwrap();
    assert_eq!(
        memory.link_opener().opened(),
        [id("box"), id("box")],
        "a new connection for the machine added again"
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
    runtime.machines().add(&address("box"), None).unwrap();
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
        .add(&address("box"), Some("Build box"))
        .unwrap();
    let failed = runtime
        .machines()
        .request(&id("box"), whoami())
        .await
        .unwrap_err();
    let words = LinkState::EndpointUnavailable.words("Build box").unwrap();
    assert_eq!(failed, Error::failed(words));
}

#[tokio::test]
async fn a_machines_connection_state_is_told_and_an_unknown_machine_has_none() {
    let link = Arc::new(FakeMachineLink::answering(|_| Err(CorridorError::Canceled)));
    let memory = MemoryRuntime::default()
        .reaching(FakeLinkOpener::default().with(&id("box"), Arc::clone(&link)));
    let runtime = runtime(&memory);
    runtime.machines().add(&address("box"), None).unwrap();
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

#[test]
fn machines_a_newer_atm_kept_are_listed_and_kept() {
    let newer = r#"{"version":1,"machines":[{"id":"phone","host":"phone","route":"direct","added_at":"2026-12-01T00:00:00Z"}]}"#;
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
            .contains("\"route\": \"direct\"")
    );
}
