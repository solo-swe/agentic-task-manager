//! The app's deep links (T-459): `atm://projects/<id>[/<tab>]?task=…&doc=…` (and `atm://w/<w>/…`, `atm://board`, …)
//! open the app at that page. A link is only ever an address for the dashboard's own router: its path and query,
//! checked here and parsed by the page's address code (`dashboard/src/lib/address.ts`), never fetched or run. macOS
//! hands the app its links (`RunEvent::Opened`; the scheme is in `Info.plist`); the page gets them on a channel
//! (`subscribe_links`), and a link that started the app waits for it.

use std::collections::HashMap;
use std::sync::Mutex;

use atm_common::MachineId;
use tauri::ipc::Channel;

/// The scheme the app registers.
pub const SCHEME: &str = "atm";
/// A link longer than this is refused: no page's address comes near it.
const MAX_LINK: usize = 4096;
/// The first part of a page's path: the dashboard's pages (`docs/multi-project-api.md` §2.7; All's `list` and the
/// new tab, `new`, ATM-751; All's `timeline`, ATM-818; the Workspaces screen, `workspaces`, ATM-844).
const PAGES: [&str; 10] = [
    "projects",
    "board",
    "list",
    "progress",
    "agents",
    "timeline",
    "reviews",
    "new",
    "workspaces",
    "w",
];

/// Whether `segment` names a remote project as a page's path does (`<id>@<machine>`, ATM-1040): one `@`, an ID before
/// it and a machine's ID after it.
fn remote_project(segment: &str) -> bool {
    segment
        .split_once('@')
        .is_some_and(|(id, machine)| !id.is_empty() && MachineId::parse(machine).is_ok())
}

/// The dashboard address an `atm://` link opens (`/projects/abc/list?task=T-1`), or none for anything else: another
/// scheme, a path that isn't one of the dashboard's pages, `.` or `..` segments, a fragment, characters an address
/// doesn't hold.
#[must_use]
pub fn link_address(link: &str) -> Option<String> {
    if link.len() > MAX_LINK {
        return None;
    }
    let rest = link.strip_prefix(SCHEME)?.strip_prefix("://")?;
    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };
    let path = path.trim_end_matches('/');
    let safe = |text: &str, extra: &[u8]| {
        text.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~%".contains(&b) || extra.contains(&b))
    };
    let segments: Vec<&str> = path.split('/').collect();
    let page = segments.first().copied().unwrap_or_default();
    // A project's segment, the one that may name a remote project (`<id>@<machine>`, ATM-1040); `@` nowhere else
    let project_at = match segments.as_slice() {
        ["projects", ..] => Some(1),
        ["w", _, "projects", ..] => Some(3),
        _ => None,
    };
    let at_signs = segments
        .iter()
        .enumerate()
        .all(|(i, s)| !s.contains('@') || (Some(i) == project_at && remote_project(s)));
    let ok = (path.is_empty() || PAGES.contains(&page))
        && segments
            .iter()
            .all(|s| (path.is_empty() || !s.is_empty()) && *s != "." && *s != "..")
        && safe(path, b"/@")
        && at_signs
        && query.is_none_or(|q| safe(q, b"=&+,:/@"));
    ok.then(|| match query {
        Some(query) if !query.is_empty() => format!("/{path}?{query}"),
        _ => format!("/{path}"),
    })
}

/// The addresses that reach each window's page (T-511): on its channel once it has subscribed, the last one kept for
/// it until then (a link that started the app, a new window's first page).
#[derive(Default)]
pub struct Links {
    inner: Mutex<LinkChannels>,
}

#[derive(Default)]
struct LinkChannels {
    /// Each window's page's channel, by the window's label
    channels: HashMap<String, Channel<String>>,
    /// The address waiting for each window's page
    waiting: HashMap<String, String>,
}

impl Links {
    fn inner(&self) -> std::sync::MutexGuard<'_, LinkChannels> {
        crate::locked(&self.inner)
    }

    /// A link the app was opened with, for `window`'s page: sent now, or kept for it. Whether it was a link the app
    /// opens.
    pub fn open(&self, window: &str, link: &str) -> bool {
        let Some(address) = link_address(link) else {
            return false;
        };
        self.send(window, address);
        true
    }

    /// An address (already checked) for `window`'s page: sent now, or kept until it subscribes.
    pub fn send(&self, window: &str, address: String) {
        let mut inner = self.inner();
        let sent = inner
            .channels
            .get(window)
            .is_some_and(|channel| channel.send(address.clone()).is_ok());
        if !sent {
            inner.waiting.insert(window.to_owned(), address);
        }
    }

    /// `window`'s page subscribes: its later addresses go to `channel`; the one waiting for it, if any, is the answer.
    pub fn subscribe(&self, window: &str, channel: Channel<String>) -> Option<String> {
        let mut inner = self.inner();
        inner.channels.insert(window.to_owned(), channel);
        inner.waiting.remove(window)
    }

    /// `window`'s page started loading (a reload, ATM-677, audit A8): the old page's channel is dropped, so an address
    /// sent before the new page subscribes waits for it rather than going to a page that is gone. What already waits
    /// stays.
    pub fn page_started(&self, window: &str) {
        self.inner().channels.remove(window);
    }

    /// `window` closed: nothing more goes to it.
    pub fn forget(&self, window: &str) {
        let mut inner = self.inner();
        inner.channels.remove(window);
        inner.waiting.remove(window);
    }
}

#[cfg(test)]
mod tests;
