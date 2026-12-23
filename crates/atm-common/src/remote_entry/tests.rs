use super::*;

/// The group list entry of `value` and `keys`
fn listed(value: Option<&str>, keys: &[(&str, &str)]) -> ConfigEntry {
    ConfigEntry {
        value: value.map(String::from),
        keys: ConfigValues::of(keys).unwrap(),
    }
}

/// The remote entry the list entry of `value` and `keys` is
fn read(value: Option<&str>, keys: &[(&str, &str)]) -> RemoteEntry {
    RemoteEntry::from_config(&listed(value, keys))
}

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
        one.to_config(),
        listed(
            Some("1f3a9c2e"),
            &[
                ("workspace", "default"),
                ("name", "ATM"),
                ("path", "/home/me/atm"),
                ("added_at", "2026-12-14T08:00:00Z")
            ]
        )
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
        all.to_config(),
        listed(
            None,
            &[
                ("workspace", "work"),
                ("all", "true"),
                ("added_at", "2026-12-14T08:00:00Z")
            ]
        )
    );
    assert_eq!(
        (all.kind(), all.workspace(), all.id(), all.name()),
        (Some(RemoteEntryKind::All), workspace("work"), None, None)
    );
}

#[test]
fn an_entry_reads_leniently_and_is_used_only_when_its_kind_is_known() {
    let defaulted = read(None, &[("path", "/srv/x")]);
    assert_eq!(
        (defaulted.workspace(), defaulted.kind()),
        (
            workspace("default"),
            Some(RemoteEntryKind::Project { path: "/srv/x" })
        )
    );

    let all_wins = read(None, &[("all", "true"), ("path", "/srv/x")]);
    assert_eq!(all_wins.kind(), Some(RemoteEntryKind::All));

    for unusable in [
        read(None, &[]),
        read(None, &[("all", "false")]),
        read(None, &[("all", "yes")]),
        read(None, &[("kind", "later")]),
    ] {
        assert_eq!(unusable.kind(), None, "{unusable:?}");
    }

    let odd = listed(
        Some("a b"),
        &[
            ("workspace", ".hidden"),
            ("path", "/srv/x"),
            ("added_at", "soon"),
            ("later", "1"),
        ],
    );
    let entry = RemoteEntry::from_config(&odd);
    assert_eq!(
        (entry.workspace(), entry.id(), entry.added_at()),
        (workspace("default"), None, None)
    );
    assert_eq!(
        entry.malformed(),
        [
            ("id", "a b".to_string()),
            ("workspace", ".hidden".to_string()),
            ("added_at", "soon".to_string())
        ]
    );
    assert_eq!(entry.to_config(), odd, "written back as the file had it");
}

/// A workspace's file from before the state folder was config is read leniently, to be moved
#[test]
fn a_group_of_a_json_file_is_read_to_be_moved() {
    let group: MachineGroup = serde_json::from_str(
        r#"{"machine": "build-box", "projects": [{"path": "/a", "name": 3}, "not an entry"]}"#,
    )
    .unwrap();
    assert_eq!(group.machine(), &box_id());
    assert_eq!(group.entries().len(), 1);
    assert_eq!(group.entries()[0].name(), None);
    assert!(serde_json::from_str::<MachineGroup>(r#"{"machine": "-x"}"#).is_err());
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
    let a = project("default", "/a");
    assert!(a.lists_same(&project("default", "/a")));
    assert!(
        a.lists_same(&read(None, &[("path", "/a")])),
        "default when not given"
    );
    assert!(!a.lists_same(&project("work", "/a")));
    assert!(!a.lists_same(&project("default", "/b")));
    assert!(!a.lists_same(&RemoteEntry::all(workspace("default"), at())));
    let all = RemoteEntry::all(workspace("work"), at());
    assert!(all.lists_same(&RemoteEntry::all(workspace("work"), at())));
    assert!(!all.lists_same(&RemoteEntry::all(workspace("default"), at())));
    assert!(
        !read(None, &[]).lists_same(&read(None, &[])),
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

    assert_eq!(group.to_config().value.as_deref(), Some("build-box"));
}

#[test]
fn a_group_needs_its_machine_and_keeps_what_it_cant_read() {
    for refused in [listed(None, &[]), listed(Some("-x"), &[])] {
        assert_eq!(MachineGroup::from_config(&refused), None, "{refused:?}");
    }
    let given = listed(
        Some("build-box"),
        &[
            ("projects.0.path", "/a"),
            ("projects.1.kind", "later"),
            ("pinned", "true"),
        ],
    );
    let group = MachineGroup::from_config(&given).unwrap();
    assert_eq!(group.entries().len(), 2, "one it can't use among them");
    assert_eq!(group.to_config(), given, "written back as the file had it");

    let bare = MachineGroup::from_config(&listed(Some("build-box"), &[])).unwrap();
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
    let unusable = read(Some("a"), &[("kind", "later")]);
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
