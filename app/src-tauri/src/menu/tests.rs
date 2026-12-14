//! The menus' definition for each platform (§6's table), the actions' IDs, what the page reports and each window's channel and state.

use super::*;

fn every_item(entries: &[MenuEntry], out: &mut Vec<(MenuAction, Option<String>)>) {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                action,
                accelerator,
                ..
            } => out.push((action.clone(), accelerator.clone())),
            MenuEntry::Submenu { entries, .. } => every_item(entries, out),
            _ => {}
        }
    }
}

/// `id` as a workspace's ID, which a test gives as a valid one
fn workspace(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

/// `id` as a project's ID, which a test gives as a valid one
fn project(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

/// Workspaces as the menus list them: (ID, label)
fn spaces(ids: &[&str]) -> Vec<(WorkspaceId, String)> {
    ids.iter().map(|id| (workspace(id), (*id).into())).collect()
}

fn items(platform: Platform) -> Vec<(MenuAction, Option<String>)> {
    let places = Places {
        workspaces: spaces(&["default", "work"]),
        projects: vec![(project("abcd1234"), "App".into())],
    };
    let mut out = Vec::new();
    for def in definition(platform, &with_workspaces(), &places) {
        every_item(&def.entries, &mut out);
    }
    out
}

/// What a page reports with the Workspaces feature on (ATM-964), nothing else shown
fn with_workspaces() -> MenuState {
    MenuState {
        workspaces: true,
        ..MenuState::default()
    }
}

/// The menus of `platform` with a submenu whose item has a shortcut, to see that one too
fn with_a_submenu(platform: Platform) -> Vec<MenuDef> {
    let mut menus = definition(platform, &with_workspaces(), &Places::default());
    menus[0].entries.push(MenuEntry::Submenu {
        label: "More".into(),
        entries: vec![item(MenuAction::Help, "Help", Some("F2"))],
    });
    menus
}

/// ATM-1024: on Windows and Linux the hidden bar has no shortcuts (the page handles them), everything else as the
/// definition's; macOS's bar keeps them
#[test]
fn the_system_bar_has_shortcuts_on_macos_only() {
    for platform in [Platform::Windows, Platform::Linux] {
        let menus = with_a_submenu(platform);
        let bar = system_bar(platform, menus.clone());
        let (mut defined, mut made) = (Vec::new(), Vec::new());
        for def in &menus {
            every_item(&def.entries, &mut defined);
        }
        for def in &bar {
            every_item(&def.entries, &mut made);
        }
        assert!(
            defined
                .iter()
                .any(|(_, keys)| keys.as_deref() == Some("F2")),
            "{platform:?}"
        );
        let actions = |items: &[(MenuAction, Option<String>)]| {
            items.iter().map(|(a, _)| a.clone()).collect::<Vec<_>>()
        };
        assert_eq!(
            actions(&made),
            actions(&defined),
            "{platform:?}: the same items"
        );
        assert!(
            made.iter().all(|(_, keys)| keys.is_none()),
            "{platform:?}: no shortcut"
        );
        let labels = |defs: &[MenuDef]| defs.iter().map(|d| d.label.clone()).collect::<Vec<_>>();
        assert_eq!(labels(&bar), labels(&menus), "{platform:?}: the same menus");
    }
    let mac = with_a_submenu(Platform::Mac);
    assert_eq!(system_bar(Platform::Mac, mac.clone()), mac);
}

/// ATM-964: with the Workspaces feature off, the bar has no Workspaces menu, the rest as with it on
#[test]
fn with_the_workspaces_feature_off_there_is_no_workspaces_menu() {
    let places = Places {
        workspaces: spaces(&["default", "work"]),
        projects: vec![],
    };
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let labels = |state: &MenuState| -> Vec<String> {
            definition(platform, state, &places)
                .into_iter()
                .map(|d| d.label)
                .collect()
        };
        let on = labels(&with_workspaces());
        let off = labels(&MenuState::default());
        assert!(on.iter().any(|l| l == "Workspaces"), "{platform:?}: {on:?}");
        let without: Vec<String> = on.into_iter().filter(|l| l != "Workspaces").collect();
        assert_eq!(off, without, "{platform:?}");
    }
}

/// The labels name the app as users know it (T-531): Agentic Task Manager, never atm (the command's name)
#[test]
fn the_menus_call_the_app_agentic_task_manager() {
    fn labels(entries: &[MenuEntry], out: &mut Vec<String>) {
        for entry in entries {
            match entry {
                MenuEntry::Item { label, .. } => out.push(label.clone()),
                MenuEntry::Submenu { label, entries, .. } => {
                    out.push(label.clone());
                    labels(entries, out);
                }
                _ => {}
            }
        }
    }
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let mut all = Vec::new();
        for def in definition(platform, &MenuState::default(), &Places::default()) {
            all.push(def.label.clone());
            labels(&def.entries, &mut all);
        }
        assert!(
            all.iter()
                .all(|l| !l.split(|c: char| !c.is_alphanumeric()).any(|w| w == "atm")),
            "{platform:?}: {all:?}"
        );
        for wanted in [
            "About Agentic Task Manager",
            "Agentic Task Manager Help",
            "Agentic Task Manager on GitHub",
        ] {
            assert!(all.iter().any(|l| l == wanted), "{platform:?}: no {wanted}");
        }
    }
    let mac = definition(Platform::Mac, &MenuState::default(), &Places::default());
    assert_eq!(mac[0].label, APP_NAME);
}

#[test]
fn every_action_has_one_item_and_no_shortcut_is_used_twice() {
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let items = items(platform);
        for action in &ACTIONS {
            let n = items.iter().filter(|(a, _)| a == action).count();
            assert_eq!(n, 1, "{platform:?}: {action:?} has {n} items");
        }
        let mut keys: Vec<&String> = items.iter().filter_map(|(_, k)| k.as_ref()).collect();
        let all = keys.len();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), all, "{platform:?}: a shortcut is used twice");
    }
}

/// ⌘1 to ⌘9 (Ctrl elsewhere) are the page's, the sidebar's Projects rows (ATM-961): no item takes one, and no item
/// opens a New Tab
#[test]
fn cmd_and_a_digit_alone_is_left_to_the_page_and_there_is_no_new_tab() {
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        for (action, shortcut) in items(platform) {
            let digit_alone = shortcut
                .as_deref()
                .is_some_and(|s| s.starts_with("CmdOrCtrl+Digit"));
            assert!(!digit_alone, "{platform:?}: {action:?} takes {shortcut:?}");
            assert_ne!(
                action.id(),
                "new_tab",
                "{platform:?}: New Tab is gone (ATM-961)"
            );
        }
    }
}

/// Each shortcut is modifiers and one key, by the names Tauri's menus (muda) read: a native menu can only be made
/// on the main thread, so the app's by-hand check makes the real one
#[test]
fn every_shortcut_is_one_tauri_reads() {
    const MODIFIERS: [&str; 4] = ["CmdOrCtrl", "Ctrl", "Alt", "Shift"];
    let keys: Vec<String> = ('A'..='Z')
        .map(String::from)
        .chain((1..=6).map(|n| format!("Digit{n}")))
        .chain(
            [
                "Comma",
                "Slash",
                "BracketLeft",
                "BracketRight",
                "ArrowLeft",
                "ArrowRight",
                "Tab",
                "F1",
            ]
            .map(String::from),
        )
        .collect();
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        for (action, shortcut) in items(platform) {
            let Some(shortcut) = shortcut else { continue };
            let parts: Vec<&str> = shortcut.split('+').collect();
            let (key, modifiers) = parts.split_last().expect("a key");
            assert!(keys.iter().any(|k| k == key), "{action:?}: {shortcut}");
            assert!(
                modifiers.iter().all(|m| MODIFIERS.contains(m)),
                "{action:?}: {shortcut}"
            );
        }
    }
}

#[test]
fn the_go_menu_lists_the_projects_and_the_workspaces_menu_the_workspaces() {
    let items = items(Platform::Mac);
    assert!(items.contains(&(MenuAction::Project(project("abcd1234")), None)));
    assert!(items.contains(&(MenuAction::Workspace(workspace("work")), None)));
    let menus = definition(
        Platform::Mac,
        &MenuState::default(),
        &Places {
            workspaces: spaces(&["work"]),
            projects: vec![],
        },
    );
    let go = menus.iter().find(|d| d.label == "Go").expect("Go");
    let mut in_go = Vec::new();
    every_item(&go.entries, &mut in_go);
    assert!(
        !in_go
            .iter()
            .any(|(a, _)| matches!(a, MenuAction::Workspace(_)))
    );
}

/// ATM-846 (docs/workspaces-sidebar-design.md §6): Select Workspace, each workspace by its label with the one shown
/// checked; then moving between them and the Workspaces screen, one item; no shortcuts. One workspace, several, and
/// none listed (no Select Workspace then)
#[test]
fn the_workspaces_menu_selects_a_workspace_then_has_its_own_items() {
    /// An item's action, label and check; a submenu's label (no action), then its items
    type MenuLine = (Option<MenuAction>, String, Option<bool>);
    fn shown(entries: &[MenuEntry], out: &mut Vec<MenuLine>) {
        for entry in entries {
            match entry {
                MenuEntry::Item {
                    action,
                    label,
                    checked,
                    accelerator,
                } => {
                    assert_eq!(*accelerator, None, "{label}: no shortcut yet");
                    out.push((Some(action.clone()), label.clone(), *checked));
                }
                MenuEntry::Submenu { label, entries } => {
                    out.push((None, label.clone(), None));
                    shown(entries, out);
                }
                _ => {}
            }
        }
    }
    let own = [
        MenuAction::NextWorkspace,
        MenuAction::PreviousWorkspace,
        MenuAction::ConfigureWorkspaces,
    ];
    let state = MenuState {
        workspace: Some(workspace("work")),
        ..with_workspaces()
    };
    for listed in [
        vec![],
        vec![(workspace("default"), "default".to_string())],
        vec![
            (workspace("default"), "default".into()),
            (workspace("work"), "💼 Work".into()),
            (workspace("home"), "Home".into()),
        ],
    ] {
        let places = Places {
            workspaces: listed.clone(),
            projects: vec![],
        };
        for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
            let menus = definition(platform, &state, &places);
            let at = menus
                .iter()
                .position(|d| d.label == "Workspaces")
                .expect("Workspaces");
            assert_eq!(menus[at - 1].label, "Go", "{platform:?}");
            assert_eq!(menus[at + 1].label, "Window", "{platform:?}");
            let mut got = Vec::new();
            shown(&menus[at].entries, &mut got);
            let mut wanted: Vec<MenuLine> = Vec::new();
            if !listed.is_empty() {
                wanted.push((None, "Select Workspace".into(), None));
            }
            wanted.extend(listed.iter().map(|(id, label)| {
                (
                    Some(MenuAction::Workspace(id.clone())),
                    label.clone(),
                    Some(*id == "work"),
                )
            }));
            wanted.extend(
                own.iter()
                    .zip(["Next Workspace", "Previous Workspace", "Workspaces…"])
                    .map(|(a, l)| (Some(a.clone()), l.to_string(), None)),
            );
            assert_eq!(got, wanted, "{platform:?}");
        }
    }
}

#[test]
fn the_platforms_own_shortcuts() {
    let key = |platform, action: MenuAction| {
        items(platform)
            .into_iter()
            .find(|(a, _)| *a == action)
            .and_then(|(_, k)| k)
    };
    assert_eq!(
        key(Platform::Mac, MenuAction::Back).as_deref(),
        Some("CmdOrCtrl+BracketLeft")
    );
    assert_eq!(
        key(Platform::Windows, MenuAction::Back).as_deref(),
        Some("Alt+ArrowLeft")
    );
    assert_eq!(
        key(Platform::Linux, MenuAction::ToggleSidebar).as_deref(),
        Some("Ctrl+B")
    );
    assert_eq!(
        key(Platform::Linux, MenuAction::Help).as_deref(),
        Some("F1")
    );
    assert_eq!(key(Platform::Windows, MenuAction::Quit), None);
    assert_eq!(
        key(Platform::Linux, MenuAction::Quit).as_deref(),
        Some("Ctrl+Q")
    );
}

fn walk(entries: &[MenuEntry], out: &mut Vec<MenuAction>) {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                action,
                checked: Some(true),
                ..
            } => out.push(action.clone()),
            MenuEntry::Submenu { entries, .. } => walk(entries, out),
            _ => {}
        }
    }
}

#[test]
fn what_the_page_reports_is_checked() {
    let state = MenuState {
        view: Some("list".into()),
        archived: true,
        workspace: Some(workspace("work")),
        ..with_workspaces()
    };
    let places = Places {
        workspaces: spaces(&["default", "work"]),
        projects: vec![],
    };
    let mut checked = Vec::new();
    for def in definition(Platform::Mac, &state, &places) {
        walk(&def.entries, &mut checked);
    }
    assert_eq!(
        checked,
        vec![
            MenuAction::ShowList,
            MenuAction::ToggleArchived,
            MenuAction::Workspace(workspace("work"))
        ]
    );
}

/// The workspace the page reports is read as its ID; one that can't be one, or isn't text, reads as none (the menus
/// then list the workspace opened last's projects)
#[test]
fn a_reported_workspace_that_isnt_one_reads_as_none() {
    let read = |workspace: &str| {
        serde_json::from_str::<MenuState>(&format!(r#"{{"workspace": {workspace}}}"#))
            .expect("a menu state")
            .workspace
    };
    assert_eq!(read(r#""work""#), Some(workspace("work")));
    assert_eq!(read(r#""../x""#), None);
    assert_eq!(read("3"), None);
    assert_eq!(read("null"), None);
    assert_eq!(
        serde_json::from_str::<MenuState>("{}")
            .expect("a menu state")
            .workspace,
        None
    );
}

#[test]
fn an_items_id_is_its_action() {
    for action in ACTIONS.iter().cloned().chain([
        MenuAction::Project(project("abcd1234")),
        MenuAction::Workspace(workspace("w.x-1_2")),
    ]) {
        assert_eq!(
            MenuAction::from_id(&action.id()),
            Some(action.clone()),
            "{action:?}"
        );
    }
    assert_eq!(
        MenuAction::id(&MenuAction::CheckForUpdates),
        "check_for_updates"
    );
    assert_eq!(MenuAction::GitHub.id(), "github");
    assert_eq!(MenuAction::CompMd.id(), "compmd");
    assert_eq!(MenuAction::from_id("nope"), None);
    assert_eq!(MenuAction::from_id("project"), None);
    // An ID that can't be one names no item
    assert_eq!(MenuAction::from_id("workspace:.x"), None);
    assert_eq!(MenuAction::from_id("project:a/b"), None);
}

fn labels_of(platform: Platform, places: &Places) -> Vec<String> {
    definition(platform, &with_workspaces(), places)
        .iter()
        .map(|d| d.label.clone())
        .collect()
}

/// macOS has the app's own menu first and its Window menu lists the windows; elsewhere the app's items are in File
/// and Help, and Zoom and Full Screen are macOS's alone
#[test]
fn each_platform_has_its_own_menus() {
    let none = Places::default();
    assert_eq!(
        labels_of(Platform::Mac, &none),
        [
            APP_NAME,
            "File",
            "Edit",
            "View",
            "Go",
            "Workspaces",
            "Window",
            "Help"
        ]
    );
    for platform in [Platform::Windows, Platform::Linux] {
        assert_eq!(
            labels_of(platform, &none),
            ["File", "Edit", "View", "Go", "Workspaces", "Window", "Help"],
            "{platform:?}"
        );
    }
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let menus = definition(platform, &MenuState::default(), &none);
        let window = menus.iter().find(|d| d.label == "Window").expect("Window");
        let mac = platform == Platform::Mac;
        assert_eq!(window.windows, mac, "{platform:?}");
        assert!(
            menus
                .iter()
                .filter(|d| d.label != "Window")
                .all(|d| !d.windows)
        );
        let has = |item: SystemItem| {
            menus
                .iter()
                .flat_map(|d| &d.entries)
                .any(|e| *e == MenuEntry::System { item })
        };
        assert_eq!(has(SystemItem::Zoom), mac, "{platform:?}");
        assert_eq!(has(SystemItem::Fullscreen), mac, "{platform:?}");
        assert_eq!(has(SystemItem::Services), mac, "{platform:?}");
    }
}

/// With no project and no workspace, the Go menu has neither list, and ends with its own items
#[test]
fn the_go_menu_without_places_has_only_its_own_items() {
    let menus = definition(Platform::Mac, &MenuState::default(), &Places::default());
    let go = menus.iter().find(|d| d.label == "Go").expect("Go");
    assert_eq!(go.entries.len(), 4, "{:?}", go.entries);
    assert!(
        !go.entries
            .iter()
            .any(|e| matches!(e, MenuEntry::Submenu { .. }))
    );
    // Projects: the projects (the workspaces are the Workspaces menu's)
    let places = Places {
        workspaces: vec![],
        projects: vec![
            (project("a"), "Alpha".into()),
            (project("b"), "Beta".into()),
        ],
    };
    let menus = definition(Platform::Mac, &MenuState::default(), &places);
    let go = menus.iter().find(|d| d.label == "Go").expect("Go");
    let mut items = Vec::new();
    every_item(&go.entries, &mut items);
    assert_eq!(
        items.iter().map(|(a, _)| a.clone()).collect::<Vec<_>>(),
        [
            MenuAction::Back,
            MenuAction::Forward,
            MenuAction::Overview,
            MenuAction::Project(project("a")),
            MenuAction::Project(project("b")),
        ]
    );
}

/// The page reads each entry by its `type`, an action by its `kind` (and `id`)
#[test]
fn the_menus_reach_the_page_tagged() {
    let entry = MenuEntry::Item {
        action: MenuAction::Project(project("abcd1234")),
        label: "App".into(),
        accelerator: None,
        checked: Some(true),
    };
    assert_eq!(
        serde_json::to_value(entry).expect("json"),
        serde_json::json!({"type": "item", "action": {"kind": "project", "id": "abcd1234"},
                           "label": "App", "accelerator": null, "checked": true})
    );
    assert_eq!(
        serde_json::to_value(MenuEntry::System {
            item: SystemItem::SelectAll
        })
        .expect("json"),
        serde_json::json!({"type": "system", "item": "select_all"})
    );
    assert_eq!(
        serde_json::to_value(MenuEntry::Separator).expect("json"),
        serde_json::json!({"type": "separator"})
    );
}

/// The page's report: what it leaves out is off
#[test]
fn a_menu_state_the_page_leaves_out_is_nothing_checked() {
    assert_eq!(
        serde_json::from_value::<MenuState>(serde_json::json!({})).expect("{}"),
        MenuState::default()
    );
    assert_eq!(
        serde_json::from_value::<MenuState>(serde_json::json!({"view": "graph", "sidebar": true}))
            .expect("a state"),
        MenuState {
            view: Some("graph".into()),
            sidebar: true,
            ..MenuState::default()
        }
    );
    // The Workspaces feature, reported on (ATM-964)
    assert!(
        serde_json::from_value::<MenuState>(serde_json::json!({"workspaces": true}))
            .expect("a state")
            .workspaces
    );
}

/// A page whose channel fails (it went away) isn't listening
#[test]
fn a_channel_that_fails_is_not_listening() {
    let menus = Menus::default();
    menus.subscribe("main", Channel::new(|_| Err(tauri::Error::WindowNotFound)));
    assert!(!menus.send("main", MenuAction::Reload));
}

#[test]
fn the_windows_menu_states_are_their_own() {
    let menus = Menus::default();
    let shown = MenuState {
        view: Some("kanban".into()),
        ..MenuState::default()
    };
    menus.set_state("main", shown.clone());
    assert_eq!(menus.state("main"), shown);
    assert_eq!(menus.state("window-1"), MenuState::default());
    let (sent, received) = std::sync::mpsc::channel();
    menus.subscribe(
        "main",
        Channel::new(move |body| {
            let _ = sent.send(body);
            Ok(())
        }),
    );
    assert!(menus.send("main", MenuAction::Reload));
    assert!(!menus.send("window-1", MenuAction::Reload));
    let tauri::ipc::InvokeResponseBody::Json(text) = received.recv().expect("an action") else {
        panic!("a JSON message");
    };
    assert_eq!(text, r#"{"kind":"reload"}"#);
    menus.forget("main");
    assert!(!menus.send("main", MenuAction::Reload));
    assert_eq!(menus.state("main"), MenuState::default());
}
