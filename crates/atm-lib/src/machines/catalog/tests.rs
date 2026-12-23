//! What a machine's answers are read as, from each class of answer: as expected, partly malformed, not an answer at
//! all. The calls that read them are `machines`'s tests.

use atm_common::{Instant, MachineGroup, MachineId, ProjectId, RemoteEntry, WorkspaceId};
use serde_json::json;

use super::{all_listed, atm_version, projects_of, workspaces_of};
use crate::remote::RemoteReply;

fn reply(status: u16, body: &str) -> RemoteReply {
    RemoteReply {
        status,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
    }
}

#[test]
fn whoami_is_atms_answer_only_from_a_200_saying_atm() {
    for (status, body, version) in [
        (200, r#"{"atm": true, "version": "0.50.0"}"#, Some("0.50.0")),
        (200, r#"{"atm": true}"#, Some("")),
        (200, r#"{"atm": true, "version": 7}"#, Some("")),
        (200, r#"{"atm": "yes"}"#, None),
        (200, r#"{"version": "0.50.0"}"#, None),
        (200, "[]", None),
        (200, "not JSON", None),
        (304, r#"{"atm": true}"#, None),
        (500, r#"{"atm": true}"#, None),
    ] {
        assert_eq!(
            atm_version(&reply(status, body)).as_deref(),
            version,
            "{status} {body}"
        );
    }
}

#[test]
fn a_machines_workspaces_are_those_with_an_id_in_its_order() {
    let body = json!({"workspaces": [
        {"id": "work", "name": "Work"},
        {"id": "default", "name": ""},
        {"id": "Not one!"},
        {"name": "no id"},
        "odd",
    ]})
    .to_string();
    let read: Vec<_> = workspaces_of(body.as_bytes())
        .into_iter()
        .map(|(id, name)| (id.to_string(), name))
        .collect();
    assert_eq!(
        read,
        [
            ("work".into(), Some("Work".into())),
            ("default".into(), None)
        ]
    );
    for nothing in ["", "not JSON", "[]", r#"{"workspaces": "odd"}"#] {
        assert!(workspaces_of(nothing.as_bytes()).is_empty(), "{nothing}");
    }
}

fn machine(id: &str) -> MachineId {
    MachineId::parse(id).unwrap()
}

fn workspace(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn at() -> Instant {
    Instant::from_unix_seconds(1_777_622_400)
}

/// `box` listing the project at `/one` of its `default` and all of its `work`; `other` listing `/two` of `default`
fn groups() -> Vec<MachineGroup> {
    let one = RemoteEntry::project(
        WorkspaceId::default_workspace(),
        ProjectId::parse("p1").unwrap(),
        "One",
        "/one",
        at(),
    );
    let mut on_box = MachineGroup::new(machine("box"), one);
    on_box.add(RemoteEntry::all(workspace("work"), at()));
    let two = RemoteEntry::project(
        WorkspaceId::default_workspace(),
        ProjectId::parse("p2").unwrap(),
        "Two",
        "/two",
        at(),
    );
    vec![on_box, MachineGroup::new(machine("other"), two)]
}

#[test]
fn a_project_is_listed_here_by_its_folder_on_that_machine_in_that_workspace() {
    let body = json!({"projects": [
        {"id": "p1", "name": "One", "path": "/one"},
        {"id": "p2", "name": "Two", "path": "/two"},
    ]})
    .to_string();
    let listed = |machine_id: &str, theirs: &WorkspaceId| -> Vec<bool> {
        projects_of(body.as_bytes(), &groups(), &machine(machine_id), theirs)
            .iter()
            .map(|p| p.listed)
            .collect()
    };
    let default = WorkspaceId::default_workspace();
    assert_eq!(listed("box", &default), [true, false]);
    assert_eq!(
        listed("other", &default),
        [false, true],
        "by its own machine"
    );
    assert_eq!(
        listed("box", &workspace("work")),
        [true, true],
        "all of work"
    );
    assert_eq!(
        listed("box", &workspace("lab")),
        [false, false],
        "another workspace there"
    );
    assert_eq!(listed("none", &default), [false, false]);
    assert!(all_listed(&groups(), &machine("box"), &workspace("work")));
    assert!(!all_listed(&groups(), &machine("box"), &default));
    assert!(!all_listed(&[], &machine("box"), &workspace("work")));
}

#[test]
fn a_project_needs_an_id_and_a_folder_and_its_name_is_its_id_without_one() {
    let body = json!({"projects": [
        {"id": "p1", "name": "", "path": "/one", "missing": "yes", "summary": {"key": ""}},
        {"id": "p2", "path": "/two", "missing": true, "summary": {"key": "TWO"}},
        {"id": "p3", "name": "No folder"},
        {"id": "p4", "path": ""},
        {"id": "", "path": "/no-id"},
        {"path": "/none"},
        null,
        {"id": 5, "path": "/five"},
        {"id": "p6", "path": "/six", "name": 3, "missing": 1, "summary": "odd"},
        {"id": "p7", "path": ["/seven"]},
    ]})
    .to_string();
    let read = projects_of(
        body.as_bytes(),
        &[],
        &machine("box"),
        &WorkspaceId::default_workspace(),
    );
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        json!([
            {"id": "p1", "name": "p1", "key": null, "path": "/one", "missing": false, "listed": false},
            {"id": "p2", "name": "p2", "key": "TWO", "path": "/two", "missing": true, "listed": false},
            {"id": "p6", "name": "p6", "key": null, "path": "/six", "missing": false, "listed": false},
        ])
    );
    for nothing in ["", "not JSON", r#"{"projects": {}}"#, "\"odd\"", "5"] {
        assert!(
            projects_of(
                nothing.as_bytes(),
                &[],
                &machine("box"),
                &WorkspaceId::default_workspace()
            )
            .is_empty(),
            "{nothing}"
        );
    }
}
