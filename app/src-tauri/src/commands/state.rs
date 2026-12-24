//! What every command shares (the app's state), their one error type, the filters and answers they take and give.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::badge::BadgeTracker;
use crate::links::Links;
use crate::menu::Menus;
use crate::quick_add::QuickAdd;
use crate::session::Session;
use atm_common::search::SearchText;
use atm_common::task_page::{ListCount, PageSize, TaskOrder, TaskPage};
use atm_common::{Collection, ProjectId, TaskId, WorkspaceId};
use atm_lib::query::Filters;
use atm_lib::{OnChange, Subscription, Workspaces};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::ipc::Channel;

/// A live subscription: the window whose page made it, and atm-lib's subscription.
struct LiveSubscription {
    window: String,
    /// Held only: it tells until it is dropped
    _subscription: Subscription,
}

/// What every command shares: the user's workspaces, opened when the app starts (and the atm they run in, with the
/// agents' harnesses), the live subscriptions (each its window's, T-511), the links for each window's page, and
/// which window is in front.
pub struct AppState {
    pub(super) workspaces: Workspaces,
    subscriptions: Mutex<HashMap<u32, LiveSubscription>>,
    next: AtomicU32,
    /// The deep links the app was opened with (T-459), and each new window's first page
    pub(super) links: Links,
    /// The window focused last
    front: Mutex<Option<String>>,
    /// The next `window-<n>`'s number
    next_window: AtomicU32,
    /// Each window's page's menu channel and what its menu shows (T-512)
    menus: Menus,
    /// The windows' frames and tabs, kept for the next start (T-518)
    session: Session,
    /// The needs-you counts seen last, for the notifications (T-520)
    needs_you: BadgeTracker,
    /// The quick add's system-wide shortcut, kept for the next start (ATM-1173)
    quick_add: QuickAdd,
}

impl AppState {
    /// The app's state on `workspaces`: its commands' now from their runtime's clock, the agents' harnesses theirs.
    #[must_use]
    pub fn new(workspaces: Workspaces) -> Self {
        Self {
            workspaces,
            subscriptions: Mutex::new(HashMap::new()),
            next: AtomicU32::new(1),
            links: Links::default(),
            front: Mutex::new(None),
            next_window: AtomicU32::new(1),
            menus: Menus::default(),
            session: Session::default(),
            needs_you: BadgeTracker::default(),
            quick_add: QuickAdd::default(),
        }
    }

    /// The quick add's shortcut.
    #[must_use]
    pub fn quick_add(&self) -> &QuickAdd {
        &self.quick_add
    }

    /// The needs-you counts seen last.
    #[must_use]
    pub fn needs_you(&self) -> &BadgeTracker {
        &self.needs_you
    }

    /// The windows as they are, kept for the next start.
    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Each window's menu channel and state.
    #[must_use]
    pub fn menus(&self) -> &Menus {
        &self.menus
    }

    /// A label for a new window, `window-<n>`, never one used before.
    #[must_use]
    pub fn new_window_label(&self) -> String {
        format!(
            "{}{}",
            crate::windows::PREFIX,
            self.next_window.fetch_add(1, Ordering::Relaxed)
        )
    }

    /// The window focused last, if it is still open.
    #[must_use]
    pub fn front(&self) -> Option<String> {
        crate::locked(&self.front).clone()
    }

    /// `window` came to the front.
    pub fn focused(&self, window: &str) {
        *crate::locked(&self.front) = Some(window.to_owned());
    }

    /// `window` closed: its subscriptions end, its links go nowhere, and it is no longer in front. How many
    /// subscriptions ended.
    pub fn window_closed(&self, window: &str) -> usize {
        self.links.forget(window);
        self.menus.forget(window);
        self.needs_you().forget(window);
        let mut front = crate::locked(&self.front);
        if front.as_deref() == Some(window) {
            *front = None;
        }
        drop(front);
        self.unwatch_window(window)
    }

    /// Its deep links.
    #[must_use]
    pub fn links(&self) -> &Links {
        &self.links
    }

    /// Its workspaces.
    #[must_use]
    pub fn workspaces(&self) -> &Workspaces {
        &self.workspaces
    }

    /// Subscribe for `window`'s page with `subscribe` (atm-lib's, a workspace's or a project's), sending `message` on
    /// `channel` on each change it tells (on the store's thread). The subscription's ID, for `unsubscribe`.
    pub(super) fn watch(
        &self,
        window: &str,
        subscribe: impl FnOnce(OnChange) -> atm_common::Result<Subscription>,
        channel: Channel<ChangeNotice>,
        message: ChangeNotice,
    ) -> Result<u32, AppError> {
        let subscription = subscribe(Arc::new(move || {
            let _ = channel.send(message.clone());
        }))?;
        Ok(self.keep(window, subscription))
    }

    /// Keep `subscription` (one that tells its own channel) as `window`'s page's, until `unsubscribe` or the window's
    /// end. Its ID.
    pub(super) fn keep(&self, window: &str, subscription: Subscription) -> u32 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        crate::locked(&self.subscriptions).insert(
            id,
            LiveSubscription {
                window: window.to_owned(),
                _subscription: subscription,
            },
        );
        id
    }

    /// End `window`'s subscription `id` (it stops when dropped); another window's stays. Whether there was one.
    pub(super) fn unwatch(&self, window: &str, id: u32) -> bool {
        let mut subscriptions = crate::locked(&self.subscriptions);
        if subscriptions.get(&id).is_some_and(|s| s.window == window) {
            subscriptions.remove(&id).is_some()
        } else {
            false
        }
    }

    /// End every subscription of `window`: its page is loading again (a reload, ⌘R) or the window closed, and the page
    /// that made them is gone without saying so (a channel to it doesn't fail, its messages only find no callback).
    /// Other windows' stay. How many ended.
    pub fn unwatch_window(&self, window: &str) -> usize {
        let mut subscriptions = crate::locked(&self.subscriptions);
        let before = subscriptions.len();
        subscriptions.retain(|_, s| s.window != window);
        let ended = before - subscriptions.len();
        drop(subscriptions);
        ended
    }
}

/// A command's error, as the UI sees it: atm's error kind, with its message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(tag = "kind", content = "message", rename_all = "snake_case")]
pub enum AppError {
    /// No such workspace, task, sprint, release, component or project.
    NotFound(String),
    /// The request itself is wrong.
    Invalid(String),
    /// It exists, but atm won't hand it out.
    Refused(String),
    /// Larger than atm hands out.
    TooLarge(String),
    /// Another holds it: a task claimed by another agent (ATM-664).
    Conflict(String),
    /// Anything else atm refuses or can't do.
    Failed(String),
}

impl From<atm_common::Error> for AppError {
    fn from(error: atm_common::Error) -> Self {
        use atm_common::Error as E;
        match error {
            E::NotFound(m) => Self::NotFound(m),
            E::Invalid(m) => Self::Invalid(m),
            E::Refused(m) => Self::Refused(m),
            E::TooLarge(m) => Self::TooLarge(m),
            E::Conflict(m) => Self::Conflict(m),
            E::Failed { message, .. } => Self::Failed(message),
        }
    }
}

/// What the window, a file or JSON failed at: an error atm can't do anything about (ATM-682: one mapping, not one per
/// call).
impl From<tauri::Error> for AppError {
    fn from(error: tauri::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

/// Which of a project's reviews are listed: the REST route's query parameters; what isn't given keeps everything.
#[derive(Debug, Clone, Default, Deserialize, Type)]
#[serde(default)]
pub struct ReviewFilters {
    /// Every word in the title, summary or comments.
    pub q: String,
    /// One of these statuses.
    pub status: Vec<String>,
    /// This author.
    pub author: Option<String>,
    /// This reviewer among them.
    pub reviewer: Option<String>,
    /// It reviews this task.
    pub task: Option<String>,
    /// On this branch.
    pub branch: Option<String>,
}

impl From<ReviewFilters> for atm_lib::review_pages::ReviewQuery {
    fn from(f: ReviewFilters) -> Self {
        Self {
            q: f.q,
            status: f.status,
            author: f.author,
            reviewer: f.reviewer,
            task: f.task,
            branch: f.branch,
        }
    }
}

/// What a project's tasks are filtered by: the REST route's query parameters (`atm task list`'s options); what isn't
/// given keeps everything.
#[derive(Debug, Clone, Default, Deserialize, Serialize, Type)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of `atm task list`'s flags
pub struct TaskFilters {
    /// Of this collection (ADR-019): the tasks when not given.
    pub collection: Collection,
    /// In these sprints.
    pub sprint: Vec<String>,
    /// In no sprint.
    pub backlog: bool,
    /// In these releases (ATM-1234: any of the values of each list, every list together).
    pub release: Vec<String>,
    /// In these components.
    pub component: Vec<String>,
    /// With these statuses.
    pub status: Vec<String>,
    /// Of these types.
    #[serde(rename = "type")]
    pub type_: Vec<String>,
    /// Of these priorities.
    pub priority: Vec<String>,
    /// At these stages.
    pub stage: Vec<String>,
    /// With any of these labels.
    pub label: Vec<String>,
    /// Worked on by these actors.
    pub agent: Vec<String>,
    /// Ready to start.
    pub ready: bool,
    /// Waiting on a dependency.
    pub blocked: bool,
    /// In an open pull request.
    pub in_pr: bool,
    /// Done together with the user.
    pub with_user: bool,
    /// With a question for the user (ATM-1240: the inbox's Waiting on you).
    pub question_for_you: bool,
    /// The archive's instead.
    pub archived: bool,
    /// Only the tasks of these IDs (ATM-1235: a key typed whole in the search box); none: every task.
    pub only: Vec<TaskId>,
    /// Whose name or description match this search, as `atm task list --search` takes it (ATM-1214); blank: none.
    pub search: Option<String>,
    /// In this order (ATM-1220): the store's when not given.
    pub sort: Option<TaskOrder>,
    /// From the page starting after this many: the first when not given.
    pub offset: Option<ListCount>,
    /// At most this many, 1 to 1,000: all when not given.
    pub limit: Option<u32>,
}

impl TryFrom<TaskFilters> for Filters {
    type Error = atm_common::Error;

    /// # Errors
    /// `Invalid` for a search that isn't one, or a limit out of 1 to 1,000.
    fn try_from(f: TaskFilters) -> atm_common::Result<Self> {
        let search = f
            .search
            .filter(|text| !text.trim().is_empty())
            .map(|text| SearchText::parse(&text))
            .transpose()?;
        Ok(Self {
            sprint: f.sprint,
            backlog: f.backlog,
            release: f.release,
            component: f.component,
            status: f.status,
            type_: f.type_,
            priority: f.priority,
            stage: f.stage,
            label: f.label,
            agent: f.agent,
            ready: f.ready,
            blocked: f.blocked,
            in_pr: f.in_pr,
            with_user: f.with_user,
            question_for_you: f.question_for_you,
            archived: f.archived,
            only: f.only,
            search,
            page: TaskPage {
                order: f.sort,
                start: f.offset.unwrap_or_default(),
                size: f.limit.map(PageSize::new).transpose()?,
            },
        })
    }
}

/// A file from a project (an image, a logo): its content type and bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct FileData {
    /// Its content type (`image/png`, …).
    pub content_type: String,
    /// Its bytes.
    pub data: Vec<u8>,
}

/// A reload's answer (ATM-768): its tag, what the answer depends on hashed as atm serve hashes its `ETag`, and the
/// answer, or none when the tag the page gave (`known`, the one it last got) still matches: the browser's `304`, so an
/// unchanged reload carries no body across.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
pub struct ReloadAnswer<T> {
    /// What the answer depends on, hashed: the page gives it back on its next reload.
    pub tag: String,
    /// The answer; none when the page has it already.
    pub body: Option<T>,
}

impl<T> ReloadAnswer<T> {
    /// The answer of what depends on `parts`: none when `known` is still its tag, else `body`'s, worked out only then.
    ///
    /// # Errors
    /// `body`'s.
    pub(super) fn of(
        known: Option<&str>,
        parts: &impl Serialize,
        body: impl FnOnce() -> Result<T, AppError>,
    ) -> Result<Self, AppError> {
        let digest = atm_common::sha1::sha1_hex(atm_common::json_text::to_json(parts).as_bytes());
        let tag = format!("\"{}\"", &digest[..16]);
        if known == Some(tag.as_str()) {
            return Ok(Self { tag, body: None });
        }
        Ok(Self {
            body: Some(body()?),
            tag,
        })
    }
}

/// What a subscription's channel says: something it watches changed, so the UI reads it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct ChangeNotice {
    /// The workspace the subscription watches.
    pub workspace: WorkspaceId,
    /// The project, for a project's subscription.
    pub project: Option<ProjectId>,
}
