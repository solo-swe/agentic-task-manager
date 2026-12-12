//! The app's menus (T-512, docs/app-desktop-ui-design.md §6): one definition, here, for every platform. On macOS it is
//! the menu bar; on Windows and Linux it is attached to each window and hidden, and the page draws the same menus from
//! the `menu` command (T-513). An item sends the window in front a [`MenuAction`] on its channel (`subscribe_menu`);
//! the page does what the same control does. Quit and New Window the app does itself. What the menu shows checked (the
//! view, the sidebar, the filters, archived tasks) the page reports with `menu_state`.

use std::collections::HashMap;
use std::ops::ControlFlow;
use std::sync::Mutex;

use atm_common::{ProjectId, WorkspaceId};
use atm_lib::workspaces::WorkspaceOverview;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use tauri::ipc::Channel;
use tauri::menu::{
    CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu, WINDOW_SUBMENU_ID,
};
use tauri::{AppHandle, Manager, Runtime, State, WebviewWindow};

use crate::commands::{AppError, AppState};

mod bar;
pub use bar::refresh;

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
    NewWindow,
    CloseTab,
    /// The tab closed last in the window's workspace, opened again (ATM-889)
    ReopenClosedTab,
    CopyLink,
    Find,
    ShowGraph,
    ShowKanban,
    ShowList,
    ShowAgents,
    ShowProgress,
    ShowProject,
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
pub const ACTIONS: [MenuAction; 33] = [
    MenuAction::About,
    MenuAction::CheckForUpdates,
    MenuAction::Settings,
    MenuAction::ConnectAgents,
    MenuAction::NewWindow,
    MenuAction::CloseTab,
    MenuAction::ReopenClosedTab,
    MenuAction::CopyLink,
    MenuAction::Find,
    MenuAction::ShowGraph,
    MenuAction::ShowKanban,
    MenuAction::ShowList,
    MenuAction::ShowAgents,
    MenuAction::ShowProgress,
    MenuAction::ShowProject,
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

impl MenuAction {
    /// The menu item's ID: the action's name, with the project's or workspace's ID after a colon.
    #[must_use]
    pub fn id(&self) -> String {
        let value = serde_json::to_value(self).unwrap_or(Value::Null);
        let kind = value["kind"].as_str().unwrap_or_default();
        match value["id"].as_str() {
            Some(id) => format!("{kind}:{id}"),
            None => kind.to_owned(),
        }
    }

    /// The action a menu item's ID stands for; none for the system's own items.
    #[must_use]
    pub fn from_id(id: &str) -> Option<Self> {
        let value = match id.split_once(':') {
            Some((kind, id)) => serde_json::json!({"kind": kind, "id": id}),
            None => serde_json::json!({"kind": id}),
        };
        serde_json::from_value(value).ok()
    }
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
#[allow(clippy::struct_excessive_bools)] // reason: the page's report, one independent check mark (or menu) each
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
}

/// The platforms whose conventions differ (§1a).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Mac,
    Windows,
    Linux,
}

impl Platform {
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
#[allow(clippy::too_many_lines)] // reason: the table of §6, one menu after the other
pub fn definition(platform: Platform, state: &MenuState, places: &Places) -> Vec<MenuDef> {
    use MenuAction as A;
    let mac = platform == Platform::Mac;
    let pick =
        |on_mac: &'static str, elsewhere: &'static str| Some(if mac { on_mac } else { elsewhere });
    let view = |name: &str| state.view.as_deref() == Some(name);
    let mut menus = Vec::new();
    if mac {
        menus.push(bar_menu(
            APP_NAME,
            vec![
                item(A::About, &format!("About {APP_NAME}"), None),
                item(A::CheckForUpdates, "Check for Updates…", None),
                MenuEntry::Separator,
                item(A::Settings, "Settings…", Some("CmdOrCtrl+Comma")),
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
    let mut file = vec![
        item(A::NewWindow, "New Window", Some("CmdOrCtrl+N")),
        item(A::CloseTab, "Close Tab", Some("CmdOrCtrl+W")),
        item(
            A::ReopenClosedTab,
            "Reopen Closed Tab",
            Some("CmdOrCtrl+Shift+T"),
        ),
        MenuEntry::Separator,
        item(
            A::CopyLink,
            "Copy Link to This Page",
            Some("Alt+CmdOrCtrl+C"),
        ),
    ];
    if !mac {
        file.extend([
            MenuEntry::Separator,
            item(A::Settings, "Settings…", Some("CmdOrCtrl+Comma")),
            item(A::ConnectAgents, "Connect Your Agents…", None),
            MenuEntry::Separator,
            // Windows quits with the system's Alt+F4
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
            item(A::Find, "Find", Some("CmdOrCtrl+F")),
        ],
    ));
    // The views at ⌥⌘1 to ⌥⌘6: ⌘1 to ⌘9 are the page's, the sidebar's Projects rows (ATM-961)
    let mut view_menu = vec![
        toggle(
            A::ShowGraph,
            "Graph",
            Some("Alt+CmdOrCtrl+Digit1"),
            view("graph"),
        ),
        toggle(
            A::ShowKanban,
            "Kanban",
            Some("Alt+CmdOrCtrl+Digit2"),
            view("kanban"),
        ),
        toggle(
            A::ShowList,
            "List",
            Some("Alt+CmdOrCtrl+Digit3"),
            view("list"),
        ),
        toggle(
            A::ShowAgents,
            "Agents",
            Some("Alt+CmdOrCtrl+Digit4"),
            view("agents"),
        ),
        toggle(
            A::ShowProgress,
            "Progress",
            Some("Alt+CmdOrCtrl+Digit5"),
            view("progress"),
        ),
        toggle(
            A::ShowProject,
            "Project",
            Some("Alt+CmdOrCtrl+Digit6"),
            view("project"),
        ),
        MenuEntry::Separator,
        toggle(
            A::ToggleSidebar,
            "Show Sidebar",
            pick("Ctrl+CmdOrCtrl+S", "Ctrl+B"),
            state.sidebar,
        ),
        toggle(
            A::ToggleFilters,
            "Show Filters",
            Some("Alt+CmdOrCtrl+F"),
            state.filters,
        ),
        toggle(
            A::ToggleArchived,
            "Include Archived Tasks",
            None,
            state.archived,
        ),
        MenuEntry::Separator,
        item(A::Reload, "Reload", Some("CmdOrCtrl+R")),
    ];
    if mac {
        view_menu.extend([MenuEntry::Separator, system(SystemItem::Fullscreen)]);
    }
    menus.push(bar_menu("View", view_menu));
    let mut go = vec![
        item(
            A::Back,
            "Back",
            pick("CmdOrCtrl+BracketLeft", "Alt+ArrowLeft"),
        ),
        item(
            A::Forward,
            "Forward",
            pick("CmdOrCtrl+BracketRight", "Alt+ArrowRight"),
        ),
        MenuEntry::Separator,
        item(A::Overview, "Projects Overview", Some("Shift+CmdOrCtrl+O")),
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
    // The Workspaces menu (ATM-846, docs/workspaces-sidebar-design.md §6), in both layouts: Select Workspace, each
    // workspace with the one shown checked; moving between them; the Workspaces screen, where everything else about
    // them is done. No shortcuts yet. Only with the Workspaces feature on (ATM-964)
    if state.workspaces {
        menus.push(workspaces_menu(state, places));
    }
    let mut window = vec![
        system(SystemItem::Minimize),
        system(SystemItem::Zoom),
        MenuEntry::Separator,
        item(A::NextTab, "Next Tab", Some("Ctrl+Tab")),
        item(A::PreviousTab, "Previous Tab", Some("Ctrl+Shift+Tab")),
        item(A::MoveTabToNewWindow, "Move Tab to New Window", None),
    ];
    if !mac {
        window.remove(1); // Zoom is macOS's
    }
    menus.push(MenuDef {
        label: "Window".into(),
        windows: mac,
        entries: window,
    });
    let mut help = vec![
        item(
            A::Help,
            &format!("{APP_NAME} Help"),
            pick("CmdOrCtrl+Shift+Slash", "F1"),
        ),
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

/// The Workspaces menu: Select Workspace (each, the one shown checked), Next and Previous Workspace, and Workspaces…,
/// the Workspaces screen (named as the ⋯ menu's item, ATM-964).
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

/// A workspace's label in a menu (ATM-846): its name, its ID when it has no name. Its icon is a Lucide line icon
/// (ATM-885), which a menu's text can't draw.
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
    // From the workspace's entries alone (ATM-677, audit A7): the menu is rebuilt on every focus change, on the main
    // thread, and a listing reads every project's tasks for an ID and a name the entries have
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

/// Each window's page's menu channel, and what its menu shows.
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

fn add<R: Runtime>(
    app: &AppHandle<R>,
    entries: &[MenuEntry],
    to: &dyn Fn(&dyn IsMenuItem<R>) -> tauri::Result<()>,
) -> tauri::Result<()> {
    for entry in entries {
        match entry {
            MenuEntry::Item {
                action,
                label,
                accelerator,
                checked: None,
            } => MenuItem::with_id(app, action.id(), label, true, accelerator.as_deref())
                .and_then(|item| to(&item))?,
            MenuEntry::Item {
                action,
                label,
                accelerator,
                checked: Some(on),
            } => CheckMenuItem::with_id(app, action.id(), label, true, *on, accelerator.as_deref())
                .and_then(|item| to(&item))?,
            MenuEntry::System { item } => to(&predefined(app, *item)?)?,
            MenuEntry::Separator => to(&PredefinedMenuItem::separator(app)?)?,
            MenuEntry::Submenu { label, entries } => {
                let submenu = Submenu::new(app, label, true)?;
                add(app, entries, &|item| submenu.append(item))?;
                to(&submenu)?;
            }
        }
    }
    Ok(())
}

fn predefined<R: Runtime>(
    app: &AppHandle<R>,
    item: SystemItem,
) -> tauri::Result<PredefinedMenuItem<R>> {
    use SystemItem as S;
    match item {
        S::Undo => PredefinedMenuItem::undo(app, None),
        S::Redo => PredefinedMenuItem::redo(app, None),
        S::Cut => PredefinedMenuItem::cut(app, None),
        S::Copy => PredefinedMenuItem::copy(app, None),
        S::Paste => PredefinedMenuItem::paste(app, None),
        S::SelectAll => PredefinedMenuItem::select_all(app, None),
        S::Services => PredefinedMenuItem::services(app, None),
        S::Hide => PredefinedMenuItem::hide(app, Some(&format!("Hide {APP_NAME}"))),
        S::HideOthers => PredefinedMenuItem::hide_others(app, None),
        S::ShowAll => PredefinedMenuItem::show_all(app, None),
        S::Minimize => PredefinedMenuItem::minimize(app, None),
        S::Zoom => PredefinedMenuItem::maximize(app, Some("Zoom")),
        S::Fullscreen => PredefinedMenuItem::fullscreen(app, None),
    }
}

/// The native menu of `menus`.
///
/// # Errors
/// When Tauri can't make an item (an accelerator it can't read).
pub fn build<R: Runtime>(app: &AppHandle<R>, menus: &[MenuDef]) -> tauri::Result<Menu<R>> {
    let bar = Menu::new(app)?;
    for def in menus {
        let submenu = if def.windows {
            Submenu::with_id(app, WINDOW_SUBMENU_ID, &def.label, true)?
        } else {
            Submenu::new(app, &def.label, true)?
        };
        add(app, &def.entries, &|item| submenu.append(item))?;
        bar.append(&submenu)?;
    }
    Ok(bar)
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
    // The bar is set by `bar.rs`, which the mock app can't run (it hides each window's menu off macOS)
    (changed && in_front).then(|| refresh(&app));
    Ok(())
}

#[cfg(test)]
mod tests;

/// What reads and writes a folder of its own, for real
#[cfg(test)]
mod integration_tests;

#[cfg(test)]
mod command_tests;
