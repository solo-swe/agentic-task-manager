use serde_json::json;

use super::*;
use crate::json_record::held_by_name;

fn at() -> Instant {
    Instant::parse("2026-12-14T08:00:00Z").unwrap()
}

fn workspace(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn project(server_workspace: &str, path: &str) -> RemoteEntry {
    RemoteEntry::project(
        workspace(server_workspace),
        ProjectId::parse("1f3a9c2e").unwrap(),
        "ATM",
        path,
        at(),
    )
}

fn box_id() -> MachineId {
    MachineId::parse("build-box").unwrap()
}

#[test]
fn each_kind_is_written_as_the_design_has_it() {
    let one = project("default", "/home/me/atm");
    assert_eq!(
        serde_json::to_value(&one).unwrap(),
        json!({"workspace": "default", "id": "1f3a9c2e", "name": "ATM", "path": "/home/me/atm",
               "added_at": "2026-12-14T08:00:00Z"})
    );
    assert_eq!(
        one.kind(),
        Some(RemoteEntryKind::Project {
            path: "/home/me/atm"
        })
    );
    assert_eq!(
        (one.id().map(ProjectId::as_str), one.name(), one.added_at()),
        (Some("1f3a9c2e"), Some("ATM"), Some(at()))
    );

    let all = RemoteEntry::all(workspace("work"), at());
    assert_eq!(
        serde_json::to_value(&all).unwrap(),
        json!({"workspace": "work", "all": true, "added_at": "2026-12-14T08:00:00Z"})
    );
    assert_eq!(
        (all.kind(), all.workspace(), all.id(), all.name()),
        (Some(RemoteEntryKind::All), workspace("work"), None, None)
    );
}

#[test]
fn an_entry_reads_leniently_and_is_used_only_when_its_kind_is_known() {
    let read = |value| serde_json::from_value::<RemoteEntry>(value).unwrap();

    let defaulted = read(json!({"path": "/srv/x"}));
    assert_eq!(
        (defaulted.workspace(), defaulted.kind()),
        (
            workspace("default"),
            Some(RemoteEntryKind::Project { path: "/srv/x" })
        )
    );

    let all_wins = read(json!({"all": true, "path": "/srv/x"}));
    assert_eq!(all_wins.kind(), Some(RemoteEntryKind::All));

    for unusable in [
        json!({}),
        json!({"all": false}),
        json!({"all": "yes"}),
        json!({"path": 5}),
        json!({"kind": "later"}),
    ] {
        assert_eq!(read(unusable.clone()).kind(), None, "{unusable}");
    }

    let odd = json!({"workspace": ".hidden", "id": "a b", "name": 3, "path": "/srv/x", "added_at": "soon", "later": 1});
    let entry = read(odd.clone());
    assert_eq!(
        (
            entry.workspace(),
            entry.id(),
            entry.name(),
            entry.added_at()
        ),
        (workspace("default"), None, None, None)
    );
    assert_eq!(
        held_by_name(&entry.malformed_fields()),
        [
            ("workspace", "'.hidden'".into()),
            ("id", "'a b'".into()),
            ("name", "3".into()),
            ("added_at", "'soon'".into())
        ]
    );
    assert_eq!(
        serde_json::to_value(&entry).unwrap(),
        odd,
        "written back as the file had it"
    );
    assert!(
        serde_json::from_value::<RemoteEntry>(json!("/srv/x")).is_err(),
        "an entry is an object"
    );
}

#[test]
fn a_refresh_keeps_the_machines_answer() {
    let mut entry = project("default", "/home/me/atm");
    entry.refresh(&ProjectId::parse("new-id").unwrap(), "Renamed");
    assert_eq!(
        (entry.id().map(ProjectId::as_str), entry.name()),
        (Some("new-id"), Some("Renamed"))
    );
}

#[test]
fn the_same_is_all_of_one_workspace_or_one_folder_of_it() {
    let read = |value| serde_json::from_value::<RemoteEntry>(value).unwrap();
    let a = project("default", "/a");
    assert!(a.lists_same(&project("default", "/a")));
    assert!(
        a.lists_same(&read(json!({"path": "/a"}))),
        "default when not given"
    );
    assert!(!a.lists_same(&project("work", "/a")));
    assert!(!a.lists_same(&project("default", "/b")));
    assert!(!a.lists_same(&RemoteEntry::all(workspace("default"), at())));
    let all = RemoteEntry::all(workspace("work"), at());
    assert!(all.lists_same(&RemoteEntry::all(workspace("work"), at())));
    assert!(!all.lists_same(&RemoteEntry::all(workspace("default"), at())));
    assert!(
        !read(json!({})).lists_same(&read(json!({}))),
        "two it can't use are never the same"
    );
}

#[test]
fn a_group_lists_a_machines_entries_once_each() {
    let mut group = MachineGroup::new(box_id(), project("default", "/a"));
    assert!(group.add(RemoteEntry::all(workspace("work"), at())));
    assert!(!group.add(project("default", "/a")), "listed already");
    assert!(group.add(project("default", "/b")));
    assert_eq!(group.machine(), &box_id());
    assert_eq!(group.entries().len(), 3);

    let gone = group.take(|e| e.kind() == Some(RemoteEntryKind::All));
    assert_eq!(gone.len(), 1);
    let paths: Vec<_> = group.entries().iter().map(RemoteEntry::kind).collect();
    assert_eq!(
        paths,
        [
            Some(RemoteEntryKind::Project { path: "/a" }),
            Some(RemoteEntryKind::Project { path: "/b" })
        ]
    );

    assert_eq!(
        serde_json::to_value(&group).unwrap()["machine"],
        "build-box"
    );
}

#[test]
fn a_group_needs_its_machine_and_keeps_what_it_cant_read() {
    for refused in [
        json!({"projects": []}),
        json!({"machine": "-x"}),
        json!(["build-box"]),
    ] {
        assert!(
            serde_json::from_value::<MachineGroup>(refused.clone()).is_err(),
            "{refused}"
        );
    }
    let text = json!({"machine": "build-box", "projects": [{"path": "/a"}, "not an entry"], "pinned": true});
    let group: MachineGroup = serde_json::from_value(text.clone()).unwrap();
    assert_eq!(group.entries().len(), 1);
    assert_eq!(
        held_by_name(&group.malformed_fields()),
        [("projects", "'not an entry'".into())]
    );
    assert_eq!(serde_json::to_value(&group).unwrap(), text);

    let bare: MachineGroup = serde_json::from_value(json!({"machine": "build-box"})).unwrap();
    assert_eq!(bare.entries(), []);
}

fn named(server_workspace: &str, id: &str) -> RemoteEntry {
    RemoteEntry::project(
        workspace(server_workspace),
        ProjectId::parse(id).unwrap(),
        id,
        &format!("/{id}"),
        at(),
    )
}

fn pid(id: &str) -> ProjectId {
    ProjectId::parse(id).unwrap()
}

/// A group of `default`'s a, b and c, all of `work`'s, then `work`'s d
fn mixed_group() -> MachineGroup {
    let mut group = MachineGroup::new(box_id(), named("default", "a"));
    for entry in [
        named("default", "b"),
        named("default", "c"),
        RemoteEntry::all(workspace("work"), at()),
        named("work", "d"),
    ] {
        group.add(entry);
    }
    group
}

/// Its entries as `workspace:id`, `workspace:*` for all of one
fn order(group: &MachineGroup) -> Vec<String> {
    group
        .entries()
        .iter()
        .map(|e| {
            let id = e.id().map_or("*".to_string(), ToString::to_string);
            format!("{}:{id}", e.workspace())
        })
        .collect()
}

/// ATM-1107: a key names one project of one server workspace by its ID, or all of one; never an entry it can't use
#[test]
fn a_key_names_a_project_by_its_id_or_all_of_a_workspace() {
    let a = pid("a");
    let b = pid("b");
    let unusable: RemoteEntry =
        serde_json::from_value(json!({"kind": "later", "id": "a"})).unwrap();
    let cases: [(&str, RemoteEntry, &str, RemoteEntryKey<'_>, bool); 8] = [
        (
            "its project",
            named("default", "a"),
            "default",
            RemoteEntryKey::Project(&a),
            true,
        ),
        (
            "another project",
            named("default", "a"),
            "default",
            RemoteEntryKey::Project(&b),
            false,
        ),
        (
            "its project in another workspace",
            named("default", "a"),
            "work",
            RemoteEntryKey::Project(&a),
            false,
        ),
        (
            "a project as all",
            named("default", "a"),
            "default",
            RemoteEntryKey::All,
            false,
        ),
        (
            "all of its workspace",
            RemoteEntry::all(workspace("work"), at()),
            "work",
            RemoteEntryKey::All,
            true,
        ),
        (
            "all of another",
            RemoteEntry::all(workspace("work"), at()),
            "default",
            RemoteEntryKey::All,
            false,
        ),
        (
            "all as a project",
            RemoteEntry::all(workspace("work"), at()),
            "work",
            RemoteEntryKey::Project(&a),
            false,
        ),
        (
            "an entry it can't use",
            unusable,
            "default",
            RemoteEntryKey::Project(&a),
            false,
        ),
    ];
    for (case, entry, server_workspace, key, expected) in cases {
        assert_eq!(
            entry.has_key(&workspace(server_workspace), key),
            expected,
            "{case}"
        );
    }
}

/// ATM-1092: a project moves among its machine workspace's projects, before one of them or after their last
#[test]
fn a_project_moves_among_its_machine_workspaces_projects() {
    let cases: [(&str, Option<&str>, bool, [&str; 5]); 4] = [
        (
            "c",
            Some("a"),
            true,
            ["default:c", "default:a", "default:b", "work:*", "work:d"],
        ),
        (
            "a",
            None,
            true,
            ["default:b", "default:c", "default:a", "work:*", "work:d"],
        ),
        (
            "c",
            None,
            false,
            ["default:a", "default:b", "default:c", "work:*", "work:d"],
        ),
        (
            "a",
            Some("b"),
            false,
            ["default:a", "default:b", "default:c", "work:*", "work:d"],
        ),
    ];
    for (project, before, moves, expected) in cases {
        let mut group = mixed_group();
        let moved = group
            .move_project(
                &workspace("default"),
                &pid(project),
                before.map(pid).as_ref(),
            )
            .unwrap();
        assert_eq!(moved, moves, "{project} before {before:?}");
        assert_eq!(order(&group), expected, "{project} before {before:?}");
    }
    // The last of another workspace's, after all of it
    let mut group = mixed_group();
    group
        .move_project(&workspace("work"), &pid("d"), None)
        .unwrap();
    assert_eq!(
        order(&group),
        ["default:a", "default:b", "default:c", "work:*", "work:d"]
    );
}

/// What isn't one project of that workspace is refused, and nothing moves
#[test]
fn a_move_outside_its_machine_workspace_is_refused() {
    let cases: [(&str, &str, Option<&str>, &str); 5] = [
        ("before itself", "a", Some("a"), "invalid"),
        ("an unknown project", "z", None, "not_found"),
        ("before an unknown project", "a", Some("z"), "not_found"),
        ("before another workspace's", "a", Some("d"), "not_found"),
        ("another workspace's project", "d", Some("a"), "not_found"),
    ];
    for (what, project, before, kind) in cases {
        let mut group = mixed_group();
        let refused = group
            .move_project(
                &workspace("default"),
                &pid(project),
                before.map(pid).as_ref(),
            )
            .unwrap_err();
        let found = match refused {
            crate::Error::Invalid(_) => "invalid",
            crate::Error::NotFound(_) => "not_found",
            _ => "other",
        };
        assert_eq!(found, kind, "{what}: {refused}");
        assert_eq!(order(&group), order(&mixed_group()), "{what}");
    }
}
