//! The app's windows come back as they were (T-518, docs/app-desktop-ui-design.md §7): each window's frame (its size
//! and place, maximized or not) and its tabs (their addresses, in order, and the active one). The app keeps them as
//! they change and writes them to `windows.json` in its own data folder; at the start it opens them again. Tauri's
//! window-state plugin keeps frames, not tabs, so this is the app's own.
//!
//! The file is the app's, but anything can write to it: every address in it is checked as a deep link is before a
//! page gets it, a frame off every screen is dropped, and a file atm can't read is ignored (a fresh start).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex;

use atm_common::WorkspaceId;
use serde::{Deserialize, Deserializer, Serialize};
use specta::Type;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, State, WebviewWindow};

use crate::commands::{AppError, AppState};
use crate::windows::{self, page_address};

/// The file, in the app's data folder.
pub const FILE: &str = "windows.json";
/// Its format's version.
const VERSION: u32 = 1;
/// At most this many windows come back…
const MAX_WINDOWS: usize = 20;
/// …each with at most this many tabs.
const MAX_TABS: usize = 50;
/// A frame smaller than this, or larger than that, is not one the app made.
const FRAME_SIZES: std::ops::RangeInclusive<u32> = 200..=20_000;
/// How much of a window's top-left corner must be on a screen for it to come back where it was.
const ON_SCREEN: i32 = 100;

/// Where a window with no pinned tab opens after a quit, in the tab-focused layout: New Tab (docs/tab-focused-layout-
/// design.md §5.4, §8.5)
const NEW_TAB: &str = "/new";

/// A window's tabs: their addresses, in order, and which is active; how many of the first ones are pinned, and whether
/// the others close when the app quits (ATM-808, docs/tab-focused-layout-design.md §5.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Tabs {
    /// Each tab's address, one of the dashboard's pages (`/projects/abc/list`)
    pub addresses: Vec<String>,
    /// The active tab's place in `addresses`
    pub active: u32,
    /// How many of the first tabs are pinned (the pinned tabs always come first); none in a file from before
    #[serde(default)]
    pub pinned: u32,
    /// Whether the tabs that aren't pinned close when the app quits: the tab-focused layout's, as Arc's do
    #[serde(default)]
    pub open_close_on_quit: bool,
    /// The workspace the window shows (ATM-842): its pinned tabs are the app's, shared by its windows, so a window may
    /// keep no open tab of its own. One that can't be a workspace's ID reads as none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::workspace_or_none"
    )]
    #[specta(type = Option<WorkspaceId>)]
    pub workspace: Option<WorkspaceId>,
    /// When a pinned tab is active: its place among `workspace`'s pinned (ATM-842)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_pinned: Option<u32>,
}

impl Tabs {
    /// These tabs, checked: only the dashboard's pages (each checked as a deep link is), at most `MAX_TABS`, the active
    /// one still active (else the first), the pinned ones those of the first `pinned` still there; none when no tab is
    /// left, unless the window names its workspace (ATM-842: its pinned tabs are the app's).
    #[must_use]
    pub fn checked(self) -> Option<Self> {
        let workspace = self.workspace;
        let mut addresses = Vec::new();
        let mut active = 0;
        let mut pinned = 0;
        for (at, address) in self.addresses.iter().enumerate() {
            if addresses.len() == MAX_TABS {
                break;
            }
            if let Some(address) = page_address(address) {
                let at = u32::try_from(at).ok();
                if at.is_some_and(|at| at == self.active) {
                    active = addresses.len();
                }
                if at.is_some_and(|at| at < self.pinned) {
                    pinned += 1;
                }
                addresses.push(address);
            }
        }
        (!addresses.is_empty() || workspace.is_some()).then(|| Self {
            addresses,
            active: u32::try_from(active).unwrap_or(0),
            pinned,
            open_close_on_quit: self.open_close_on_quit,
            active_pinned: self.active_pinned.filter(|_| workspace.is_some()),
            workspace,
        })
    }

    /// The tabs a window comes back with after a quit: all of them; where the open ones close on quit (tab-focused),
    /// only the pinned ones, the active one if it was pinned, else the first; with none pinned, one tab on New Tab. A
    /// Reload isn't a quit: it keeps them all (`Session::reloading`).
    #[must_use]
    pub fn after_quit(self) -> Self {
        if !self.open_close_on_quit {
            return self;
        }
        // A window of its workspace (ATM-842): its pinned tabs are the app's, so none of its own stays; the page shows
        // the workspace's pinned ones, or New Tab
        if self.workspace.is_some() && self.pinned == 0 {
            return Self {
                addresses: Vec::new(),
                active: 0,
                ..self
            };
        }
        let pinned = usize::try_from(self.pinned)
            .unwrap_or(usize::MAX)
            .min(self.addresses.len());
        if pinned == 0 {
            return Self {
                addresses: vec![NEW_TAB.to_owned()],
                active: 0,
                pinned: 0,
                open_close_on_quit: true,
                ..self
            };
        }
        let mut addresses = self.addresses;
        addresses.truncate(pinned);
        Self {
            active: if self.active < self.pinned {
                self.active
            } else {
                0
            },
            pinned: self.pinned.min(u32::try_from(pinned).unwrap_or(u32::MAX)),
            addresses,
            open_close_on_quit: true,
            ..self
        }
    }
}

/// Each workspace's pinned tabs, shared by the app's windows (ATM-842, docs/workspaces-sidebar-design.md §3): their
/// addresses, in order.
pub type Pins = BTreeMap<WorkspaceId, Vec<String>>;

/// The file's pinned tabs: a workspace that can't be a workspace's ID is left out.
fn pins_of_workspaces<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Pins>, D::Error> {
    let given = Option::<BTreeMap<String, Vec<String>>>::deserialize(deserializer)?;
    Ok(given.map(|pins| {
        pins.into_iter()
            .filter_map(|(w, addresses)| Some((WorkspaceId::parse(&w).ok()?, addresses)))
            .collect()
    }))
}

/// The workspace a page's address is in: its `/w/<w>`, else `default`.
fn workspace_of(address: &str) -> WorkspaceId {
    address
        .strip_prefix("/w/")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .and_then(|w| WorkspaceId::parse(w).ok())
        .unwrap_or_else(WorkspaceId::default_workspace)
}

/// A workspace's pinned tabs, checked as a window's are: the dashboard's pages, at most `MAX_TABS`.
fn checked_pins(addresses: &[String]) -> Vec<String> {
    addresses
        .iter()
        .filter_map(|a| page_address(a))
        .take(MAX_TABS)
        .collect()
}

/// A workspace's pinned tabs changed in a window: told to the others (ATM-842).
#[derive(Debug, Clone, Serialize, Type)]
pub struct PinsChange {
    pub workspace: WorkspaceId,
    pub addresses: Vec<String>,
}

/// A window's frame, in physical pixels: where its top-left corner is, the size of its content, and whether it is
/// maximized (then the rest is where it goes back to).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

/// A screen's place and size, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Frame {
    /// Whether the window's top-left corner (enough of it to grab) is on one of `screens`.
    #[must_use]
    pub fn on_screen(&self, screens: &[Screen]) -> bool {
        let inside = |s: &Screen| {
            let right = i64::from(s.x) + i64::from(s.width);
            let bottom = i64::from(s.y) + i64::from(s.height);
            i64::from(self.x) >= i64::from(s.x)
                && i64::from(self.y) >= i64::from(s.y)
                && i64::from(self.x) + i64::from(ON_SCREEN) <= right
                && i64::from(self.y) + i64::from(ON_SCREEN) <= bottom
        };
        screens.iter().any(inside)
    }
}

/// A window as it is kept: its tabs and its frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedWindow {
    pub tabs: Tabs,
    pub frame: Option<Frame>,
}

/// The file. `pins` (ATM-842): each workspace's pinned tabs; a file without them is an older one, whose windows' pinned
/// tabs become their workspace's.
#[derive(Debug, Serialize, Deserialize)]
struct SessionFile {
    version: u32,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "pins_of_workspaces"
    )]
    pins: Option<Pins>,
    windows: Vec<SavedWindow>,
}

/// What the file keeps: the workspaces' pinned tabs and the windows.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SessionContents {
    pub pins: Pins,
    pub windows: Vec<SavedWindow>,
}

/// What `text` (the file) keeps, checked: the windows' tabs (`Tabs::checked`), a frame only of a size the app makes, at
/// most `MAX_WINDOWS`; each workspace's pinned tabs (`checked_pins`). An older file's windows' pinned tabs move to the
/// workspace each one's address is in (ATM-842), the window keeping its open ones and which was active. Nothing for a
/// file atm can't read or of another version.
#[must_use]
pub fn read(text: &str) -> SessionContents {
    let Ok(saved) = serde_json::from_str::<SessionFile>(text) else {
        return SessionContents::default();
    };
    if saved.version != VERSION {
        return SessionContents::default();
    }
    let older = saved.pins.is_none();
    let mut pins: Pins = saved
        .pins
        .unwrap_or_default()
        .into_iter()
        .map(|(w, a)| (w, checked_pins(&a)))
        .filter(|(_, a)| !a.is_empty())
        .collect();
    let windows = saved
        .windows
        .into_iter()
        .filter_map(|w| {
            let tabs = w.tabs.checked()?;
            Some(SavedWindow {
                tabs: if older {
                    pins_apart(tabs, &mut pins)
                } else {
                    tabs
                },
                frame: w
                    .frame
                    .filter(|f| FRAME_SIZES.contains(&f.width) && FRAME_SIZES.contains(&f.height)),
            })
        })
        .take(MAX_WINDOWS)
        .collect();
    SessionContents { pins, windows }
}

/// An older file's window (ATM-842): its first `pinned` tabs join their workspaces' pinned ones (each once), and it
/// keeps its open ones, in the workspace its active tab was in, the active one where it now is. A window with none
/// pinned is as it was.
fn pins_apart(tabs: Tabs, pins: &mut Pins) -> Tabs {
    let pinned = usize::try_from(tabs.pinned)
        .unwrap_or(usize::MAX)
        .min(tabs.addresses.len());
    if pinned == 0 {
        return tabs;
    }
    let active = usize::try_from(tabs.active).unwrap_or(0);
    let workspace = workspace_of(tabs.addresses.get(active).map_or("/", String::as_str));
    let mut active_pinned = None;
    for (at, address) in tabs.addresses[..pinned].iter().enumerate() {
        let there = pins.entry(workspace_of(address)).or_default();
        if !there.contains(address) {
            there.push(address.clone());
        }
        if at == active {
            active_pinned = there
                .iter()
                .position(|a| a == address)
                .and_then(|p| u32::try_from(p).ok());
        }
    }
    Tabs {
        addresses: tabs.addresses[pinned..].to_vec(),
        active: u32::try_from(active.saturating_sub(pinned)).unwrap_or(0),
        pinned: 0,
        open_close_on_quit: tabs.open_close_on_quit,
        workspace: Some(workspace),
        active_pinned,
    }
}

/// The windows `text` (the file) keeps (`read`).
#[must_use]
pub fn parse(text: &str) -> Vec<SavedWindow> {
    read(text).windows
}

/// The file's text for `windows`, with no workspace's pinned tabs.
#[must_use]
pub fn text_of(windows: Vec<SavedWindow>) -> String {
    text_with(Pins::new(), windows)
}

/// The file's text for the workspaces' `pins` and `windows`.
#[must_use]
pub fn text_with(pins: Pins, windows: Vec<SavedWindow>) -> String {
    serde_json::to_string_pretty(&SessionFile {
        version: VERSION,
        pins: Some(pins),
        windows,
    })
    .unwrap_or_default()
}

/// The windows as they are now, and where they are kept.
#[derive(Default)]
pub struct Session {
    inner: Mutex<SessionStorage>,
    /// Held from taking the windows to the file being in place (ATM-677, audit A3): one write at a time, so two never
    /// share a partial file and the last taken is the last written
    writing: Mutex<()>,
}

#[derive(Default)]
struct SessionStorage {
    /// The file, once the app knows its data folder
    path: Option<PathBuf>,
    /// The windows kept, by label, in the order they opened: the open ones, and the last ones closed or there when the
    /// app quit
    order: Vec<String>,
    /// The windows open now
    open: HashSet<String>,
    /// Each window's tabs, as its page last said
    tabs: HashMap<String, Tabs>,
    /// Each window's frame, as it last moved or changed size
    frames: HashMap<String, Frame>,
    /// The windows being closed (by the user, or the page's last tab): gone for good once destroyed while another is
    /// open. The last one closed, and those destroyed without closing (the app quitting), are kept
    closing: HashSet<String>,
    /// The tabs each window comes back with, until its page asks
    restored: HashMap<String, Tabs>,
    /// Each workspace's pinned tabs, the app's windows' alike (ATM-842)
    pins: Pins,
    /// Each window's page's channel for another window's change to the pinned tabs
    pin_channels: HashMap<String, Channel<PinsChange>>,
}

impl Session {
    fn inner(&self) -> std::sync::MutexGuard<'_, SessionStorage> {
        crate::locked(&self.inner)
    }

    /// Keep the windows in `path`.
    pub fn keep_in(&self, path: PathBuf) {
        self.inner().path = Some(path);
    }

    /// `window` opened. The first after every window closed (macOS keeps the app running) starts again: the windows
    /// kept from before are forgotten.
    pub fn opened(&self, window: &str) {
        inner_opened(&mut self.inner(), window);
    }

    /// `window`'s page shows `tabs`. Whether that changed what is kept.
    pub fn show(&self, window: &str, tabs: Tabs) -> bool {
        let mut inner = self.inner();
        inner_opened(&mut inner, window);
        inner.tabs.insert(window.to_owned(), tabs.clone()) != Some(tabs)
    }

    /// `window` moved, changed size, or was maximized or restored. A maximized window keeps the frame it goes back
    /// to.
    pub fn framed(&self, window: &str, frame: Frame) {
        let mut inner = self.inner();
        let kept = match inner.frames.get(window) {
            Some(before) if frame.maximized => Frame {
                maximized: true,
                ..*before
            },
            _ => frame,
        };
        inner.frames.insert(window.to_owned(), kept);
    }

    /// `window` is being closed.
    pub fn closing(&self, window: &str) {
        self.inner().closing.insert(window.to_owned());
    }

    /// `window` is gone: forgotten when it was closed while another window is open; kept when it was the last one
    /// closed, or the app is quitting. Whether what is kept changed.
    pub fn destroyed(&self, window: &str) -> bool {
        let mut inner = self.inner();
        inner.open.remove(window);
        let closed = inner.closing.remove(window);
        if closed && !inner.open.is_empty() {
            forget(&mut inner, window);
        }
        closed
    }

    /// `window` comes back with `tabs`, for its page to ask.
    pub fn restore(&self, window: &str, tabs: Tabs) {
        self.inner().restored.insert(window.to_owned(), tabs);
    }

    /// The tabs `window` comes back with, once.
    pub fn restored(&self, window: &str) -> Option<Tabs> {
        self.inner().restored.remove(window)
    }

    /// `window`'s page loads again (Reload, ATM-584): it comes back with the tabs it shows now. Whether it had any
    /// (a page that never said what it shows comes back as a new window's does).
    pub fn reloading(&self, window: &str) -> bool {
        let mut inner = self.inner();
        let Some(tabs) = inner.tabs.get(window).cloned() else {
            return false;
        };
        inner.restored.insert(window.to_owned(), tabs);
        true
    }

    /// Each workspace's pinned tabs now (ATM-842).
    #[must_use]
    pub fn pins(&self) -> Pins {
        self.inner().pins.clone()
    }

    /// The workspaces' pinned tabs as the file kept them (at the start).
    pub fn keep_pins(&self, pins: Pins) {
        self.inner().pins = pins;
    }

    /// `window`'s page listens on `channel` for another window's change to the pinned tabs.
    pub fn listen_for_pins(&self, window: &str, channel: Channel<PinsChange>) {
        self.inner().pin_channels.insert(window.to_owned(), channel);
    }

    /// `window` changed `workspace`'s pinned tabs to `addresses` (checked: `checked_pins`): kept, and told to the other
    /// windows' pages. Whether that changed them.
    pub fn set_pins(&self, window: &str, workspace: &WorkspaceId, addresses: &[String]) -> bool {
        let addresses = checked_pins(addresses);
        let mut inner = self.inner();
        let before = inner.pins.get(workspace).cloned().unwrap_or_default();
        if before == addresses {
            return false;
        }
        if addresses.is_empty() {
            inner.pins.remove(workspace);
        } else {
            inner.pins.insert(workspace.clone(), addresses.clone());
        }
        let changed = PinsChange {
            workspace: workspace.clone(),
            addresses,
        };
        for (other, channel) in &inner.pin_channels {
            if other != window {
                let _ = channel.send(changed.clone());
            }
        }
        true
    }

    /// The windows to keep, in the order they opened: those whose page has said what it shows.
    #[must_use]
    pub fn saved(&self) -> Vec<SavedWindow> {
        let inner = self.inner();
        inner
            .order
            .iter()
            .filter_map(|w| {
                Some(SavedWindow {
                    tabs: inner.tabs.get(w)?.clone(),
                    frame: inner.frames.get(w).copied(),
                })
            })
            .collect()
    }

    /// Write the windows to the file (through a file beside it, so a crash leaves the old one); nothing before the app
    /// knows where.
    ///
    /// # Errors
    /// When the file can't be written.
    pub fn write(&self) -> std::io::Result<()> {
        let _writing = crate::locked(&self.writing);
        let Some(path) = self.inner().path.clone() else {
            return Ok(());
        };
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        atm_common::home::write_private_atomic(&path, &text_with(self.pins(), self.saved()))
    }
}

/// `window` is open: kept, in the order windows opened; the first after every window closed forgets those kept from
/// before.
fn inner_opened(inner: &mut SessionStorage, window: &str) {
    if inner.open.is_empty() {
        let gone: Vec<String> = inner
            .order
            .iter()
            .filter(|w| w.as_str() != window)
            .cloned()
            .collect();
        for w in gone {
            forget(inner, &w);
        }
    }
    inner.open.insert(window.to_owned());
    if !inner.order.iter().any(|w| w == window) {
        inner.order.push(window.to_owned());
    }
}

/// Forget `window`: it doesn't come back.
fn forget(inner: &mut SessionStorage, window: &str) {
    inner.order.retain(|w| w != window);
    inner.tabs.remove(window);
    inner.frames.remove(window);
    inner.restored.remove(window);
    inner.pin_channels.remove(window);
}

/// `window`'s frame now; none when Tauri can't say.
pub fn frame_of<R: Runtime>(window: &WebviewWindow<R>) -> Option<Frame> {
    let place = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(Frame {
        x: place.x,
        y: place.y,
        width: size.width,
        height: size.height,
        maximized: window.is_maximized().unwrap_or(false),
    })
}

/// Bring the windows back from the session file at `path` (at the start), which is kept there from then on: the first
/// in the main window, the others in new ones, each at its frame when that is on a screen, its tabs waiting for its
/// page; a frame is put back only on one of `screens`. A file that isn't there or can't be read brings back none.
pub fn restore<R: Runtime>(app: &AppHandle<R>, path: std::path::PathBuf, screens: &[Screen]) {
    let state = app.state::<AppState>();
    let session = state.session();
    let SessionContents {
        pins,
        windows: saved,
    } = std::fs::read_to_string(&path)
        .map(|text| read(&text))
        .unwrap_or_default();
    session.keep_in(path);
    session.keep_pins(pins);
    for (at, kept) in saved.into_iter().enumerate() {
        let window = if at == 0 {
            app.get_webview_window(windows::MAIN)
        } else {
            windows::build_window(app, &state.new_window_label()).ok()
        };
        let Some(window) = window else {
            continue;
        };
        let label = window.label().to_owned();
        // Tab-focused, a quit closed the open tabs (ATM-808)
        let tabs = kept.tabs.after_quit();
        session.opened(&label);
        session.restore(&label, tabs.clone());
        session.show(&label, tabs);
        if let Some(frame) = kept.frame.filter(|f| f.on_screen(screens)) {
            let _ = window.set_position(PhysicalPosition::new(frame.x, frame.y));
            let _ = window.set_size(PhysicalSize::new(frame.width, frame.height));
            session.framed(
                &label,
                Frame {
                    maximized: false,
                    ..frame
                },
            );
            if frame.maximized {
                let _ = window.maximize();
                session.framed(&label, frame);
            }
        }
    }
}

/// The calling window's page shows `tabs` (it says so whenever they change): kept for the next start.
///
/// # Errors
/// Tabs none of which is one of the dashboard's pages; a file that can't be written.
#[tauri::command]
#[specta::specta]
pub async fn save_tabs<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    tabs: Tabs,
) -> Result<(), AppError> {
    let tabs = tabs
        .checked()
        .ok_or_else(|| AppError::Invalid("no tab is one of the dashboard's pages".into()))?;
    if state.session().show(window.label(), tabs) {
        state.session().write()?;
    }
    Ok(())
}

/// The tabs the calling window comes back with (the app's start, or a Reload), once; none for a new window.
///
/// # Errors
/// None: a command with the app's state answers a result.
#[tauri::command]
#[specta::specta]
pub async fn restored_tabs<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
) -> Result<Option<Tabs>, AppError> {
    Ok(state.session().restored(window.label()))
}

/// Each workspace's pinned tabs, shared by the app's windows (ATM-842): their addresses, in order.
///
/// # Errors
/// None: a command with the app's state answers a result.
#[tauri::command]
#[specta::specta]
pub async fn pinned_tabs(state: State<'_, AppState>) -> Result<Pins, AppError> {
    Ok(state.session().pins())
}

/// The calling window changed `workspace`'s pinned tabs: kept for every window and the next start, and told to the
/// other windows' pages (ATM-842). Addresses that aren't the dashboard's pages are dropped.
///
/// # Errors
/// A file that can't be written.
#[tauri::command]
#[specta::specta]
pub async fn set_pinned_tabs<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    workspace: WorkspaceId,
    addresses: Vec<String>,
) -> Result<(), AppError> {
    if state
        .session()
        .set_pins(window.label(), &workspace, &addresses)
    {
        state.session().write()?;
    }
    Ok(())
}

/// The calling window's page listens on `channel` for another window's change to the pinned tabs (ATM-842).
///
/// # Errors
/// None: a command with the app's state answers a result.
#[tauri::command]
#[specta::specta]
pub async fn subscribe_pinned_tabs<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    channel: Channel<PinsChange>,
) -> Result<(), AppError> {
    state.session().listen_for_pins(window.label(), channel);
    Ok(())
}

/// The page the app's windows load, the one file the app serves for every address of the dashboard.
pub const PAGE: &str = "tasks-dashboard.html";

/// The calling window's address for loading its page again: the app's page at its root, whatever address the page is
/// at (a route the app has no file for, ATM-584), without its query or fragment.
fn page_url(mut url: tauri::Url) -> tauri::Url {
    url.set_path(&format!("/{PAGE}"));
    url.set_query(None);
    url.set_fragment(None);
    url
}

/// Reload the calling window (the menu's Reload, ATM-584): its page loads again from the app's page, not from the
/// address it is at, which names a route the app has no file for; it comes back with the tabs it shows now.
///
/// # Errors
/// Tauri can't say where the window is or load its page.
#[tauri::command]
#[specta::specta]
pub async fn reload_window<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    state.session().reloading(window.label());
    let url = window.url()?;
    Ok(window.navigate(page_url(url))?)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod command_tests;
