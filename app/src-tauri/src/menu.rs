use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Mutex;

use atm_common::shortcuts::{kept_shortcuts, shortcut_in_force};
use atm_common::{KeyCombo, PlatformFamily, ProjectId, ShortcutChoice, WorkspaceId};
use atm_lib::workspaces::WorkspaceOverview;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};

use crate::commands::{AppError, AppState};

mod bar;
mod native;
mod system_items;
pub use bar::{build, refresh, remake};

/// The name users see (T-531): the menus, the window, the notifications, macOS's menu bar (`Info.plist`'s
/// `CFBundleName`) and the bundle's file (`productName`: `Agentic Task Manager.app`, which the Dock and ⌘-Tab show,
/// T-537). The command stays `atm`, and the app's program `atm-app`.
pub const APP_NAME: &str = "Agentic Task Manager";

/// What a menu item asks for: the page does it (all but `quit` and `new_window`, which the app does).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum MenuAction {
    About,
    CheckForUpdates,
    Settings,
    ConnectAgents,
    /// A new tab right of the one shown: under the zoom shell on its top level, else the New Tab page (ATM-1453)
    NewTab,
    NewWindow,
    CloseTab,
    /// The tab closed last in the window's workspace, opened again (ATM-889)
    ReopenClosedTab,
    /// The quick add, to jot an item down in a project's inbox (ATM-1173): also what its system-wide shortcut sends
    QuickAdd,
    CopyLink,
    Find,
    /// A tab of the project's page, by its name (ATM-1320)
    View(TabName),
    ToggleSidebar,
    ToggleFilters,
    ToggleArchived,
    Reload,
    Back,
    Forward,
    Overview,
    /// Open a project of the workspace, by its ID
    Project(ProjectId),
    /// Open a workspace, by its ID
    Workspace(WorkspaceId),
    /// The Workspaces menu (ATM-846): the next workspace in the user's order, and the one before
    NextWorkspace,
    PreviousWorkspace,
    /// The Workspaces screen (ATM-844), on the workspace shown: where a workspace is made, changed and given projects
    ConfigureWorkspaces,
    NextTab,
    PreviousTab,
    MoveTabToNewWindow,
    Help,
    WhatsNew,
    #[serde(rename = "github")]
    GitHub,
    #[serde(rename = "compmd")]
    CompMd,
    Quit,
}

/// The actions without an ID, every one of them (the tests check each has an item).
pub const ACTIONS: [MenuAction; 29] = [
    MenuAction::About,
    MenuAction::CheckForUpdates,
    MenuAction::Settings,
    MenuAction::ConnectAgents,
    MenuAction::NewTab,
    MenuAction::NewWindow,
    MenuAction::CloseTab,
    MenuAction::ReopenClosedTab,
    MenuAction::QuickAdd,
    MenuAction::CopyLink,
    MenuAction::Find,
    MenuAction::ToggleSidebar,
    MenuAction::ToggleFilters,
    MenuAction::ToggleArchived,
    MenuAction::Reload,
    MenuAction::Back,
    MenuAction::Forward,
    MenuAction::Overview,
    MenuAction::NextWorkspace,
    MenuAction::PreviousWorkspace,
    MenuAction::ConfigureWorkspaces,
    MenuAction::NextTab,
    MenuAction::PreviousTab,
    MenuAction::MoveTabToNewWindow,
    MenuAction::Help,
    MenuAction::WhatsNew,
    MenuAction::GitHub,
    MenuAction::CompMd,
    MenuAction::Quit,
];

/// A tab of a project's page as the page names it (`kanban`, `inbox`, …): 1 to 32 lowercase letters, digits, `-` and
/// `_`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(try_from = "String", into = "String")]
#[specta(transparent)]
pub struct TabName(String);

impl TabName {
    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TabName {
    type Error = String;

    fn try_from(name: String) -> Result<Self, String> {
        let fits = (1..=32).contains(&name.len())
            && name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_'));
        if fits {
            Ok(Self(name))
        } else {
            Err(format!("{name:?} isn't a tab's name"))
        }
    }
}

impl From<TabName> for String {
    fn from(name: TabName) -> Self {
        name.0
    }
}

/// A tab of a project's page as the View menu lists it: its name, its label, and its number in the tab bar (1 to 9),
/// none for a tab the bar doesn't show or past the ninth.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Type)]
pub struct MenuTab {
    pub tab: TabName,
    pub label: String,
    #[serde(default)]
    pub number: Option<u8>,
}

fn tabs_kept<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<MenuTab>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum GivenTab {
        Tab(MenuTab),
        Other(serde::de::IgnoredAny),
    }
    let given = Vec::<GivenTab>::deserialize(deserializer)?;
    let mut kept: Vec<MenuTab> = Vec::new();
    for tab in given.into_iter().filter_map(|tab| match tab {
        GivenTab::Tab(tab) => Some(tab),
        GivenTab::Other(_) => None,
    }) {
        let number_free = tab.number.is_none_or(|n| {
            (1..=9).contains(&n) && !kept.iter().any(|other| other.number == Some(n))
        });
        let known = kept.iter().any(|other| other.tab == tab.tab);
        if number_free && !known && (1..=64).contains(&tab.label.chars().count()) {
            kept.push(tab);
        }
    }
    Ok(kept)
}

impl MenuAction {
    /// The menu item's ID: the action's name, with the project's or workspace's ID after a colon.
    #[must_use]
    pub fn id(&self) -> String {
        let item = serde_json::to_string(self)
            .ok()
            .and_then(|text| serde_json::from_str::<MenuItemId>(&text).ok())
            .unwrap_or_default();
        match item.id {
            Some(id) => format!("{}:{id}", item.kind),
            None => item.kind,
        }
    }

    /// The action a menu item's ID stands for; none for the system's own items.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        let item = match id.split_once(':') {
            Some((kind, id)) => MenuItemId {
                kind: kind.to_owned(),
                id: Some(id.to_owned()),
            },
            None => MenuItemId {
                kind: id.to_owned(),
                id: None,
            },
        };
        serde_json::from_str(&serde_json::to_string(&item).ok()?).ok()
    }
}

#[derive(Default, Serialize, Deserialize)]
struct MenuItemId {
    kind: String,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "atm_common::lenient"
    )]
    id: Option<String>,
}

/// The system's own items, which the OS (macOS) or the page (Windows, Linux) carries out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SystemItem {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Minimize,
    Zoom,
    Fullscreen,
}

/// One entry of a menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MenuEntry {
    /// An item of the app's: its action, label, shortcut (`CmdOrCtrl+T`) and, for a toggle, whether it is checked
    Item {
        action: MenuAction,
        label: String,
        accelerator: Option<String>,
        checked: Option<bool>,
    },
    /// One of the system's own
    System {
        item: SystemItem,
    },
    Separator,
    /// A menu inside the menu
    Submenu {
        label: String,
        entries: Vec<MenuEntry>,
    },
}

/// A menu of the bar: File, Edit, …
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct MenuDef {
    pub label: String,
    /// macOS's Window menu, which lists the open windows
    pub windows: bool,
    pub entries: Vec<MenuEntry>,
}

/// What the page reports for its window, so the menu shows it checked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Type)]
#[serde(default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the page's report, one independent check mark (or menu) each"
)]
pub struct MenuState {
    /// The view shown (`kanban`, `list`, …), if a project's page is open
    pub view: Option<String>,
    pub sidebar: bool,
    pub filters: bool,
    pub archived: bool,
    /// The workspace the window shows: its projects are the Go menu's. One that can't be a workspace's ID reads as
    /// none.
    #[serde(deserialize_with = "crate::workspace_or_none")]
    #[specta(type = Option<WorkspaceId>)]
    pub workspace: Option<WorkspaceId>,
    /// The Features' Workspaces switch (ATM-964): off, the bar has no Workspaces menu
    pub workspaces: bool,
    /// The zoom shell is on (ATM-1453): with its tab strip, File has New Tab again (gone with the sidebar's rows,
    /// ATM-961)
    pub zoom_shell: bool,
    /// The project's tabs, the tab bar's first in its order (ATM-1320): the View menu's items, those numbered with their
    /// key
    #[serde(deserialize_with = "tabs_kept")]
    #[specta(type = Vec<MenuTab>)]
    pub tabs: Vec<MenuTab>,
    /// The keys the user changed (docs/keyboard-shortcuts-design.md §3.8): the menus show and run the keys in force.
    /// One that can't be kept is left out.
    #[serde(deserialize_with = "shortcuts_kept")]
    #[specta(type = Vec<ShortcutChoice>)]
    pub keys: Vec<ShortcutChoice>,
}

fn shortcuts_kept<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ShortcutChoice>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum GivenKey {
        Key(ShortcutChoice),
        Other(serde::de::IgnoredAny),
    }
    let given = Vec::<GivenKey>::deserialize(deserializer)?;
    let keys: Vec<ShortcutChoice> = given
        .into_iter()
        .filter_map(|key| match key {
            GivenKey::Key(key) => Some(key),
            GivenKey::Other(_) => None,
        })
        .collect();
    Ok(kept_shortcuts(&keys))
}

/// The platforms whose conventions differ (§1a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
    /// The platforms it shares its keys with.
    #[must_use]
    pub const fn family(self) -> PlatformFamily {
        match self {
            Self::Mac => PlatformFamily::Mac,
            Self::Windows | Self::Linux => PlatformFamily::Others,
        }
    }

    /// This one.
    #[must_use]
    #[cfg(target_os = "macos")]
    pub const fn current() -> Self {
        Self::Mac
    }

    /// This one.
    #[must_use]
    #[cfg(windows)]
    pub const fn current() -> Self {
        Self::Windows
    }

    /// This one.
    #[must_use]
    #[cfg(not(any(target_os = "macos", windows)))]
    pub const fn current() -> Self {
        Self::Linux
    }
}

/// What the menus list: the workspaces, in the user's order (ID, label: its icon and name, ATM-846), for the
/// Workspaces menu, and the shown workspace's projects (ID, name), for the Go menu.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Places {
    pub workspaces: Vec<(WorkspaceId, String)>,
    pub projects: Vec<(ProjectId, String)>,
}

fn tab_key(keys: &[ShortcutChoice], platform: Platform, number: u8) -> Option<String> {
    shortcut_in_force(keys, "project_tabs", platform.family())
        .map(|modifiers| format!("{modifiers}+Digit{number}"))
}

fn item(action: MenuAction, label: &str, accelerator: Option<&str>) -> MenuEntry {
    MenuEntry::Item {
        action,
        label: label.to_owned(),
        accelerator: accelerator.map(str::to_owned),
        checked: None,
    }
}

fn toggle(action: MenuAction, label: &str, accelerator: Option<&str>, on: bool) -> MenuEntry {
    MenuEntry::Item {
        action,
        label: label.to_owned(),
        accelerator: accelerator.map(str::to_owned),
        checked: Some(on),
    }
}

const fn system(item: SystemItem) -> MenuEntry {
    MenuEntry::System { item }
}

fn bar_menu(label: &str, entries: Vec<MenuEntry>) -> MenuDef {
    MenuDef {
        label: label.to_owned(),
        windows: false,
        entries,
    }
}

/// The menus, for `platform`, showing `state` checked and `places` in the Go menu (§6's table).
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "the table of §6, one menu after the other"
)]
pub fn definition(platform: Platform, state: &MenuState, places: &Places) -> Vec<MenuDef> {
    use MenuAction as A;
    let mac = platform == Platform::Mac;
    let key = |action: &str| {
        shortcut_in_force(&state.keys, action, platform.family()).map(KeyCombo::as_str)
    };
    let view = |name: &str| state.view.as_deref() == Some(name);
    let mut menus = Vec::new();
    if mac {
        menus.push(bar_menu(
            APP_NAME,
            vec![
                item(A::About, &format!("About {APP_NAME}"), None),
                item(A::CheckForUpdates, "Check for Updates…", None),
                MenuEntry::Separator,
                item(A::Settings, "Settings…", key("settings")),
                item(A::ConnectAgents, "Connect Your Agents…", None),
                MenuEntry::Separator,
                system(SystemItem::Services),
                MenuEntry::Separator,
                system(SystemItem::Hide),
                system(SystemItem::HideOthers),
                system(SystemItem::ShowAll),
                MenuEntry::Separator,
                item(A::Quit, &format!("Quit {APP_NAME}"), Some("CmdOrCtrl+Q")),
            ],
        ));
    }
    let mut file = Vec::new();
    if state.zoom_shell {
        file.push(item(A::NewTab, "New Tab", key("new_tab")));
    }
    file.extend([
        item(A::NewWindow, "New Window", key("new_window")),
        item(A::CloseTab, "Close Tab", key("close_tab")),
        item(
            A::ReopenClosedTab,
            "Reopen Closed Tab",
            key("reopen_closed_tab"),
        ),
        MenuEntry::Separator,
        item(A::QuickAdd, "Add to Inbox…", None),
        item(A::CopyLink, "Copy Link to This Page", key("copy_link")),
    ]);
    if !mac {
        file.extend([
            MenuEntry::Separator,
            item(A::Settings, "Settings…", key("settings")),
            item(A::ConnectAgents, "Connect Your Agents…", None),
            MenuEntry::Separator,
            item(
                A::Quit,
                "Exit",
                (platform == Platform::Linux).then_some("Ctrl+Q"),
            ),
        ]);
    }
    menus.push(bar_menu("File", file));
    menus.push(bar_menu(
        "Edit",
        vec![
            system(SystemItem::Undo),
            system(SystemItem::Redo),
            MenuEntry::Separator,
            system(SystemItem::Cut),
            system(SystemItem::Copy),
            system(SystemItem::Paste),
            system(SystemItem::SelectAll),
            MenuEntry::Separator,
            item(A::Find, "Find", key("find")),
        ],
    ));
    let mut view_menu: Vec<MenuEntry> = state
        .tabs
        .iter()
        .map(|tab| {
            toggle(
                A::View(tab.tab.clone()),
                &tab.label,
                tab.number
                    .and_then(|n| tab_key(&state.keys, platform, n))
                    .as_deref(),
                view(tab.tab.as_str()),
            )
        })
        .collect();
    if !view_menu.is_empty() {
        view_menu.push(MenuEntry::Separator);
    }
    view_menu.extend([
        toggle(
            A::ToggleSidebar,
            "Show Sidebar",
            key("toggle_sidebar"),
            state.sidebar,
        ),
        toggle(
            A::ToggleFilters,
            "Show Filters",
            key("toggle_filters"),
            state.filters,
        ),
        toggle(
            A::ToggleArchived,
            "Include Archived Tasks",
            None,
            state.archived,
        ),
        MenuEntry::Separator,
        item(A::Reload, "Reload", key("reload")),
    ]);
    if mac {
        view_menu.extend([MenuEntry::Separator, system(SystemItem::Fullscreen)]);
    }
    menus.push(bar_menu("View", view_menu));
    let mut go = vec![
        item(A::Back, "Back", key("back")),
        item(A::Forward, "Forward", key("forward")),
        MenuEntry::Separator,
        item(A::Overview, "Projects Overview", key("overview")),
    ];
    if !places.projects.is_empty() {
        go.push(MenuEntry::Separator);
        go.extend(
            places
                .projects
                .iter()
                .map(|(id, name)| item(A::Project(id.clone()), name, None)),
        );
    }
    menus.push(bar_menu("Go", go));
    if state.workspaces {
        menus.push(workspaces_menu(state, places));
    }
    let mut window = vec![
        system(SystemItem::Minimize),
        system(SystemItem::Zoom),
        MenuEntry::Separator,
        item(A::NextTab, "Next Tab", key("next_tab")),
        item(A::PreviousTab, "Previous Tab", key("previous_tab")),
        item(A::MoveTabToNewWindow, "Move Tab to New Window", None),
    ];
    if !mac {
        window.remove(1);
    }
    menus.push(MenuDef {
        label: "Window".into(),
        windows: mac,
        entries: window,
    });
    let mut help = vec![
        item(A::Help, &format!("{APP_NAME} Help"), key("help")),
        item(A::WhatsNew, "What's New", None),
        MenuEntry::Separator,
        item(A::GitHub, &format!("{APP_NAME} on GitHub"), None),
        item(A::CompMd, "CompMD", None),
    ];
    if !mac {
        help.extend([
            MenuEntry::Separator,
            item(A::About, &format!("About {APP_NAME}"), None),
            item(A::CheckForUpdates, "Check for Updates…", None),
        ]);
    }
    menus.push(bar_menu("Help", help));
    menus
}

/// `menus` as the system's menu bar is made of them. On Windows and Linux the bar is hidden and the page draws the
/// menus and handles their shortcuts (ATM-1024): the hidden bar has none, so a key never runs its item twice (Linux's
/// hidden menu may still hear one; Windows' never does, `WebView2` has the keyboard). macOS's bar keeps them.
#[must_use]
pub fn system_bar(platform: Platform, mut menus: Vec<MenuDef>) -> Vec<MenuDef> {
    if platform != Platform::Mac {
        for def in &mut menus {
            without_shortcuts(&mut def.entries);
        }
    }
    menus
}

fn without_shortcuts(entries: &mut [MenuEntry]) {
    for entry in entries {
        match entry {
            MenuEntry::Item { accelerator, .. } => *accelerator = None,
            MenuEntry::Submenu { entries, .. } => without_shortcuts(entries),
            MenuEntry::System { .. } | MenuEntry::Separator => {}
        }
    }
}

fn workspaces_menu(state: &MenuState, places: &Places) -> MenuDef {
    use MenuAction as A;
    let mut spaces: Vec<MenuEntry> = Vec::new();
    if !places.workspaces.is_empty() {
        spaces.push(MenuEntry::Submenu {
            label: "Select Workspace".into(),
            entries: places
                .workspaces
                .iter()
                .map(|(id, label)| {
                    toggle(
                        A::Workspace(id.clone()),
                        label,
                        None,
                        state.workspace.as_ref() == Some(id),
                    )
                })
                .collect(),
        });
    }
    spaces.extend([
        item(A::NextWorkspace, "Next Workspace", None),
        item(A::PreviousWorkspace, "Previous Workspace", None),
        MenuEntry::Separator,
        item(A::ConfigureWorkspaces, "Workspaces…", None),
    ]);
    bar_menu("Workspaces", spaces)
}

fn workspace_label(entry: &WorkspaceOverview) -> (WorkspaceId, String) {
    let name = entry
        .look
        .name
        .as_deref()
        .filter(|n| !n.is_empty())
        .unwrap_or(entry.id.as_str());
    (entry.id.clone(), name.to_owned())
}

/// The menus' places: the workspaces, and the projects of `workspace` (else the one opened last).
#[must_use]
pub fn places_of(workspaces: &atm_lib::Workspaces, workspace: Option<&WorkspaceId>) -> Places {
    let summary = workspaces.summary();
    let ids: Vec<(WorkspaceId, String)> = summary.workspaces.iter().map(workspace_label).collect();
    let shown = workspace.unwrap_or(&summary.recent);
    let projects = workspaces
        .get(shown)
        .map(|found| {
            found
                .entries()
                .iter()
                .filter_map(|p| {
                    let id = p.id()?;
                    let name = p.name().unwrap_or(id.as_str());
                    Some((id.clone(), name.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    Places {
        workspaces: ids,
        projects,
    }
}

type ByWindow = (
    HashMap<String, Channel<MenuAction>>,
    HashMap<String, MenuState>,
);

/// The page's menu channels and states, by window.
#[derive(Default)]
pub struct Menus {
    inner: Mutex<ByWindow>,
}

impl Menus {
    fn inner(&self) -> std::sync::MutexGuard<'_, ByWindow> {
        crate::locked(&self.inner)
    }

    /// `window`'s page listens on `channel`.
    pub fn subscribe(&self, window: &str, channel: Channel<MenuAction>) {
        self.inner().0.insert(window.to_owned(), channel);
    }

    /// Send `action` to `window`'s page. Whether it listens.
    pub fn send(&self, window: &str, action: MenuAction) -> bool {
        self.inner()
            .0
            .get(window)
            .is_some_and(|channel| channel.send(action).is_ok())
    }

    /// `window`'s page reports what its menu shows.
    pub fn set_state(&self, window: &str, state: MenuState) {
        self.inner().1.insert(window.to_owned(), state);
    }

    /// What `window`'s menu shows (nothing checked before its page reports).
    #[must_use]
    pub fn state(&self, window: &str) -> MenuState {
        self.inner().1.get(window).cloned().unwrap_or_default()
    }

    /// `window`'s page started loading (a reload, ATM-677, audit A8): the old page's channel is dropped until the new
    /// one subscribes; what its menu shows stays until the new page says.
    pub fn page_started(&self, window: &str) {
        self.inner().0.remove(window);
    }

    /// `window` closed.
    pub fn forget(&self, window: &str) {
        let mut inner = self.inner();
        inner.0.remove(window);
        inner.1.remove(window);
    }
}

/// The menus of the window in front, with what its page reports checked (nothing before it reports, or with no
/// window in front), and its workspace's places.
pub fn front_menus<R: Runtime>(app: &AppHandle<R>) -> Vec<MenuDef> {
    let state = app.state::<AppState>();
    let shown = crate::windows::front(app)
        .map(|w| state.menus().state(w.label()))
        .unwrap_or_default();
    let places = places_of(state.workspaces(), shown.workspace.as_ref());
    definition(Platform::current(), &shown, &places)
}

/// A menu item was chosen: Quit and New Window the app does; the rest goes to the page of the window in front. Quit
/// is `Break`: the app's start ends the app.
pub fn chosen<R: Runtime>(app: &AppHandle<R>, id: &str) -> ControlFlow<()> {
    let action = MenuAction::from_id(id);
    match action {
        None => {}
        Some(MenuAction::Quit) => return ControlFlow::Break(()),
        Some(MenuAction::NewWindow) => {
            let state = app.state::<AppState>();
            let label = state.new_window_label();
            if let Err(e) = crate::windows::build_window(app, &label) {
                eprintln!("atm-app: a new window: {e}");
            }
        }
        Some(action) => {
            if let Some(window) = crate::windows::front(app) {
                app.state::<AppState>().menus().send(window.label(), action);
            }
        }
    }
    ControlFlow::Continue(())
}

/// The calling window's page listens for its menu's actions on `channel` (the window in front gets them).
///
/// # Errors
/// None: a `Result`, as every async command with state is.
#[tauri::command]
#[specta::specta]
pub async fn subscribe_menu<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    channel: Channel<MenuAction>,
) -> Result<(), AppError> {
    state.menus().subscribe(window.label(), channel);
    Ok(())
}

/// The calling window's menus, for the page to draw (Windows, Linux), with what it shows checked.
///
/// # Errors
/// None: a `Result`, as every async command with state is.
#[tauri::command]
#[specta::specta]
pub async fn menu<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
) -> Result<Vec<MenuDef>, AppError> {
    let shown = state.menus().state(window.label());
    let places = places_of(state.workspaces(), shown.workspace.as_ref());
    Ok(definition(Platform::current(), &shown, &places))
}

/// The calling window's page says what its menu shows checked; the menu bar shows it while that window is in front.
///
/// # Errors
/// None: a `Result`, as every async command with state is.
#[tauri::command]
#[specta::specta]
pub async fn menu_state<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    shown: MenuState,
) -> Result<(), AppError> {
    let changed = state.menus().state(window.label()) != shown;
    state.menus().set_state(window.label(), shown);
    let in_front = crate::windows::front(&app).is_some_and(|w| w.label() == window.label());
    (changed && in_front).then(|| refresh(&app));
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;

#[cfg(test)]
mod command_tests;
