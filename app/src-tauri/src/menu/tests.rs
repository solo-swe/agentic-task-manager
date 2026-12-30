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

fn workspace(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).expect("a workspace ID")
}

fn project(id: &str) -> ProjectId {
    ProjectId::parse(id).expect("a project ID")
}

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

fn tab(name: &str) -> TabName {
    TabName::try_from(name.to_owned()).expect("a tab's name")
}

const TEN_TABS: [&str; 10] = [
    "kanban",
    "list",
    "graph",
    "project",
    "inbox",
    "reviews",
    "documents",
    "timeline",
    "progress",
    "agents",
];

fn tabs_with_the_bar(names: &[&str], in_bar: usize) -> Vec<MenuTab> {
    names
        .iter()
        .enumerate()
        .map(|(at, name)| MenuTab {
            tab: tab(name),
            label: name.to_uppercase(),
            number: (at < in_bar.min(9)).then(|| u8::try_from(at + 1).expect("at most 9")),
        })
        .collect()
}

fn with_workspaces() -> MenuState {
    MenuState {
        workspaces: true,
        zoom_shell: true,
        tabs: tabs_with_the_bar(&TEN_TABS, 10),
        ..MenuState::default()
    }
}

fn with_a_submenu(platform: Platform) -> Vec<MenuDef> {
    let mut menus = definition(platform, &with_workspaces(), &Places::default());
    menus[0].entries.push(MenuEntry::Submenu {
        label: "More".into(),
        entries: vec![item(MenuAction::Help, "Help", Some("F2"))],
    });
    menus
}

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

#[test]
fn cmd_and_a_digit_alone_is_left_to_the_page() {
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        for (action, shortcut) in items(platform) {
            let digit_alone = shortcut
                .as_deref()
                .is_some_and(|s| s.starts_with("CmdOrCtrl+Digit"));
            assert!(!digit_alone, "{platform:?}: {action:?} takes {shortcut:?}");
        }
    }
}

#[test]
fn new_tab_should_be_files_first_item_under_the_zoom_shell_only() {
    for platform in [Platform::Mac, Platform::Windows, Platform::Linux] {
        let file_of = |state: &MenuState| {
            let mut out = Vec::new();
            let menus = definition(platform, state, &Places::default());
            let file = menus
                .iter()
                .find(|m| m.label == "File")
                .expect("a File menu");
            every_item(&file.entries, &mut out);
            out
        };
        let zoomed = MenuState {
            zoom_shell: true,
            ..MenuState::default()
        };
        assert_eq!(
            file_of(&zoomed).first(),
            Some(&(MenuAction::NewTab, Some("CmdOrCtrl+T".to_owned()))),
            "{platform:?}"
        );
        assert!(
            file_of(&MenuState::default())
                .iter()
                .all(|(action, _)| *action != MenuAction::NewTab),
            "{platform:?}: New Tab is gone with the sidebar (ATM-961)"
        );
    }
}

#[test]
fn every_shortcut_is_one_tauri_reads() {
    const MODIFIERS: [&str; 4] = ["CmdOrCtrl", "Ctrl", "Alt", "Shift"];
    let keys: Vec<String> = ('A'..='Z')
        .map(String::from)
        .chain((1..=9).map(|n| format!("Digit{n}")))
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

#[test]
fn the_workspaces_menu_selects_a_workspace_then_has_its_own_items() {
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

fn as_on_a_mac(accelerator: &str) -> String {
    let mut parts: Vec<&str> = accelerator.split('+').collect();
    let key = parts.pop().unwrap_or_default();
    let key = match key {
        "Comma" => ",",
        "Slash" => "/",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        other => other.strip_prefix("Digit").unwrap_or(other),
    };
    let held: Vec<&str> = parts
        .iter()
        .map(|part| match *part {
            "Ctrl" => "⌃",
            "Alt" => "⌥",
            "Shift" => "⇧",
            _ => "⌘",
        })
        .collect();
    ["⌃", "⌥", "⇧", "⌘"]
        .into_iter()
        .filter(|symbol| held.contains(symbol))
        .chain([key])
        .collect()
}

fn shortcut_rows(entries: &[MenuEntry], out: &mut Vec<String>) {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                action,
                label,
                accelerator: Some(accelerator),
                ..
            } if !matches!(action, MenuAction::View(_)) => out.push(format!(
                "| {} | {} |",
                as_on_a_mac(accelerator),
                label.trim_end_matches('…')
            )),
            MenuEntry::Submenu { entries, .. } => shortcut_rows(entries, out),
            _ => {}
        }
    }
}

#[test]
fn helps_keys_table_lists_every_shortcut_of_the_mac_menus() {
    let help = include_str!("../../../../docs/help.md");
    let mut rows = Vec::new();
    for def in definition(Platform::Mac, &with_workspaces(), &Places::default()) {
        shortcut_rows(&def.entries, &mut rows);
    }
    let missing: Vec<&String> = rows.iter().filter(|row| !help.contains(*row)).collect();
    assert_eq!(missing, Vec::<&String>::new());
    assert!(rows.len() > 10, "{rows:?}");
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
            MenuAction::View(tab("list")),
            MenuAction::ToggleArchived,
            MenuAction::Workspace(workspace("work"))
        ]
    );
}

#[test]
fn the_view_menu_lists_every_tab_given_each_numbered_one_with_its_key_per_platform() {
    let view_items =
        |platform: Platform, tabs: Vec<MenuTab>| -> Vec<(MenuAction, String, Option<String>)> {
            let state = MenuState {
                tabs,
                ..MenuState::default()
            };
            let menus = definition(platform, &state, &Places::default());
            let view = menus.iter().find(|d| d.label == "View").expect("View");
            view.entries
                .iter()
                .filter_map(|entry| match entry {
                    MenuEntry::Item {
                        action: action @ MenuAction::View(_),
                        label,
                        accelerator,
                        ..
                    } => Some((action.clone(), label.clone(), accelerator.clone())),
                    _ => None,
                })
                .collect()
        };
    for (platform, modifiers) in [
        (Platform::Mac, "Alt+CmdOrCtrl"),
        (Platform::Windows, "Shift+CmdOrCtrl"),
        (Platform::Linux, "Shift+CmdOrCtrl"),
    ] {
        let items = view_items(platform, tabs_with_the_bar(&TEN_TABS, 10));
        assert_eq!(items.len(), 10, "{platform:?}");
        for (at, (action, label, key)) in items.iter().enumerate() {
            assert_eq!(*action, MenuAction::View(tab(TEN_TABS[at])), "{platform:?}");
            assert_eq!(*label, TEN_TABS[at].to_uppercase(), "{platform:?}");
            let wanted = (at < 9).then(|| format!("{modifiers}+Digit{}", at + 1));
            assert_eq!(*key, wanted, "{platform:?}: the tab at {at}");
        }
        let keys = |tabs| {
            view_items(platform, tabs)
                .into_iter()
                .map(|(a, _, k)| (a, k))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(tabs_with_the_bar(&["inbox", "kanban", "list"], 2)),
            vec![
                (
                    MenuAction::View(tab("inbox")),
                    Some(format!("{modifiers}+Digit1"))
                ),
                (
                    MenuAction::View(tab("kanban")),
                    Some(format!("{modifiers}+Digit2"))
                ),
                (MenuAction::View(tab("list")), None),
            ],
            "{platform:?}: the bar's tabs numbered, a tab outside it listed without a key"
        );
        assert!(
            view_items(platform, Vec::new()).is_empty(),
            "{platform:?}: no tabs, no items"
        );
    }
}

#[test]
fn reported_tabs_that_cant_be_one_are_left_out_and_the_rest_kept() {
    let read = |tabs: &str| {
        serde_json::from_str::<MenuState>(&format!(r#"{{"tabs": {tabs}}}"#))
            .expect("a menu state")
            .tabs
    };
    let long = "x".repeat(65);
    assert_eq!(
        read(&format!(
            r#"[{{"tab": "kanban", "label": "Kanban", "number": 1}}, {{"tab": "../x", "label": "X"}},
                {{"tab": "Inbox", "label": "Inbox"}}, {{"tab": "list"}}, 3,
                {{"tab": "graph", "label": ""}}, {{"tab": "agents", "label": "{long}"}},
                {{"tab": "progress", "label": "Progress", "number": 0}},
                {{"tab": "timeline", "label": "Timeline", "number": 10}},
                {{"tab": "documents", "label": "Documents", "number": 1}},
                {{"tab": "kanban", "label": "Kanban again"}},
                {{"tab": "reviews", "label": "Code Reviews"}},
                {{"tab": "inbox", "label": "Inbox", "number": 2}}]"#
        )),
        vec![
            MenuTab {
                tab: tab("kanban"),
                label: "Kanban".into(),
                number: Some(1)
            },
            MenuTab {
                tab: tab("reviews"),
                label: "Code Reviews".into(),
                number: None
            },
            MenuTab {
                tab: tab("inbox"),
                label: "Inbox".into(),
                number: Some(2)
            },
        ],
        "a bad name, no or an empty or long label, a number not 1 to 9 or taken, a tab twice: left out"
    );
    assert_eq!(
        serde_json::from_str::<MenuState>("{}")
            .expect("a menu state")
            .tabs,
        []
    );
}

fn key_choice(action: &str, platform: PlatformFamily, key: Option<&str>) -> ShortcutChoice {
    ShortcutChoice {
        action: atm_common::ShortcutAction::parse(action).expect("an action"),
        platform,
        key: key.map(|k| KeyCombo::parse(k).expect("a key")),
    }
}

fn accelerator_of(menus: &[MenuDef], wanted: &MenuAction) -> Option<String> {
    let mut items = Vec::new();
    for def in menus {
        every_item(&def.entries, &mut items);
    }
    items
        .into_iter()
        .find(|(action, _)| action == wanted)
        .expect("the item")
        .1
}

#[test]
fn the_menus_show_the_keys_in_force_a_changed_one_its_own_family_only_and_the_tabs_their_pair() {
    let state = MenuState {
        tabs: tabs_with_the_bar(&TEN_TABS, 2),
        keys: vec![
            key_choice("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
            key_choice("reload", PlatformFamily::Mac, None),
            key_choice("project_tabs", PlatformFamily::Mac, Some("Ctrl+CmdOrCtrl")),
            key_choice("close_tab", PlatformFamily::Others, Some("Ctrl+E")),
        ],
        ..MenuState::default()
    };
    let key = |platform, action: MenuAction| {
        accelerator_of(&definition(platform, &state, &Places::default()), &action)
    };
    assert_eq!(
        key(Platform::Mac, MenuAction::CloseTab).as_deref(),
        Some("CmdOrCtrl+E")
    );
    assert_eq!(key(Platform::Mac, MenuAction::Reload), None);
    assert_eq!(
        key(Platform::Mac, MenuAction::View(tab("kanban"))).as_deref(),
        Some("Ctrl+CmdOrCtrl+Digit1")
    );
    for platform in [Platform::Windows, Platform::Linux] {
        assert_eq!(
            key(platform, MenuAction::CloseTab).as_deref(),
            Some("Ctrl+E")
        );
        assert_eq!(
            key(platform, MenuAction::Reload).as_deref(),
            Some("CmdOrCtrl+R")
        );
        assert_eq!(
            key(platform, MenuAction::View(tab("list"))).as_deref(),
            Some("Shift+CmdOrCtrl+Digit2")
        );
    }
}

#[test]
fn reported_keys_that_cant_be_kept_are_left_out_and_the_rest_kept() {
    let read = |keys: &str| {
        serde_json::from_str::<MenuState>(&format!(r#"{{"keys": {keys}}}"#))
            .expect("a menu state")
            .keys
    };
    assert_eq!(
        read(
            r#"[{"action": "close_tab", "platform": "mac", "key": "CmdOrCtrl+E"}, 3,
                {"action": "quit", "platform": "mac", "key": "CmdOrCtrl+Q"},
                {"action": "reload", "platform": "mac", "key": "not a key"},
                {"action": "find", "platform": "windows", "key": "CmdOrCtrl+G"},
                {"action": "close_tab", "platform": "mac", "key": null},
                {"action": "project_tabs", "platform": "mac", "key": "Alt+CmdOrCtrl+Digit1"},
                {"action": "reload", "platform": "others", "key": null}]"#
        ),
        vec![
            key_choice("close_tab", PlatformFamily::Mac, Some("CmdOrCtrl+E")),
            key_choice("reload", PlatformFamily::Others, None),
        ],
        "no action with a key, not a key, no family, twice, not of its kind: left out"
    );
    assert_eq!(
        serde_json::from_str::<MenuState>("{}")
            .expect("a menu state")
            .keys,
        []
    );
}

#[test]
fn a_tabs_name_is_lowercase_letters_digits_and_dashes_up_to_32() {
    for name in ["kanban", "a", "my-tab_2", &"x".repeat(32)] {
        assert!(TabName::try_from(name.to_owned()).is_ok(), "{name}");
    }
    for name in ["", "Kanban", "../x", "a b", "tab.x", &"x".repeat(33)] {
        assert!(TabName::try_from(name.to_owned()).is_err(), "{name:?}");
    }
}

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
        MenuAction::View(tab("kanban")),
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
    assert_eq!(MenuAction::from_id("workspace:.x"), None);
    assert_eq!(MenuAction::from_id("project:a/b"), None);
}

fn labels_of(platform: Platform, places: &Places) -> Vec<String> {
    definition(platform, &with_workspaces(), places)
        .iter()
        .map(|d| d.label.clone())
        .collect()
}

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
    assert!(
        serde_json::from_value::<MenuState>(serde_json::json!({"workspaces": true}))
            .expect("a state")
            .workspaces
    );
}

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
