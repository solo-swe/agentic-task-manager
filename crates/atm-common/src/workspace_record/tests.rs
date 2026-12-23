//! A workspace's file is config: it is written back as it was read, its projects added and taken in order, its remote
//! projects grouped by machine, and its look given only where it is set and usable.

use super::{LookField, WorkspaceListing, WorkspaceLook, WorkspaceRecord};
use crate::{
    ConfigValues, Instant, MachineGroup, MachineId, ProjectEntry, ProjectId, RemoteEntry,
    WorkspaceId,
};

const AT: &str = "2026-12-09T10:00:00Z";

fn at() -> Instant {
    Instant::parse(AT).unwrap()
}

fn config(pairs: &[(&str, &str)]) -> ConfigValues {
    ConfigValues::of(pairs).unwrap()
}

fn record(pairs: &[(&str, &str)]) -> WorkspaceRecord {
    WorkspaceRecord::from_config(&config(pairs))
}

/// What a reader that never writes sees of the file's `pairs`.
fn listing(pairs: &[(&str, &str)]) -> WorkspaceListing {
    WorkspaceListing::from_config(&config(pairs))
}

fn project_id(id: &str) -> ProjectId {
    ProjectId::parse(id).unwrap()
}

fn entry(id: &str) -> ProjectEntry {
    ProjectEntry::new(&project_id(id), id, &format!("/work/{id}"), at())
}

fn ids_of(entries: &[ProjectEntry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(ProjectEntry::id)
        .map(ProjectId::as_str)
        .collect()
}

fn ids(record: &WorkspaceRecord) -> Vec<&str> {
    ids_of(record.projects())
}

#[test]
fn an_empty_workspace_has_no_keys() {
    let empty = WorkspaceRecord::empty();
    assert!(empty.to_config().is_empty());
    assert_eq!(empty, WorkspaceRecord::default());
    assert_eq!(WorkspaceRecord::from_config(&empty.to_config()), empty);
    assert!(empty.look().is_empty());
}

#[test]
fn a_record_read_and_written_again_is_unchanged_with_what_atm_doesnt_know() {
    let stored = config(&[
        ("workspace.name", "Work"),
        ("workspace.projects.0", "b"),
        ("workspace.projects.0.path", "/work/b"),
        ("workspace.projects.0.pinned", "true"),
        ("workspace.projects.1", "a"),
        ("workspace.projects.1.path", "/work/a"),
        ("workspace.extra", "1"),
        ("later.key", "kept"),
    ]);
    let read = WorkspaceRecord::from_config(&stored);
    assert_eq!(read.to_config(), stored);
    assert_eq!(ids(&read), ["b", "a"]);
}

/// An entry without a folder is no project: left out, and gone when the list is written
#[test]
fn an_entry_without_a_folder_is_no_project() {
    let read = record(&[
        ("workspace.projects.0", "a"),
        ("workspace.projects.1", "b"),
        ("workspace.projects.1.path", "/work/b"),
    ]);
    assert_eq!(ids(&read), ["b"]);
    assert_eq!(
        read.to_config(),
        config(&[
            ("workspace.projects.0", "b"),
            ("workspace.projects.0.path", "/work/b")
        ])
    );
}

/// A look key set is written in its place, and one unset is gone
#[test]
fn a_look_key_is_set_and_unset() {
    let mut read = record(&[("workspace.icon", "x"), ("workspace.color", "blue")]);
    read.set_look(LookField::Name, "Work");
    read.unset_look(LookField::Icon);
    assert_eq!(
        read.to_config(),
        config(&[("workspace.color", "blue"), ("workspace.name", "Work")])
    );
}

#[test]
fn a_reader_that_never_writes_sees_the_entries_with_a_folder() {
    let listed = listing(&[
        ("workspace.projects.0", "a"),
        ("workspace.projects.0.path", "/work/a"),
        ("workspace.projects.1", "b"),
        ("workspace.name", "Work"),
    ]);
    assert_eq!(ids_of(listed.projects()), ["a"]);
    assert_eq!(listed.look(), record(&[("workspace.name", "Work")]).look());
    assert_eq!(
        listing(&[("workspace.icon", "🚀")]).look(),
        WorkspaceLook::default(),
        "an icon that isn't one: none"
    );
    let nothing = listing(&[]);
    assert_eq!(nothing.projects(), []);
    assert!(nothing.look().is_empty());
}

#[test]
fn projects_are_added_last_found_by_their_folder_and_removed_keeping_the_order() {
    let mut workspace = WorkspaceRecord::empty();
    for id in ["a", "b", "c", "d"] {
        workspace.add(entry(id));
    }
    assert_eq!(workspace.position("/work/c"), Some(2));
    assert_eq!(workspace.position("/work/x"), None);
    workspace
        .project_mut(2)
        .expect("the third")
        .refresh(&project_id("c2"), "C", at());
    assert_eq!(workspace.projects()[2].name(), Some("C"));
    assert!(workspace.project_mut(9).is_none());
    assert_eq!(workspace.remove(0).id(), Some(&project_id("a")));
    assert_eq!(ids(&workspace), ["b", "c2", "d"]);
    let gone = workspace.take(|e| e.id() != Some(&project_id("c2")));
    assert_eq!(ids_of(&gone), ["b", "d"]);
    assert_eq!(ids(&workspace), ["c2"]);
    assert_eq!(workspace.take(|_| false), []);
}

/// ATM-904: a project moves before another, or last; a move that changes nothing says so; one before itself, or of or
/// before a project it doesn't list, is refused and moves nothing
#[test]
fn a_project_moves_before_another_or_last_and_a_move_it_cant_make_is_refused() {
    let mut workspace = WorkspaceRecord::empty();
    for id in ["a", "b", "c"] {
        workspace.add(entry(id));
    }
    let (a, b, c) = (project_id("a"), project_id("b"), project_id("c"));
    assert!(workspace.move_project(&c, Some(&a)).unwrap());
    assert_eq!(ids(&workspace), ["c", "a", "b"]);
    assert!(workspace.move_project(&c, None).unwrap());
    assert_eq!(ids(&workspace), ["a", "b", "c"]);
    assert!(
        !workspace.move_project(&a, Some(&b)).unwrap(),
        "already there"
    );
    assert!(!workspace.move_project(&c, None).unwrap(), "already last");
    assert!(workspace.move_project(&a, Some(&c)).unwrap());
    assert_eq!(ids(&workspace), ["b", "a", "c"]);
    let refused = [
        (
            workspace.move_project(&a, Some(&a)),
            "a can't move before itself",
        ),
        (
            workspace.move_project(&project_id("x"), None),
            "no project x here",
        ),
        (
            workspace.move_project(&a, Some(&project_id("y"))),
            "no project y here",
        ),
    ];
    for (outcome, why) in refused {
        assert_eq!(outcome.unwrap_err().to_string(), why);
    }
    assert_eq!(ids(&workspace), ["b", "a", "c"]);
}

#[test]
fn the_look_gives_what_is_set_and_an_icon_only_when_it_is_a_workspace_icon() {
    let mut workspace = WorkspaceRecord::empty();
    workspace.set_look(LookField::Color, "blue");
    workspace.set_look(LookField::Name, "Work");
    workspace.set_look(LookField::Icon, "rocket");
    assert_eq!(
        serde_json::to_string(&workspace.look()).unwrap(),
        r#"{"name":"Work","icon":"rocket","color":"blue"}"#,
        "in the look's order"
    );
    workspace.set_look(LookField::Icon, "🚀");
    assert_eq!(
        workspace.look(),
        WorkspaceLook {
            name: Some("Work".into()),
            icon: None,
            color: Some("blue".into())
        },
        "an emoji from before the icons shows as the initial"
    );
    assert_eq!(
        workspace.to_config().get("workspace.icon"),
        Some("🚀"),
        "the file keeps what it has"
    );
    workspace.unset_look(LookField::Name);
    workspace.unset_look(LookField::Name);
    assert_eq!(
        serde_json::to_string(&workspace.look()).unwrap(),
        r#"{"color":"blue"}"#
    );
}

#[test]
fn each_look_field_has_its_name() {
    assert_eq!(
        LookField::ALL.map(LookField::name),
        ["name", "icon", "color"]
    );
}

fn machine(id: &str) -> MachineId {
    MachineId::parse(id).unwrap()
}

fn remote(path: &str) -> RemoteEntry {
    RemoteEntry::project(
        WorkspaceId::default_workspace(),
        project_id("p1"),
        "P1",
        path,
        at(),
    )
}

fn groups(groups: &[MachineGroup]) -> Vec<(&str, usize)> {
    groups
        .iter()
        .map(|g| (g.machine().as_str(), g.entries().len()))
        .collect()
}

#[test]
fn remote_projects_are_grouped_by_machine_in_the_order_added() {
    let mut workspace = WorkspaceRecord::empty();
    assert!(workspace.add_remote(&machine("build-box"), remote("/a")));
    assert!(workspace.add_remote(
        &machine("home"),
        RemoteEntry::all(WorkspaceId::default_workspace(), at())
    ));
    assert!(workspace.add_remote(&machine("build-box"), remote("/b")));
    assert!(
        !workspace.add_remote(&machine("build-box"), remote("/a")),
        "listed already"
    );
    assert_eq!(
        groups(workspace.machine_groups()),
        [("build-box", 2), ("home", 1)]
    );
    assert!(
        workspace.projects().is_empty(),
        "local projects are another list"
    );

    let written = workspace.to_config();
    let box_entry = |n: &str, path: &str| {
        [
            (
                format!("workspace.machines.0.projects.{n}"),
                "p1".to_string(),
            ),
            (
                format!("workspace.machines.0.projects.{n}.added_at"),
                AT.to_string(),
            ),
            (
                format!("workspace.machines.0.projects.{n}.name"),
                "P1".to_string(),
            ),
            (
                format!("workspace.machines.0.projects.{n}.path"),
                path.to_string(),
            ),
            (
                format!("workspace.machines.0.projects.{n}.workspace"),
                "default".to_string(),
            ),
        ]
    };
    let mut expected: Vec<(String, String)> =
        vec![("workspace.machines.0".into(), "build-box".into())];
    expected.extend(box_entry("0", "/a"));
    expected.extend(box_entry("1", "/b"));
    expected.extend([
        ("workspace.machines.1".into(), "home".into()),
        ("workspace.machines.1.projects.0.added_at".into(), AT.into()),
        ("workspace.machines.1.projects.0.all".into(), "true".into()),
        (
            "workspace.machines.1.projects.0.workspace".into(),
            "default".into(),
        ),
    ]);
    let pairs: Vec<(&str, &str)> = expected
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(written, config(&pairs));
    assert_eq!(WorkspaceRecord::from_config(&written), workspace);
    assert_eq!(
        groups(WorkspaceListing::from_config(&written).machine_groups()),
        [("build-box", 2), ("home", 1)]
    );

    let gone = workspace.take_remote(&machine("build-box"), |e| e.kind() == remote("/a").kind());
    assert_eq!(gone.len(), 1);
    assert_eq!(
        groups(workspace.machine_groups()),
        [("build-box", 1), ("home", 1)]
    );
    let gone = workspace.take_remote(&machine("build-box"), |_| true);
    assert_eq!(gone.len(), 1);
    assert_eq!(
        groups(workspace.machine_groups()),
        [("home", 1)],
        "a group left empty goes"
    );
    assert_eq!(
        workspace.take_remote(&machine("nowhere"), |_| true).len(),
        0
    );
    assert_eq!(workspace.take_remote(&machine("home"), |_| false).len(), 0);
    assert_eq!(groups(workspace.machine_groups()), [("home", 1)]);

    workspace.take_remote(&machine("home"), |_| true);
    assert!(
        workspace.to_config().is_empty(),
        "no machines written when there are none"
    );
}

/// ATM-1092: a remote project moves within its machine's group, the other machines' and the local projects untouched
#[test]
fn a_remote_project_moves_within_its_machines_group() {
    let named = |id: &str| {
        RemoteEntry::project(
            WorkspaceId::default_workspace(),
            project_id(id),
            id,
            &format!("/{id}"),
            at(),
        )
    };
    let mut workspace = WorkspaceRecord::empty();
    workspace.add(entry("local"));
    workspace.add_remote(&machine("build-box"), named("a"));
    workspace.add_remote(&machine("home"), named("a"));
    workspace.add_remote(&machine("build-box"), named("b"));
    let default = WorkspaceId::default_workspace();

    let moved = workspace
        .move_remote(
            &machine("build-box"),
            &default,
            &project_id("b"),
            Some(&project_id("a")),
        )
        .unwrap();
    assert!(moved);
    let box_ids: Vec<_> = workspace.machine_groups()[0]
        .entries()
        .iter()
        .map(|e| e.id().unwrap().as_str())
        .collect();
    assert_eq!(box_ids, ["b", "a"]);
    assert_eq!(
        groups(workspace.machine_groups()),
        [("build-box", 2), ("home", 1)]
    );
    assert_eq!(ids(&workspace), ["local"]);

    let before = workspace.clone();
    for (what, on, project) in [
        ("no group of the machine", "nowhere", "a"),
        ("a project not in the machine's group", "home", "b"),
    ] {
        let refused = workspace
            .move_remote(&machine(on), &default, &project_id(project), None)
            .unwrap_err();
        assert!(
            matches!(refused, crate::Error::NotFound(_)),
            "{what}: {refused}"
        );
        assert_eq!(workspace, before, "{what}");
    }
}

/// What this atm can't read of the machines (an entry of a newer kind, a group without a machine's ID) is kept or left
/// out, and a change of the local projects leaves them be
#[test]
fn remote_projects_keep_what_this_atm_cant_read() {
    let stored = config(&[
        ("workspace.projects.0", "p1"),
        ("workspace.projects.0.path", "/work/p1"),
        ("workspace.machines.0", "build-box"),
        ("workspace.machines.0.projects.0.path", "/srv/a"),
        ("workspace.machines.0.projects.1.kind", "later"),
    ]);
    let read = WorkspaceRecord::from_config(&stored);
    assert_eq!(ids(&read), ["p1"]);
    assert_eq!(groups(read.machine_groups()), [("build-box", 2)]);
    assert_eq!(read.machine_groups()[0].entries()[1].kind(), None);
    assert_eq!(read.to_config(), stored, "written back as it was");

    let mut changed = read;
    changed.add(entry("p2"));
    assert_eq!(
        changed.to_config().section("workspace.machines"),
        stored.section("workspace.machines"),
        "a change of the local projects leaves them be"
    );
    let no_id = record(&[("workspace.machines.0", "-not-an-id")]);
    assert_eq!(no_id.machine_groups(), []);
}

/// A workspace's file from before the state folder was config is read leniently, to be moved: its entries without a
/// folder left out; one without a list of projects is none
#[test]
fn a_json_file_is_read_to_be_moved() {
    let read: WorkspaceRecord = serde_json::from_str(
        r#"{"version": 1, "name": "Work", "icon": 5, "projects": [{"id": "a", "path": "/work/a"}, {"id": "b"}, 4],
            "machines": [{"machine": "home", "projects": [{"all": true}]}, "not a group"]}"#,
    )
    .unwrap();
    assert_eq!(ids(&read), ["a"]);
    assert_eq!(groups(read.machine_groups()), [("home", 1)]);
    assert_eq!(read.look().name.as_deref(), Some("Work"));
    for damaged in ["[]", "{}", "not json"] {
        assert!(
            serde_json::from_str::<WorkspaceRecord>(damaged).is_err(),
            "{damaged}"
        );
    }
}
