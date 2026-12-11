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

/// Bring the windows back (at the start): the first in the main window, the others in new ones, each at its frame
/// when that is on a screen, its tabs waiting for its page.
pub fn restore<R: Runtime>(app: &AppHandle<R>) {
    let state = app.state::<AppState>();
    let session = state.session();
    let Ok(folder) = app.path().app_data_dir() else {
        return;
    };
    let path = folder.join(FILE);
    let SessionContents {
        pins,
        windows: saved,
    } = std::fs::read_to_string(&path)
        .map(|text| read(&text))
        .unwrap_or_default();
    session.keep_in(path);
    session.keep_pins(pins);
    let screens: Vec<Screen> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| Screen {
            x: m.position().x,
            y: m.position().y,
            width: m.size().width,
            height: m.size().height,
        })
        .collect();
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
        if let Some(frame) = kept.frame.filter(|f| f.on_screen(&screens)) {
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
mod tests {
    use super::*;

    fn tabs(addresses: &[&str], active: u32) -> Tabs {
        Tabs {
            addresses: addresses.iter().map(|a| (*a).to_owned()).collect(),
            active,
            pinned: 0,
            open_close_on_quit: false,
            workspace: None,
            active_pinned: None,
        }
    }

    /// A window's open tabs in `workspace` (ATM-842: its pinned ones are the app's), the active one pinned or not
    fn window_tabs(
        addresses: &[&str],
        active: u32,
        workspace: &str,
        active_pinned: Option<u32>,
        tab_focused: bool,
    ) -> Tabs {
        Tabs {
            workspace: Some(WorkspaceId::parse(workspace).unwrap()),
            active_pinned,
            open_close_on_quit: tab_focused,
            ..tabs(addresses, active)
        }
    }

    fn pins(of: &[(&str, &[&str])]) -> Pins {
        of.iter()
            .map(|(w, a)| {
                (
                    WorkspaceId::parse(w).unwrap(),
                    a.iter().map(|x| (*x).to_owned()).collect(),
                )
            })
            .collect()
    }

    /// ATM-842: an older file's pinned tabs become their workspaces' (each once, in order), each window keeping its open
    /// ones and which was active; a file with the pins reads them back; a pin that isn't a page, or a workspace that
    /// isn't one, is dropped
    #[test]
    fn an_older_files_pinned_tabs_become_their_workspaces() {
        let older = r#"{"version": 1, "windows": [
            {"tabs": {"addresses": ["/board", "/w/work/projects/a", "/projects/b", "/w/work/list"], "active": 3,
                      "pinned": 2, "open_close_on_quit": true}, "frame": null},
            {"tabs": {"addresses": ["/board", "/w/work/board"], "active": 0, "pinned": 2}, "frame": null},
            {"tabs": {"addresses": ["/projects/c"], "active": 0}, "frame": null}
        ]}"#;
        let kept = read(older);
        assert_eq!(
            kept.pins,
            pins(&[
                ("default", &["/board"]),
                ("work", &["/w/work/projects/a", "/w/work/board"])
            ])
        );
        assert_eq!(
            kept.windows
                .iter()
                .map(|w| w.tabs.clone())
                .collect::<Vec<_>>(),
            vec![
                // The open ones stay, the active one where it now is, in its workspace
                window_tabs(&["/projects/b", "/w/work/list"], 1, "work", None, true),
                // All pinned: none open, the active one its workspace's first pinned
                window_tabs(&[], 0, "default", Some(0), false),
                // None pinned: as it was
                tabs(&["/projects/c"], 0),
            ]
        );
        // Written with the pins, read back as they are
        let again = text_with(kept.pins.clone(), kept.windows.clone());
        assert_eq!(read(&again), kept);
        // A pin that isn't a page, and a workspace that isn't one, dropped
        let text = r#"{"version": 1, "pins": {"work": ["/board", "https://x.example"], ".bad": ["/board"]},
            "windows": []}"#;
        assert_eq!(read(text).pins, pins(&[("work", &["/board"])]));
    }

    /// ATM-842: tab-focused, a window of its workspace comes back after a quit with no open tab of its own (the page
    /// shows the workspace's pinned ones, or New Tab); a workspace that isn't one reads as none
    #[test]
    fn after_a_quit_a_window_of_its_workspace_keeps_no_open_tab() {
        let shown = window_tabs(&["/w/work/a", "/w/work/b"], 1, "work", None, true);
        assert_eq!(shown.after_quit(), window_tabs(&[], 0, "work", None, true));
        let pinned_active = window_tabs(&["/w/work/a"], 0, "work", Some(1), true);
        assert_eq!(
            pinned_active.after_quit(),
            window_tabs(&[], 0, "work", Some(1), true)
        );
        // Project-focused: all of them
        let project = window_tabs(&["/a"], 0, "default", None, false);
        assert_eq!(project.clone().after_quit(), project);
        // No open tab but its workspace: kept
        assert!(window_tabs(&[], 0, "work", None, true).checked().is_some());
        // A workspace that isn't one, or isn't text: none, the window kept by its tabs, dropped without any
        let read_tabs = |workspace: &str| {
            serde_json::from_str::<Tabs>(&format!(
                r#"{{"addresses": ["/board"], "active": 0, "workspace": {workspace}}}"#
            ))
            .unwrap()
        };
        assert_eq!(read_tabs(r#""../x""#).workspace, None);
        assert_eq!(read_tabs("7").workspace, None);
        assert_eq!(
            read_tabs(r#""work""#).workspace,
            Some(WorkspaceId::parse("work").unwrap())
        );
        assert_eq!(read_tabs(r#""../x""#).checked(), Some(tabs(&["/board"], 0)));
        let without_tabs: Tabs =
            serde_json::from_str(r#"{"addresses": [], "active": 0, "workspace": ".x"}"#).unwrap();
        assert_eq!(without_tabs.checked(), None);
        // active_pinned only with a workspace
        assert_eq!(
            Tabs {
                active_pinned: Some(2),
                ..tabs(&["/board"], 0)
            }
            .checked(),
            Some(tabs(&["/board"], 0))
        );
    }

    /// ATM-842: a window's change to a workspace's pinned tabs is kept and told to the other windows' pages, never back
    /// to its own; a change that changes nothing is told to none; a workspace that isn't one is refused
    #[test]
    fn a_change_to_the_pins_is_kept_and_told_to_the_other_windows() {
        let session = Session::default();
        let told = |label: &'static str, log: std::sync::Arc<Mutex<Vec<String>>>| {
            Channel::new(move |body| {
                let tauri::ipc::InvokeResponseBody::Json(text) = body else {
                    return Ok(());
                };
                crate::locked(&log).push(format!("{label}: {text}"));
                Ok(())
            })
        };
        let log = std::sync::Arc::new(Mutex::new(Vec::new()));
        session.listen_for_pins("main", told("main", log.clone()));
        session.listen_for_pins("w2", told("w2", log.clone()));
        let work = WorkspaceId::parse("work").unwrap();
        assert!(session.set_pins("main", &work, &["/w/work/board".into(), "nope".into()]));
        assert_eq!(session.pins(), pins(&[("work", &["/w/work/board"])]));
        assert!(
            !session.set_pins("main", &work, &["/w/work/board".into()]),
            "the same"
        );
        assert!(session.set_pins("w2", &work, &[]));
        assert_eq!(
            session.pins(),
            Pins::new(),
            "none left: the workspace's entry goes"
        );
        let log = crate::locked(&log).clone();
        assert_eq!(log.len(), 2, "{log:?}");
        assert!(
            log[0].starts_with("w2: ") && log[0].contains("/w/work/board"),
            "{log:?}"
        );
        assert!(
            log[1].starts_with("main: ") && log[1].contains("\"addresses\":[]"),
            "{log:?}"
        );
        // A window gone: told nothing more
        session.opened("w2");
        session.closing("w2");
        session.opened("main");
        assert!(session.destroyed("w2"));
        session.set_pins(
            "main",
            &WorkspaceId::parse("lab").unwrap(),
            &["/w/lab/board".into()],
        );
        assert_eq!(crate::locked(&session.inner).pin_channels.len(), 1);
    }

    /// `tabs`, the first `pinned` of them pinned, the open ones closing on quit (`tab-focused`) or not
    fn pinned_tabs(addresses: &[&str], active: u32, pinned: u32, tab_focused: bool) -> Tabs {
        Tabs {
            pinned,
            open_close_on_quit: tab_focused,
            ..tabs(addresses, active)
        }
    }

    /// ATM-808: the pinned ones are counted among the tabs that stay; a file from before has none and nothing closing
    #[test]
    fn pinned_tabs_are_counted_among_those_that_stay() {
        let kept = pinned_tabs(
            &["/board", "https://example.com", "/projects/a", "/new"],
            3,
            3,
            true,
        )
        .checked();
        assert_eq!(
            kept,
            Some(pinned_tabs(&["/board", "/projects/a", "/new"], 2, 2, true))
        );
        // More pinned than there are tabs: all of them
        assert_eq!(
            pinned_tabs(&["/board"], 0, 9, false).checked(),
            Some(pinned_tabs(&["/board"], 0, 1, false))
        );
        let old = r#"{"version": 1, "windows": [{"tabs": {"addresses": ["/board"], "active": 0}, "frame": null}]}"#;
        assert_eq!(parse(old)[0].tabs, tabs(&["/board"], 0));
        let windows = vec![SavedWindow {
            tabs: pinned_tabs(&["/board", "/projects/a"], 1, 1, true),
            frame: None,
        }];
        assert_eq!(parse(&text_of(windows.clone())), windows);
    }

    /// ATM-808 (docs/tab-focused-layout-design.md §5.4): tab-focused, a quit closes the open tabs: the pinned ones come
    /// back, the active one if it was pinned, else the first; with none pinned, New Tab. Project-focused, all come back
    #[test]
    fn after_a_quit_tab_focused_brings_back_only_the_pinned_tabs() {
        let cases = [
            (
                pinned_tabs(&["/a", "/b", "/c", "/d"], 1, 2, true),
                pinned_tabs(&["/a", "/b"], 1, 2, true),
                "the active one pinned",
            ),
            (
                pinned_tabs(&["/a", "/b", "/c"], 2, 2, true),
                pinned_tabs(&["/a", "/b"], 0, 2, true),
                "the active one open: the first",
            ),
            (
                pinned_tabs(&["/a", "/b"], 1, 0, true),
                pinned_tabs(&["/new"], 0, 0, true),
                "none pinned: New Tab",
            ),
            (
                pinned_tabs(&["/a", "/b"], 1, 2, true),
                pinned_tabs(&["/a", "/b"], 1, 2, true),
                "all pinned",
            ),
            (
                pinned_tabs(&["/a", "/b", "/c"], 2, 1, false),
                pinned_tabs(&["/a", "/b", "/c"], 2, 1, false),
                "project-focused: all of them",
            ),
        ];
        for (before, after, why) in cases {
            assert_eq!(before.after_quit(), after, "{why}");
        }
        assert_eq!(
            tabs(&["/new"], 0).checked(),
            Some(tabs(&["/new"], 0)),
            "New Tab is a page"
        );
    }

    /// A Reload isn't a quit: the open tabs stay
    #[test]
    fn a_reload_keeps_the_open_tabs_tab_focused_too() {
        let session = Session::default();
        let shown = pinned_tabs(&["/a", "/b", "/c"], 2, 1, true);
        session.show("main", shown.clone());
        assert!(session.reloading("main"));
        assert_eq!(session.restored("main"), Some(shown));
    }

    const FRAME: Frame = Frame {
        x: 40,
        y: 60,
        width: 1200,
        height: 800,
        maximized: false,
    };

    #[test]
    fn tabs_keep_only_the_dashboards_pages_and_their_active_one() {
        let kept = tabs(&["/projects/abc", "https://example.com", "/board"], 2).checked();
        assert_eq!(kept, Some(tabs(&["/projects/abc", "/board"], 1)));
        // The active one gone: the first is
        let kept = tabs(&["/projects/abc", "/api/v2/workspaces", "/board"], 1).checked();
        assert_eq!(kept, Some(tabs(&["/projects/abc", "/board"], 0)));
        // Out of range: the first
        assert_eq!(tabs(&["/board"], 7).checked(), Some(tabs(&["/board"], 0)));
        assert_eq!(tabs(&["/api/x", "//example.com"], 0).checked(), None);
        assert_eq!(tabs(&[], 0).checked(), None);
        let many: Vec<String> = (0..80).map(|n| format!("/projects/p{n}")).collect();
        let many = Tabs {
            addresses: many,
            active: 70,
            ..tabs(&[], 0)
        }
        .checked()
        .expect("tabs");
        assert_eq!((many.addresses.len(), many.active), (MAX_TABS, 0));
    }

    #[test]
    fn the_file_is_written_and_read_back() {
        let windows = vec![
            SavedWindow {
                tabs: tabs(&["/projects/abc/list?task=T-1", "/"], 1),
                frame: Some(FRAME),
            },
            SavedWindow {
                tabs: tabs(&["/w/work/board"], 0),
                frame: None,
            },
        ];
        assert_eq!(parse(&text_of(windows.clone())), windows);
    }

    #[test]
    fn a_bad_file_is_a_fresh_start_and_bad_entries_are_dropped() {
        for text in [
            "",
            "not json",
            "[]",
            r#"{"version": 2, "windows": []}"#,
            r#"{"windows": 3}"#,
        ] {
            assert_eq!(parse(text), Vec::new(), "{text}");
        }
        let text = r#"{"version": 1, "windows": [
            {"tabs": {"addresses": ["/projects/../api"], "active": 0}, "frame": null},
            {"tabs": {"addresses": ["/board", "atm://x"], "active": 0},
             "frame": {"x": 0, "y": 0, "width": 5, "height": 99999, "maximized": false}}
        ]}"#;
        assert_eq!(
            parse(text),
            vec![SavedWindow {
                tabs: tabs(&["/board"], 0),
                frame: None,
            }]
        );
        let many = text_of(
            (0..30)
                .map(|_| SavedWindow {
                    tabs: tabs(&["/board"], 0),
                    frame: None,
                })
                .collect(),
        );
        assert_eq!(parse(&many).len(), MAX_WINDOWS);
    }

    #[test]
    fn a_frame_comes_back_only_on_a_screen() {
        let screens = [
            Screen {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            Screen {
                x: -1440,
                y: 0,
                width: 1440,
                height: 900,
            },
        ];
        assert!(FRAME.on_screen(&screens));
        assert!(Frame { x: -1000, ..FRAME }.on_screen(&screens));
        assert!(
            !Frame { x: 1900, ..FRAME }.on_screen(&screens),
            "its corner off the right edge"
        );
        assert!(!Frame { y: 5000, ..FRAME }.on_screen(&screens));
        assert!(
            !Frame { x: -3000, ..FRAME }.on_screen(&screens),
            "a screen no longer there"
        );
        assert!(!FRAME.on_screen(&[]));
    }

    /// A frame of a size the app makes comes back, from `FRAME_SIZES`' first to its last; one pixel past either is
    /// dropped (the window still comes back, at the configuration's size)
    #[test]
    fn a_frame_comes_back_only_at_a_size_the_app_makes() {
        let file = |width: u32, height: u32| {
            text_of(vec![SavedWindow {
                tabs: tabs(&["/board"], 0),
                frame: Some(Frame {
                    width,
                    height,
                    ..FRAME
                }),
            }])
        };
        let (min, max) = (*FRAME_SIZES.start(), *FRAME_SIZES.end());
        for (width, height) in [(min, min), (max, max), (min, max)] {
            assert!(
                parse(&file(width, height))[0].frame.is_some(),
                "{width}×{height}"
            );
        }
        for (width, height) in [
            (min - 1, 800),
            (800, min - 1),
            (max + 1, 800),
            (800, max + 1),
        ] {
            let windows = parse(&file(width, height));
            assert_eq!(windows.len(), 1, "{width}×{height}");
            assert_eq!(windows[0].frame, None, "{width}×{height}");
        }
    }

    /// At most `MAX_WINDOWS` come back, counted among the windows that do: one with no tab left takes no place
    #[test]
    fn windows_without_a_tab_take_no_place_among_those_that_come_back() {
        let bad = (0..5).map(|_| SavedWindow {
            tabs: tabs(&["/api/x"], 0),
            frame: None,
        });
        let good = (0..MAX_WINDOWS).map(|n| SavedWindow {
            tabs: tabs(&[format!("/projects/p{n}").as_str()], 0),
            frame: None,
        });
        let parsed = parse(&text_of(bad.chain(good).collect()));
        assert_eq!(parsed.len(), MAX_WINDOWS);
        assert_eq!(parsed[0].tabs, tabs(&["/projects/p0"], 0));
    }

    /// Exactly `ON_SCREEN` pixels of the corner on a screen is enough; one fewer is off it. Far-off places don't
    /// overflow
    #[test]
    fn a_frame_is_on_a_screen_by_its_corners_last_pixels() {
        let screen = [Screen {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        }];
        let at = |x: i32, y: i32| Frame { x, y, ..FRAME }.on_screen(&screen);
        assert!(at(0, 0));
        assert!(at(1000 - ON_SCREEN, 800 - ON_SCREEN));
        assert!(!at(1000 - ON_SCREEN + 1, 0));
        assert!(!at(0, 800 - ON_SCREEN + 1));
        assert!(!at(-1, 0), "its corner left of the screen");
        assert!(!at(0, -1), "its corner above the screen");
        assert!(!at(i32::MAX, i32::MAX));
        assert!(!at(i32::MIN, i32::MIN));
    }

    /// A window's first frame, maximized, is kept as it is: there is no frame before it to go back to; restored, the
    /// new frame replaces the one kept
    #[test]
    fn a_frame_is_kept_as_the_window_last_had_it() {
        let session = Session::default();
        session.show("main", tabs(&["/"], 0));
        let maximized = Frame {
            maximized: true,
            ..FRAME
        };
        session.framed("main", maximized);
        assert_eq!(session.saved()[0].frame, Some(maximized));
        let restored = Frame { x: 5, ..FRAME };
        session.framed("main", restored);
        assert_eq!(session.saved()[0].frame, Some(restored));
    }

    /// A window opened twice is kept once; one whose page never said its tabs isn't kept; one destroyed that never
    /// opened changes nothing
    #[test]
    fn only_windows_whose_page_said_its_tabs_are_kept_each_once() {
        let session = Session::default();
        session.opened("main");
        session.opened("main");
        session.opened("window-1");
        session.framed("window-1", FRAME);
        assert!(session.show("main", tabs(&["/"], 0)));
        assert_eq!(session.saved().len(), 1, "window-1's page said nothing");
        assert!(!session.destroyed("window-9"));
        assert_eq!(session.saved().len(), 1);
        // Showing tabs opens the window, in order, if nothing said it had
        assert!(session.show("window-2", tabs(&["/board"], 0)));
        assert_eq!(session.saved()[1].tabs, tabs(&["/board"], 0));
        // Different tabs are a change
        assert!(session.show("main", tabs(&["/", "/board"], 1)));
    }

    /// A window forgotten (closed while others are open) takes the tabs it would have come back with
    #[test]
    fn a_window_closed_while_others_are_open_comes_back_with_nothing() {
        let session = Session::default();
        session.opened("main");
        session.opened("window-1");
        session.restore("window-1", tabs(&["/board"], 0));
        session.closing("window-1");
        assert!(session.destroyed("window-1"));
        assert_eq!(session.restored("window-1"), None);
    }

    #[test]
    fn windows_are_kept_in_order_until_closed_and_kept_when_the_app_quits() {
        let session = Session::default();
        session.opened("main");
        session.opened("window-1");
        session.opened("window-2");
        assert!(session.show("main", tabs(&["/"], 0)));
        assert!(
            !session.show("main", tabs(&["/"], 0)),
            "the same tabs again"
        );
        assert!(session.show("window-2", tabs(&["/board"], 0)));
        assert!(session.show("window-1", tabs(&["/projects/abc"], 0)));
        session.framed("window-1", FRAME);
        // Maximized: it keeps the frame it goes back to
        session.framed(
            "window-1",
            Frame {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                maximized: true,
            },
        );
        let saved = session.saved();
        assert_eq!(
            saved
                .iter()
                .map(|w| w.tabs.addresses[0].as_str())
                .collect::<Vec<_>>(),
            ["/", "/projects/abc", "/board"]
        );
        assert_eq!(
            saved[1].frame,
            Some(Frame {
                maximized: true,
                ..FRAME
            })
        );
        // Closed by the user while others are open: forgotten
        session.closing("window-2");
        assert!(session.destroyed("window-2"));
        assert_eq!(session.saved().len(), 2);
        // Destroyed as the app quits: kept
        assert!(!session.destroyed("window-1"));
        assert!(!session.destroyed("main"));
        assert_eq!(session.saved().len(), 2);
    }

    /// Hakan: closing the last window with its button is closing the app, so it comes back as after ⌘Q; a window
    /// opened after it (macOS keeps the app running) starts again
    #[test]
    fn the_last_window_closed_is_kept_until_another_opens() {
        let session = Session::default();
        session.opened("main");
        session.opened("window-1");
        session.show("main", tabs(&["/"], 0));
        session.show("window-1", tabs(&["/board", "/projects/abc"], 1));
        session.closing("main");
        assert!(session.destroyed("main"));
        session.closing("window-1");
        assert!(session.destroyed("window-1"));
        assert_eq!(
            session.saved(),
            vec![SavedWindow {
                tabs: tabs(&["/board", "/projects/abc"], 1),
                frame: None,
            }]
        );
        // A new window, the app still running: it alone is kept
        session.opened("window-2");
        session.show("window-2", tabs(&["/"], 0));
        assert_eq!(session.saved().len(), 1);
        assert_eq!(session.saved()[0].tabs, tabs(&["/"], 0));
    }

    #[test]
    fn a_window_comes_back_with_its_tabs_once() {
        let session = Session::default();
        session.restore("main", tabs(&["/board", "/"], 1));
        assert_eq!(session.restored("main"), Some(tabs(&["/board", "/"], 1)));
        assert_eq!(
            session.restored("main"),
            None,
            "the page loaded again by itself starts from its own"
        );
        assert_eq!(session.restored("window-1"), None);
    }

    /// ATM-584: a Reload brings the window back with the tabs it shows now, once; another window's are its own
    #[test]
    fn a_reloaded_window_comes_back_with_the_tabs_it_shows_now() {
        let session = Session::default();
        session.show("main", tabs(&["/board", "/projects/p1/list"], 1));
        session.show("window-1", tabs(&["/"], 0));
        assert!(session.reloading("main"));
        assert_eq!(
            session.restored("main"),
            Some(tabs(&["/board", "/projects/p1/list"], 1))
        );
        assert_eq!(session.restored("main"), None, "once");
        assert_eq!(session.restored("window-1"), None, "not reloaded");
        // A page that never said what it shows comes back as a new window's does
        assert!(!session.reloading("window-2"));
        assert_eq!(session.restored("window-2"), None);
        // What it shows still goes in the file, the reload changing nothing there
        assert_eq!(session.saved().len(), 2);
    }

    #[test]
    fn a_reload_loads_the_apps_page_at_its_root_whatever_the_address() {
        for (at, page) in [
            (
                "tauri://localhost/projects/p1/list?task=ATM-1#x",
                "tauri://localhost/tasks-dashboard.html",
            ),
            (
                "http://tauri.localhost/projects/p1/reviews/CR-7",
                "http://tauri.localhost/tasks-dashboard.html",
            ),
            (
                "tauri://localhost/tasks-dashboard.html",
                "tauri://localhost/tasks-dashboard.html",
            ),
            (
                "http://localhost:5173/board",
                "http://localhost:5173/tasks-dashboard.html",
            ),
        ] {
            let url = tauri::Url::parse(at).expect("an address");
            assert_eq!(page_url(url).as_str(), page, "{at}");
        }
    }

    /// The session's file, written for real
    mod integration_tests {
        use super::*;

        #[test]
        fn a_file_that_cant_be_written_is_an_error() {
            let folder =
                std::env::temp_dir().join(format!("atm-app-session-dir-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            // The file's place is a folder
            std::fs::create_dir_all(folder.join(FILE)).expect("a folder in the file's place");
            let session = Session::default();
            session.show("main", tabs(&["/board"], 0));
            session.keep_in(folder.join(FILE));
            assert!(session.write().is_err());
            std::fs::remove_dir_all(&folder).expect("clean up");
        }

        #[test]
        fn the_file_is_written_where_the_app_keeps_it() {
            let folder =
                std::env::temp_dir().join(format!("atm-app-session-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            let session = Session::default();
            session.show("main", tabs(&["/board"], 0));
            session.write().expect("nowhere yet: nothing written");
            session.keep_in(folder.join(FILE));
            session.write().expect("written");
            let text = std::fs::read_to_string(folder.join(FILE)).expect("the file");
            assert_eq!(parse(&text), session.saved());
            assert_eq!(
                std::fs::read_dir(&folder).expect("the folder").count(),
                1,
                "no partial file is left"
            );
            std::fs::remove_dir_all(&folder).expect("clean up");
        }

        /// ATM-677, audit A3: writes from several threads at once (windows moving, a page saying its tabs) each succeed,
        /// and the file is whole, the windows as they are now
        #[test]
        fn writes_at_once_each_succeed_and_leave_the_file_whole() {
            let folder =
                std::env::temp_dir().join(format!("atm-app-session-race-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            let session = Session::default();
            session.keep_in(folder.join(FILE));
            std::thread::scope(|scope| {
                for n in 0..8 {
                    let session = &session;
                    scope.spawn(move || {
                        for _ in 0..10 {
                            session.show(&format!("w{n}"), tabs(&["/board"], 0));
                            session.write().expect("written");
                        }
                    });
                }
            });
            let text = std::fs::read_to_string(folder.join(FILE)).expect("the file");
            assert_eq!(parse(&text), session.saved());
            assert_eq!(std::fs::read_dir(&folder).expect("the folder").count(), 1);
            std::fs::remove_dir_all(&folder).expect("clean up");
        }
    }
}
