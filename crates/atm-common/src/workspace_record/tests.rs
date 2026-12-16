//! A workspace's file is a record only when every entry is a project with a folder; it is written back as it was
//! read, its projects added and taken in order, and its look given only where it is set and usable.

use serde_json::{Value, json};

use super::{LookField, WorkspaceListing, WorkspaceLook, WorkspaceRecord};
use crate::{Instant, MachineGroup, MachineId, ProjectEntry, ProjectId, RemoteEntry, WorkspaceId};

const AT: &str = "2026-12-09T10:00:00Z";

fn at() -> Instant {
    Instant::parse(AT).unwrap()
}

fn record(stored: Value) -> WorkspaceRecord {
    serde_json::from_value(stored).expect("a record")
}

/// What a reader that never writes sees of the file's `stored`.
fn listing(stored: Value) -> WorkspaceListing {
    serde_json::from_value(stored).unwrap_or_default()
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
fn an_empty_workspace_is_the_first_version_with_no_projects() {
    let empty = WorkspaceRecord::empty();
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        r#"{"version":1,"projects":[]}"#
    );
    assert_eq!(empty, WorkspaceRecord::default());
    assert_eq!(record(serde_json::to_value(&empty).unwrap()), empty);
    assert!(empty.look().is_empty());
}

#[test]
fn a_file_atm_cant_use_is_no_record() {
    for damaged in [
        json!([]),
        json!({}),
        json!({"projects": {}}),
        json!({"projects": [{"id": "a"}]}),
        json!({"projects": [{"id": "a", "path": "/work/a"}, {"id": "b", "path": 7}]}),
        json!({"projects": ["/work/a"]}),
    ] {
        assert!(
            serde_json::from_value::<WorkspaceRecord>(damaged.clone()).is_err(),
            "{damaged}"
        );
    }
}

#[test]
fn a_record_read_and_written_again_is_unchanged_with_what_atm_doesnt_know() {
    let stored = json!({
        "name": "Work",
        "projects": [{"path": "/work/b", "id": "b", "pinned": true}, {"id": "a", "path": "/work/a"}],
        "version": 1,
        "extra": [1, 2]
    });
    let read = record(stored.clone());
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        serde_json::to_string(&stored).unwrap()
    );
    assert_eq!(ids(&read), ["b", "a"]);
}

/// A field of the wrong type reads as absent and is written back as it was; a look field set over one is written in
/// its place, and one unset is gone
#[test]
fn a_malformed_field_reads_as_absent_and_is_kept_until_it_is_changed() {
    let text = r#"{"version":"one","projects":[],"name":7,"icon":["x"],"color":false}"#;
    let mut read: WorkspaceRecord = serde_json::from_str(text).unwrap();
    assert!(read.look().is_empty());
    assert_eq!(serde_json::to_string(&read).unwrap(), text);
    read.set_look(LookField::Name, "Work");
    read.unset_look(LookField::Icon);
    assert_eq!(
        serde_json::to_string(&read).unwrap(),
        r#"{"version":"one","projects":[],"name":"Work","color":false}"#
    );
}

#[test]
fn a_file_atm_wrote_is_written_back_byte_for_byte() {
    let text = format!(
        r#"{{"version":1,"projects":[{{"id":"a","name":"A","path":"/work/a","added_at":"{AT}","seen_at":"{AT}"}}],"color":"blue","name":"Work"}}"#
    );
    let read: WorkspaceRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), text);
}

#[test]
fn a_reader_that_never_writes_sees_the_entries_with_a_folder_of_any_file() {
    let damaged =
        json!({"projects": [{"id": "a", "path": "/work/a"}, {"id": "b"}, 4], "name": "Work"});
    let listed = listing(damaged);
    assert_eq!(ids_of(listed.projects()), ["a"]);
    assert_eq!(
        listed.look(),
        record(json!({"name": "Work", "projects": []})).look()
    );
    assert_eq!(
        listing(json!({"projects": [], "icon": "🚀", "color": 3})).look(),
        WorkspaceLook::default(),
        "an icon that isn't one, a color that isn't a text: none"
    );
    for nothing in [json!(null), json!([]), json!({"projects": "all"})] {
        let shown = listing(nothing.clone());
        assert_eq!(shown.projects(), [], "{nothing}");
        assert!(shown.look().is_empty(), "{nothing}");
    }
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
        "in the look's order, whatever the file's"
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
        serde_json::to_value(&workspace).unwrap()["icon"],
        "🚀",
        "the file keeps what it has"
    );
    workspace.unset_look(LookField::Name);
    workspace.unset_look(LookField::Name);
    assert_eq!(json!(workspace.look()), json!({"color": "blue"}));
    let odd = record(json!({"projects": [], "name": 7, "color": null}));
    assert!(odd.look().is_empty());
}

#[test]
fn each_look_field_has_its_name() {
    assert_eq!(
        LookField::ALL.map(LookField::name),
        ["name", "icon", "color"]
    );
}

/// Its own fields only: an entry's are the entry's
#[test]
fn a_workspace_names_its_malformed_fields_not_those_it_doesnt_know() {
    let read = record(json!({
        "version": "1", "projects": [{"path": "/a", "added_at": 5}], "custom": 1, "icon": 5, "color": null
    }));
    assert_eq!(
        crate::json_record::held_by_name(&read.malformed_fields()),
        [("version", "'1'".into()), ("icon", "5".into())]
    );
    assert_eq!(
        crate::json_record::held_by_name(&read.projects()[0].malformed_fields()),
        [("added_at", "5".into())]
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

    let written = serde_json::to_value(&workspace).unwrap();
    assert_eq!(
        written,
        json!({"version": 1, "projects": [], "machines": [
            {"machine": "build-box", "projects": [
                {"workspace": "default", "id": "p1", "name": "P1", "path": "/a", "added_at": AT},
                {"workspace": "default", "id": "p1", "name": "P1", "path": "/b", "added_at": AT}]},
            {"machine": "home", "projects": [{"workspace": "default", "all": true, "added_at": AT}]}]})
    );
    assert_eq!(record(written.clone()), workspace);
    assert_eq!(
        groups(listing(written).machine_groups()),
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
    assert_eq!(
        serde_json::to_string(&workspace).unwrap(),
        r#"{"version":1,"projects":[]}"#,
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

/// Older atm (0.49 and before) keeps a key it doesn't know as the file had it (Layout): the machines are such a key,
/// never entries of `projects`, so the file stays one it can use, and nothing of them is pruned as a missing folder.
#[test]
fn remote_projects_leave_the_file_one_older_atm_uses_and_keep_what_this_atm_cant_read() {
    let stored = json!({"version": 1, "projects": [{"id": "p1", "name": "P1", "path": "/work/p1"}], "machines": [
        {"machine": "build-box", "projects": [{"path": "/srv/a"}, {"kind": "later"}]},
        {"machine": "-not-an-id", "projects": []},
        "not a group"]});
    let read = record(stored.clone());
    assert_eq!(ids(&read), ["p1"]);
    assert_eq!(groups(read.machine_groups()), [("build-box", 2)]);
    assert_eq!(read.machine_groups()[0].entries()[1].kind(), None);
    assert_eq!(
        serde_json::to_value(&read).unwrap(),
        stored,
        "written back as it was"
    );

    let mut changed = read;
    changed.add(entry("p2"));
    let written = serde_json::to_value(&changed).unwrap();
    assert_eq!(
        written["machines"], stored["machines"],
        "a change of the local projects leaves them be"
    );

    for unusable in [json!(5), json!({"machine": "build-box"})] {
        let read = record(json!({"projects": [], "machines": unusable}));
        assert_eq!(read.machine_groups(), []);
        assert_eq!(serde_json::to_value(&read).unwrap()["machines"], unusable);
    }
}
