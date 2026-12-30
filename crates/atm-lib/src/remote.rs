use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use atm_common::{
    Error, Machine, MachineId, MachineOs, MachineRoute, ProjectId, Result, WorkspaceId,
};
use atm_db::subscription::{OnChange, Subscription};
use atm_protocol::{
    ACCEPT_ENCODING, ACCEPT_PIECES, CONTENT_ENCODING, Call, Event, GZIP, HttpBody, HttpHeader,
    HttpHeaders, HttpMethod, HttpStatus, PIECES, ProtocolError, RemoteId, Reply, RequestPath,
    gunzip,
};
use corridor::{Fix, Update, Versions};
use tokio::sync::watch;

mod corridor_client;
mod corridor_events;
mod corridor_opener;
#[cfg(any(test, feature = "memory"))]
mod fake;

pub use corridor_client::CorridorMachineLink;
pub use corridor_opener::CorridorOpener;
#[cfg(any(test, feature = "memory"))]
pub use fake::{FakeLinkOpener, FakeMachineLink};

/// The connection to one machine's `atm service`: it sends a REST request there and says how the connection is, as
/// the app's `remote_request` and its state events, and `atm machine`, use it.
pub trait MachineLink: Send + Sync {
    /// `call`'s reply from the machine's REST router, once it answers.
    ///
    /// # Errors
    /// corridor's, which [`call_failure`] puts in words for the user.
    fn request(
        &self,
        call: Call,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Reply, corridor::Error>> + Send + '_>>;

    /// Trust the host key the connection stopped on as unknown ([`LinkState::HostKeyUnknown`]), once the user confirmed
    /// its `fingerprint`, and connect again. corridor keeps it in its own `known_hosts`, never the user's.
    ///
    /// # Errors
    /// `InvalidInput` when no key with that fingerprint waits for the user; writing the key.
    fn trust_host_key<'a>(
        &'a self,
        fingerprint: &'a str,
    ) -> Pin<Box<dyn Future<Output = std::io::Result<()>> + Send + 'a>>;

    /// The connection's state now, telling each change.
    fn states(&self) -> watch::Receiver<LinkState>;

    /// The system the machine runs, as it said once connected (corridor's host information, ATM-1092); none while
    /// not connected, or for a system atm doesn't name.
    fn os(&self) -> Option<MachineOs>;

    /// Subscribe to what `subscription` names there (ATM-1048): its updates, until it ends or is dropped. corridor
    /// opens it again after a reconnect, telling [`Update::Resubscribed`] first.
    ///
    /// # Errors
    /// corridor's, for a client that can't open one (closed).
    fn subscribe(
        &self,
        subscription: atm_protocol::Subscription,
    ) -> std::result::Result<Box<dyn RemoteEvents>, corridor::Error>;
}

/// A subscription's updates from a machine, in order; dropping it ends it there.
pub trait RemoteEvents: Send {
    /// The next update, or none once the subscription has ended (the server ended or refused it).
    #[allow(
        clippy::type_complexity,
        reason = "corridor's answer, spelled out rather than an alias"
    )]
    fn next(
        &mut self,
    ) -> Pin<
        Box<
            dyn Future<Output = Option<std::result::Result<Update<Event>, corridor::Error>>>
                + Send
                + '_,
        >,
    >;
}

/// What a page shows of a machine's, to be told of each change to: one of its workspaces, a project in one, or that
/// project's working copy, by their IDs there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteWatch {
    Workspace(WorkspaceId),
    Project(WorkspaceId, ProjectId),
    WorkingCopy(WorkspaceId, ProjectId),
}

impl RemoteWatch {
    /// The subscription that carries it.
    ///
    /// # Errors
    /// None for the IDs atm makes, which the protocol's take; `Invalid` otherwise.
    pub fn subscription(&self) -> Result<atm_protocol::Subscription> {
        use atm_protocol::Subscription as S;
        Ok(match self {
            Self::Workspace(w) => S::Workspace {
                workspace: remote_id(w.as_str())?,
            },
            Self::Project(w, p) => S::Project {
                workspace: remote_id(w.as_str())?,
                project: remote_id(p.as_str())?,
            },
            Self::WorkingCopy(w, p) => S::WorkingCopy {
                workspace: remote_id(w.as_str())?,
                project: remote_id(p.as_str())?,
            },
        })
    }
}

fn remote_id(id: &str) -> Result<RemoteId> {
    RemoteId::new(id).map_err(|e| refusal(&e))
}

/// Call `on_change` at each update `events` tells, an event or a resubscription after a reconnect (events may have
/// been missed: the page reads again), on a task of the tokio runtime it is called in, until the subscription is
/// dropped (which ends it there) or the machine ends it. An update that can't be read tells nothing.
///
/// # Panics
/// Outside a tokio runtime.
pub fn tell_updates(mut events: Box<dyn RemoteEvents>, on_change: OnChange) -> Subscription {
    Subscription::new(TaskEnd::spawn(|open| async move {
        while let Some(update) = events.next().await {
            if update.is_ok() && !TaskEnd::while_open(&open, || on_change()) {
                return;
            }
        }
    }))
}

/// The runtime's way to reach a machine: it opens a machine's connection, which starts connecting in the background.
pub trait LinkOpener: Send + Sync {
    /// `machine`'s connection.
    ///
    /// # Errors
    /// `machine` can't be reached by this atm (a route it doesn't know, a port `ssh` isn't given), or its connection
    /// can't start.
    fn open(&self, machine: &Machine) -> Result<Arc<dyn MachineLink>>;
}

/// The runtime's machines' connections: each opened on first use by its opener, then kept, until its machine goes.
pub struct MachineLinks {
    opener: Arc<dyn LinkOpener>,
    open: Mutex<HashMap<MachineId, Arc<dyn MachineLink>>>,
}

impl MachineLinks {
    #[must_use]
    pub fn new(opener: Arc<dyn LinkOpener>) -> Self {
        Self {
            opener,
            open: Mutex::new(HashMap::new()),
        }
    }

    /// `machine`'s connection: the one opened already, else a new one, kept.
    ///
    /// # Errors
    /// The opener's.
    pub fn link(&self, machine: &Machine) -> Result<Arc<dyn MachineLink>> {
        let mut open = self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(link) = open.get(machine.id()) {
            return Ok(Arc::clone(link));
        }
        let link = self.opener.open(machine)?;
        open.insert(machine.id().clone(), Arc::clone(&link));
        Ok(link)
    }

    /// Close `machine`'s connection, once nothing holds it: whether there was one.
    pub fn forget(&self, machine: &MachineId) -> bool {
        let mut open = self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        open.remove(machine).is_some()
    }
}

/// Who should update, when the two sides' versions don't work together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum UpdateSide {
    /// This app (or this atm) is too old for the machine's
    ThisApp,
    /// atm on the machine is too old for this app
    Machine,
}

/// How a machine's connection is (docs/remote-projects-design.md §5.2). A page reads it as `{"kind": …, …fields}`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LinkState {
    /// Starting corridor's bridge there, waiting for it to answer
    Connecting,
    /// Installing corridor's bridge there: an upload's `sent` of `total` bytes (both 0 when the machine downloads it)
    Installing {
        attempt: u32,
        sent: u64,
        total: u64,
    },
    /// Waiting for the user to approve the login at `url` (a tailnet's check mode)
    AwaitingApproval {
        url: String,
    },
    Connected,
    /// Lost; trying again in `retry_in` seconds, for the reason given
    Reconnecting {
        retry_in: u64,
        why: String,
    },
    /// Not trying: the app said so (no network)
    Offline,
    /// Connected, but nothing answers at atm's socket there: `atm service` isn't running
    EndpointUnavailable,
    /// The two sides' versions don't work together: the protocol's here and there (atm's, or corridor's when it is
    /// corridor's that differ), to show (ATM-1060)
    VersionMismatch {
        update: UpdateSide,
        here: u32,
        there: u32,
    },
    /// A host key not seen before: the user confirms its fingerprint
    HostKeyUnknown {
        fingerprint: String,
    },
    /// The host key isn't the one trusted before: corridor never accepts it (ATM-1037)
    HostKeyChanged,
    /// The login was refused, for the reason `ssh` or the machine gave
    AuthFailed {
        reason: String,
    },
    /// corridor has no bridge for the machine's system (`uname -s`) and CPU (`uname -m`)
    UnsupportedPlatform {
        os: String,
        arch: String,
    },
    /// corridor's bridge couldn't be installed there, for the reason given
    InstallFailed {
        reason: String,
    },
    /// Stopped by something only the user can fix, in words
    Failed {
        message: String,
    },
}

impl LinkState {
    /// corridor's `state` as atm's, at `now` (a retry's time is told from it). Whether it is `connected` is the
    /// connection's to say (`remote/corridor_client.rs`), as only a connection makes that state (its host).
    #[must_use]
    pub fn of(state: &::corridor::State, connected: bool, now: tokio::time::Instant) -> Self {
        use ::corridor::State as S;
        match state {
            _ if connected => Self::Connected,
            S::Connecting | S::WaitingForRemoteSide | S::Connected(_) => Self::Connecting,
            S::Installing {
                attempt,
                sent,
                total,
                ..
            } => Self::Installing {
                attempt: *attempt,
                sent: *sent,
                total: *total,
            },
            S::AwaitingApproval { url } => Self::AwaitingApproval { url: url.clone() },
            S::Reconnecting { at, why, .. } => Self::Reconnecting {
                retry_in: at.saturating_duration_since(now).as_secs(),
                why: why.to_string(),
            },
            S::Offline => Self::Offline,
            S::Failed(error) => Self::failed(error),
        }
    }

    /// The state a connection stopped in on `error` (corridor's `Failed`).
    #[must_use]
    pub fn failed(error: &::corridor::Error) -> Self {
        use ::corridor::Error as E;
        match error {
            E::EndpointUnavailable { .. } => Self::EndpointUnavailable,
            E::VersionMismatch { fix, versions } => {
                let (Versions::App { client, remote } | Versions::Corridor { client, remote }) =
                    *versions;
                Self::VersionMismatch {
                    update: match fix {
                        Fix::UpdateClient => UpdateSide::ThisApp,
                        Fix::UpdateRemote => UpdateSide::Machine,
                    },
                    here: client,
                    there: remote,
                }
            }
            E::HostKeyUnknown { fingerprint } => Self::HostKeyUnknown {
                fingerprint: fingerprint.clone(),
            },
            E::HostKeyChanged => Self::HostKeyChanged,
            E::AuthFailed { reason } => Self::AuthFailed {
                reason: reason.clone(),
            },
            E::UnsupportedPlatform { os, arch } => Self::UnsupportedPlatform {
                os: os.clone(),
                arch: arch.clone(),
            },
            E::InstallFailed { reason } => Self::InstallFailed {
                reason: reason.clone(),
            },
            other => Self::Failed {
                message: other.to_string(),
            },
        }
    }

    /// What the page says of it for the machine called `machine`; nothing when connected.
    #[must_use]
    pub fn words(&self, machine: &str) -> Option<String> {
        Some(match self {
            Self::Connected => return None,
            Self::Connecting => format!("Connecting to {machine}…"),
            Self::Installing { .. } => format!("Installing corridor's bridge on {machine}…"),
            Self::AwaitingApproval { .. } => {
                format!("Approve the connection to {machine} in your browser")
            }
            Self::Reconnecting { retry_in: 0, .. } => format!("{machine} offline · retrying…"),
            Self::Reconnecting { retry_in, .. } => {
                format!("{machine} offline · retrying in {retry_in} s")
            }
            Self::Offline => format!("{machine} offline · waiting for the network"),
            Self::EndpointUnavailable => format!(
                "atm isn't running on {machine}: install atm there if it isn't, then run atm service start there \
                 (atm service install starts it at every login)"
            ),
            Self::VersionMismatch {
                update: UpdateSide::ThisApp,
                here,
                there,
            } => format!(
                "atm on {machine} is newer than this app's (its protocol version {there}, this app's {here}): update \
                 this app"
            ),
            Self::VersionMismatch {
                update: UpdateSide::Machine,
                here,
                there,
            } => format!(
                "atm on {machine} is older than this app's (its protocol version {there}, this app's {here}): update \
                 atm on {machine}"
            ),
            Self::HostKeyUnknown { fingerprint } => {
                format!(
                    "{machine}'s host key isn't known yet: confirm its fingerprint, {fingerprint}"
                )
            }
            Self::HostKeyChanged => format!(
                "{machine}'s host key changed since it was trusted: check with whoever runs it that it was \
                 reinstalled or its key replaced. atm won't connect until the old key is removed from atm's known \
                 hosts"
            ),
            Self::AuthFailed { reason } => format!(
                "{machine} refused the login ({reason}): set up an ssh key for it (ssh-copy-id) and check that ssh \
                 {machine} logs in without a password"
            ),
            Self::UnsupportedPlatform { os, arch } => format!(
                "{machine} runs {os} on {arch}, which corridor has no bridge for: it works with Linux and macOS"
            ),
            Self::InstallFailed { reason } => format!(
                "corridor's bridge couldn't be installed on {machine} ({reason}): check its disk space and that \
                 your home folder there can be written to"
            ),
            Self::Failed { message } => format!("{machine}: {message}"),
        })
    }
}

/// What a remote subscription's channel says: what it watches on `machine` changed, or may have while its connection
/// was lost (atm there opened it again), so the page reads it again.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct RemoteChangeNotice {
    pub machine: MachineId,
    /// The workspace there the subscription watches.
    pub workspace: WorkspaceId,
    /// The project there, for a project's or its working copy's subscription.
    pub project: Option<ProjectId>,
}

impl RemoteChangeNotice {
    /// The notice of a change to what `watch` names on `machine`.
    #[must_use]
    pub fn of(machine: &MachineId, watch: &RemoteWatch) -> Self {
        let (workspace, project) = match watch {
            RemoteWatch::Workspace(w) => (w.clone(), None),
            RemoteWatch::Project(w, p) | RemoteWatch::WorkingCopy(w, p) => {
                (w.clone(), Some(p.clone()))
            }
        };
        Self {
            machine: machine.clone(),
            workspace,
            project,
        }
    }
}

/// What a page is told of the connection while a machine is being added: its state and the words the dialog shows for
/// it, naming the machine as the user typed it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct ConnectionNotice {
    pub state: LinkState,
    pub words: Option<String>,
}

impl ConnectionNotice {
    /// The notice of a connection in `state`, its words naming the machine `name`.
    #[must_use]
    pub fn of(name: &str, state: LinkState) -> Self {
        Self {
            words: state.words(name),
            state,
        }
    }
}

/// What a machine's channel says: its connection's state (docs/remote-projects-design.md §5.2), and the words the page
/// shows for it (none once connected).
#[derive(Debug, Clone, PartialEq, serde::Serialize, specta::Type)]
pub struct MachineNotice {
    pub machine: MachineId,
    pub state: LinkState,
    pub words: Option<String>,
}

impl MachineNotice {
    /// The notice of `machine`'s connection in `state`, its words naming the machine as the user does (`name`).
    #[must_use]
    pub fn of(machine: &MachineId, name: &str, state: &LinkState) -> Self {
        Self {
            machine: machine.clone(),
            state: state.clone(),
            words: state.words(name),
        }
    }
}

/// A request for a remote project's route, as a front end's page makes it to `atm service` there: what a browser's
/// `fetch` would send, the path from the server's root (`api/v1/…`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteRequest {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl RemoteRequest {
    /// The call that carries it.
    ///
    /// # Errors
    /// `Invalid` for a method atm's routes don't answer, a path that isn't one from the server's root, or a header
    /// that can't be carried; `TooLarge` past the protocol's limits.
    pub fn call(self) -> Result<Call> {
        let method = match self.method.as_str() {
            "GET" => HttpMethod::Get,
            "HEAD" => HttpMethod::Head,
            "POST" => HttpMethod::Post,
            "PUT" => HttpMethod::Put,
            "PATCH" => HttpMethod::Patch,
            "DELETE" => HttpMethod::Delete,
            other => {
                return Err(Error::Invalid(format!(
                    "{other:?} isn't a method atm's routes answer"
                )));
            }
        };
        let mut headers = self
            .headers
            .into_iter()
            .filter(|(name, _)| {
                !name.eq_ignore_ascii_case(ACCEPT_ENCODING)
                    && !name.eq_ignore_ascii_case(ACCEPT_PIECES)
            })
            .map(|(name, value)| HttpHeader::new(name, value))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(|e| refusal(&e))?;
        headers.push(HttpHeader::new(ACCEPT_ENCODING, GZIP).map_err(|e| refusal(&e))?);
        headers.push(HttpHeader::new(ACCEPT_PIECES, PIECES).map_err(|e| refusal(&e))?);
        Ok(Call::Http {
            method,
            path: RequestPath::new(self.path).map_err(|e| refusal(&e))?,
            headers: HttpHeaders::new(headers).map_err(|e| refusal(&e))?,
            body: HttpBody::new(self.body).map_err(|e| refusal(&e))?,
        })
    }
}

fn refusal(error: &ProtocolError) -> Error {
    match error {
        ProtocolError::PathTooLong(_)
        | ProtocolError::TooManyHeaders { .. }
        | ProtocolError::BodyTooLarge(_) => Error::TooLarge(error.to_string()),
        _ => Error::Invalid(error.to_string()),
    }
}

/// What `atm service` on the machine answered: a browser's response, a refusal's status too, as the page's `fetch`
/// would get it, a gzipped body unzipped as a browser does.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct RemoteReply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl TryFrom<Reply> for RemoteReply {
    type Error = Error;

    /// # Errors
    /// As [`Self::of`]; `Failed` for a reply in pieces, which [`crate::Machines::request`] gathers first.
    fn try_from(reply: Reply) -> Result<Self> {
        match reply {
            Reply::Http {
                status,
                headers,
                body,
            } => Self::of(status, headers, body.into_bytes()),
            Reply::Pieces { .. } | Reply::Piece { .. } => Err(Error::failed(
                "the machine's answer: a piece of a reply, not a reply",
            )),
        }
    }
}

impl RemoteReply {
    /// The reply of `status`, `headers` and `body`, the body gathered from its pieces when it came in some.
    ///
    /// # Errors
    /// `Failed` for a body that says it is gzip and isn't, or unzips past `MAX_UNZIPPED`.
    pub fn of(status: HttpStatus, headers: HttpHeaders, body: Vec<u8>) -> Result<Self> {
        let zipped = headers.says_gzip();
        let body = if zipped {
            gunzip(&body).map_err(|e| Error::failed(format!("the machine's answer: {e}")))?
        } else {
            body
        };
        let headers = Vec::from(headers)
            .into_iter()
            .map(<(String, String)>::from)
            .filter(|(name, _)| !(zipped && name.eq_ignore_ascii_case(CONTENT_ENCODING)))
            .collect();
        Ok(Self {
            status: status.code(),
            headers,
            body,
        })
    }
}

/// corridor's states `theirs` as atm's, each read by `read`: a receiver of atm's, telling each of theirs until they
/// end, on a task of the tokio runtime it is called in.
///
/// # Panics
/// Outside a tokio runtime.
pub fn forwarded<T: Send + Sync + 'static>(
    mut theirs: watch::Receiver<T>,
    read: impl Fn(&T) -> LinkState + Send + 'static,
) -> watch::Receiver<LinkState> {
    let (tell, states) = watch::channel(read(&theirs.borrow_and_update()));
    tokio::spawn(async move {
        while theirs.changed().await.is_ok() {
            if tell.send(read(&theirs.borrow_and_update())).is_err() {
                break;
            }
        }
    });
    states
}

/// Tell `tell` a connection's state now, before this returns, and at each change `states` tells, on a task of the
/// tokio runtime it is called in, until the subscription is dropped (or the connection is, ending its states).
///
/// # Panics
/// Outside a tokio runtime (every front end runs one: the app's commands, `atm`'s serving).
pub fn tell_states(
    mut states: watch::Receiver<LinkState>,
    tell: impl Fn(LinkState) + Send + 'static,
) -> Subscription {
    tell(states.borrow_and_update().clone());
    Subscription::new(TaskEnd::spawn(|open| async move {
        while states.changed().await.is_ok() {
            let state = states.borrow_and_update().clone();
            if !TaskEnd::while_open(&open, || tell(state)) {
                return;
            }
        }
    }))
}

struct TaskEnd {
    task: tokio::task::JoinHandle<()>,
    open: Arc<Mutex<bool>>,
}

impl TaskEnd {
    fn spawn<F>(body: impl FnOnce(Arc<Mutex<bool>>) -> F) -> Self
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let open = Arc::new(Mutex::new(true));
        let task = tokio::spawn(body(Arc::clone(&open)));
        Self { task, open }
    }

    fn while_open(open: &Mutex<bool>, tell: impl FnOnce()) -> bool {
        let open = open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *open {
            tell();
        }
        *open
    }
}

impl Drop for TaskEnd {
    fn drop(&mut self) {
        *self
            .open
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
        self.task.abort();
    }
}

impl LinkState {
    /// Whether the connection stopped on something only the user can fix: it isn't trying again on its own.
    #[must_use]
    pub fn stopped(&self) -> bool {
        matches!(
            self,
            Self::EndpointUnavailable
                | Self::VersionMismatch { .. }
                | Self::HostKeyUnknown { .. }
                | Self::HostKeyChanged
                | Self::AuthFailed { .. }
                | Self::UnsupportedPlatform { .. }
                | Self::InstallFailed { .. }
                | Self::Failed { .. }
        )
    }

    fn underway(&self) -> bool {
        matches!(
            self,
            Self::Connected | Self::Connecting | Self::Installing { .. }
        )
    }
}

/// How long a call lost under a connection waits to be told why it stopped (corridor fails the call as it goes).
pub const LOSS_TOLD_WITHIN: std::time::Duration = std::time::Duration::from_secs(2);

/// The state of a connection `states` tells once a call was lost under it: the one it is in, unless that is still
/// underway, then the first one past it told `within` (or the one it is in then).
pub async fn after_loss(
    mut states: watch::Receiver<LinkState>,
    within: std::time::Duration,
) -> LinkState {
    if states.borrow_and_update().underway() {
        let _ = tokio::time::timeout(within, states.wait_for(|s| !s.underway())).await;
    }
    states.borrow().clone()
}

/// A call's failure on the machine called `machine` whose connection is `now` in that state: a call lost under a
/// connection that stopped is told in the words of why it stopped (ATM-1054: a changed host key, the login refused);
/// one lost while it goes on, in the words of what it is doing (ATM-1057: the machine not answering, the connection
/// still opening), never as corridor's *the link to the remote was lost*; any other as [`call_failure`] tells it.
#[must_use]
pub fn call_failure_in(machine: &str, error: &::corridor::Error, now: &LinkState) -> Error {
    use ::corridor::Error as E;
    if !matches!(error, E::LinkLost | E::Canceled) {
        return call_failure(machine, error);
    }
    Error::failed(match now {
        LinkState::Reconnecting { why, .. } => {
            format!("{machine} isn't answering ({why}): try again once it is back")
        }
        LinkState::Connecting | LinkState::Installing { .. } => format!(
            "{machine} isn't answering yet: its connection is still opening, try again in a moment"
        ),
        LinkState::Connected => {
            format!("{machine}'s connection dropped during the call and is back: try again")
        }
        other => other.words(machine).unwrap_or_else(|| error.to_string()),
    })
}

/// Why ssh couldn't open a machine's connection, from what it said (corridor's `why` when it retries): the step that
/// failed, so the user is told what to check (ATM-1060).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnreachedHost {
    /// The name doesn't resolve: no such host, or a `Host` entry that names none
    NotFound,
    /// The host answered, but nothing listens on its ssh port
    Refused,
    /// Nothing answered: the host is off, or not on this network
    NoAnswer,
}

impl UnreachedHost {
    /// What ssh's words `why` say failed, if they say: the messages of OpenSSH's own and of the systems' resolvers
    /// (glibc, macOS, Windows), matched case-blind as their wording varies. corridor's own *the bridge stopped
    /// answering* (it gives up before ssh's own timeout) is no answer too: on an address nothing answers at, it is
    /// what comes first.
    #[must_use]
    pub fn of(why: &str) -> Option<Self> {
        let why = why.to_ascii_lowercase();
        let any = |words: &[&str]| words.iter().any(|w| why.contains(w));
        if any(&[
            "could not resolve hostname",
            "name or service not known",
            "nodename nor servname",
            "no such host is known",
            "temporary failure in name resolution",
            "no address associated with hostname",
        ]) {
            Some(Self::NotFound)
        } else if any(&["connection refused"]) {
            Some(Self::Refused)
        } else if any(&[
            "timed out",
            "no route to host",
            "network is unreachable",
            "host is down",
            "stopped answering",
        ]) {
            Some(Self::NoAnswer)
        } else {
            None
        }
    }
}

/// The first connection to the machine called `machine` lost `error` while it was `now`: when it is retrying, the step
/// ssh failed at, said so with what to check (ATM-1060); else as [`call_failure_in`] tells it (a stopped connection's
/// reason: atm not running there, the login refused, …).
#[must_use]
pub fn first_connection_failure(
    machine: &str,
    error: &::corridor::Error,
    now: &LinkState,
) -> Error {
    let LinkState::Reconnecting { why, .. } = now else {
        return call_failure_in(machine, error, now);
    };
    Error::failed(match UnreachedHost::of(why) {
        Some(UnreachedHost::NotFound) => format!(
            "{machine} wasn't found ({why}): check its name, or the Host entry for it in ~/.ssh/config"
        ),
        Some(UnreachedHost::Refused) => format!(
            "{machine} refused the connection ({why}): check that ssh runs there, on the port you gave"
        ),
        Some(UnreachedHost::NoAnswer) => format!(
            "{machine} didn't answer ({why}): check that it is on and on your network (a VPN or tailnet you use \
             for it)"
        ),
        None => format!("{machine} couldn't be reached ({why})"),
    })
}

/// A call's failure on the machine called `machine`, as atm's error: the handler's refusal by its code (`too_large`,
/// `bad_request`), a request too large for corridor, else the words of the state it leaves the connection in.
#[must_use]
pub fn call_failure(machine: &str, error: &::corridor::Error) -> Error {
    use ::corridor::Error as E;
    match error {
        E::Remote(refused) if refused.code() == "too_large" => {
            Error::TooLarge(refused.message().into())
        }
        E::Remote(refused) if refused.code() == "bad_request" => {
            Error::Invalid(refused.message().into())
        }
        E::TooLarge => Error::TooLarge(format!("{error}")),
        other => Error::failed(
            LinkState::failed(other)
                .words(machine)
                .unwrap_or_else(|| other.to_string()),
        ),
    }
}

/// What `ssh` is given to reach `machine`: its host, as `user@host` with a user; on a port other than 22, an ssh URI
/// with it, `ssh://user@host:2222` (corridor 1.0 takes a port only in the destination, so the user's `~/.ssh/config`
/// still says the rest).
///
/// # Errors
/// `Refused` for a route this atm doesn't know.
pub fn ssh_destination(machine: &Machine) -> Result<String> {
    if machine.route() != Some(MachineRoute::Ssh) {
        return Err(Error::Refused(format!(
            "{} is reached by a route a newer atm knows: update atm",
            machine.name()
        )));
    }
    let host = machine.host().as_str();
    let user = machine.user().map(|user| format!("{}@", user.as_str()));
    let user = user.as_deref().unwrap_or("");
    Ok(match machine.port().map(std::num::NonZeroU16::get) {
        Some(port) if port != 22 && host.contains(':') => format!("ssh://{user}[{host}]:{port}"),
        Some(port) if port != 22 => format!("ssh://{user}{host}:{port}"),
        _ => format!("{user}{host}"),
    })
}

#[cfg(test)]
mod tests;
