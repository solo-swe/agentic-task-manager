//! atm over corridor (docs/remote-access-design.md §5.4, I39): `atm service`'s socket, on which corridor's bridge
//! hands over each call the app sends a remote project. Each `Call::Http` becomes a request to the server's own
//! router, in-process, as from the server's own page (its Host, Origin and session token filled in), so the routes
//! decide it with their checks, limits and `ETag`s, as the machine's user; its response goes back as `Reply::Http`.
//! A subscription (ATM-1048) is atm-lib's own subscription to the workspace, project or working copy it names, each
//! change told as an event. Nothing else answers on the socket. Where the socket is and what the server does about a file already there are
//! decided here; opening it is `corridor_socket`'s.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::home::is_platform_state_dir;
use atm_common::{Environment, PathText, ProjectId, WorkspaceId};
use atm_lib::{AtmRuntime, OnChange};
use atm_protocol::{
    Call, HttpBody, HttpHeader, HttpHeaders, HttpStatus, MAX_BODY, RemoteId, Reply, SOCKET,
    Subscription,
};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header;
use axum::response::Response;
use corridor::RemoteError;

use crate::{SESSION_HEADER, ServerFacts, serve_request};

/// The headers a call can't set: who the request is from, which the handler fills in as the server's own page sends
/// them, and the body's framing, which is the router's.
const FILLED_IN: [&str; 6] = [
    "host",
    "origin",
    SESSION_HEADER,
    "sec-fetch-site",
    "content-length",
    "transfer-encoding",
];

/// Where corridor's socket is in the home folder `home`: [`SOCKET`], its `~` that folder.
pub(crate) fn socket_path(home: &Path) -> PathBuf {
    home.join(SOCKET.trim_start_matches("~/"))
}

/// The socket a server serves, given its state folder and environment: under the user's home folder, for the
/// platform's state folder only, as the fixed path can't follow a moved one (a server with `ATM_STATE_DIR` set, a
/// test's, leaves it to the user's own). None without a home folder.
pub(crate) fn served_socket(state: &Path, environment: &dyn Environment) -> Option<PathBuf> {
    if !is_platform_state_dir(state, environment) {
        return None;
    }
    environment.home_folder().map(|home| socket_path(&home))
}

/// The socket of `runtime`'s server, whose facts are `served`, opened by `open` if it serves one
/// ([`served_socket`]) with a handler of its own: none when it serves none, or when `open` fails, with why on standard
/// error (the service's log), as a server without it still serves its port.
pub(crate) fn open_beside<S>(
    runtime: &AtmRuntime,
    served: &Arc<ServerFacts>,
    open: impl FnOnce(&Path, CorridorLink) -> std::io::Result<S>,
) -> Option<S> {
    let path = served_socket(runtime.config().state_dir(), runtime.environment().as_ref())?;
    let opened = open(&path, CorridorLink::new(Arc::clone(served)));
    opened
        .inspect_err(|why| eprintln!("atm: no socket at {}: {why}", path.shown()))
        .ok()
}

/// What is at the socket's path as a server starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SocketFile {
    Missing,
    /// A socket another process answers on
    Answering,
    /// A socket nothing answers on: a server's that stopped without removing it (a crash)
    Silent,
    /// Anything but a socket
    Other,
}

impl SocketFile {
    /// What is there, given whether the path is a socket (none when nothing is there) and, only for a socket,
    /// whether something answers on it.
    pub(crate) fn of(is_socket: Option<bool>, answering: impl FnOnce() -> bool) -> Self {
        match is_socket {
            None => Self::Missing,
            Some(false) => Self::Other,
            Some(true) if answering() => Self::Answering,
            Some(true) => Self::Silent,
        }
    }
}

/// What a server does about what it found at the socket's path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SocketPlan {
    Bind,
    /// Remove the stale socket, then bind
    ReplaceStale,
    /// Leave it alone and serve no socket, for the reason given
    Leave(&'static str),
}

impl SocketPlan {
    pub(crate) fn for_file(found: SocketFile) -> Self {
        match found {
            SocketFile::Missing => Self::Bind,
            SocketFile::Silent => Self::ReplaceStale,
            SocketFile::Answering => Self::Leave("another process answers on it"),
            SocketFile::Other => Self::Leave("a file that isn't a socket is in its place"),
        }
    }
}

/// The socket's handler: every call to the router of the server it is part of.
#[derive(Clone)]
pub(crate) struct CorridorLink {
    served: Arc<ServerFacts>,
}

impl CorridorLink {
    pub(crate) fn new(served: Arc<ServerFacts>) -> Self {
        Self { served }
    }

    /// `call`'s answer from the router: its response, or `bad_request` for a request the router can't be given, or
    /// `too_large` for a response over [`MAX_BODY`].
    pub(crate) async fn answer(&self, call: Call) -> Result<Reply, RemoteError> {
        let request = self.request(call)?;
        reply(serve_request(State(Arc::clone(&self.served)), request).await).await
    }

    /// atm-lib's own subscription to what `subscription` names (ATM-1048), telling `on_change` as the server's page's
    /// would be told: a project's only of what its page shows (ATM-767). Held for as long as it tells.
    ///
    /// # Errors
    /// A workspace or project the server doesn't list, an ID that isn't one, or one that can't be watched, as a
    /// `RemoteError` of atm's error kind (`not_found`, `invalid`, …).
    pub(crate) fn watch(
        &self,
        subscription: &Subscription,
        on_change: OnChange,
    ) -> Result<atm_lib::Subscription, RemoteError> {
        self.subscribed(subscription, on_change)
            .map_err(|e| RemoteError::new(error_kind(&e), e.to_string()))
    }

    fn subscribed(
        &self,
        subscription: &Subscription,
        on_change: OnChange,
    ) -> atm_common::Result<atm_lib::Subscription> {
        let workspaces = self.served.projects.workspaces();
        let workspace = |id: &RemoteId| workspaces.workspace(&WorkspaceId::parse(id.as_str())?);
        let member =
            |w: &RemoteId, p: &RemoteId| workspace(w)?.member(&ProjectId::parse(p.as_str())?);
        match subscription {
            Subscription::Workspace { workspace: w } => workspace(w)?.subscribe(on_change),
            Subscription::Project {
                workspace: w,
                project: p,
            } => member(w, p)?.subscribe(on_change),
            Subscription::WorkingCopy {
                workspace: w,
                project: p,
            } => member(w, p)?.subscribe_working_copy(on_change),
        }
    }

    /// `call` as the request the server's own page sends: to its Host, from its Origin, with its session token.
    fn request(&self, call: Call) -> Result<Request, RemoteError> {
        let Call::Http {
            method,
            path,
            headers,
            body,
        } = call;
        let host = format!("localhost:{}", self.served.identity.port);
        let mut request = Request::builder()
            .method(method.as_str())
            .uri(format!("/{path}"));
        for asked in headers.as_slice() {
            if !FILLED_IN
                .iter()
                .any(|n| asked.name().eq_ignore_ascii_case(n))
            {
                request = request.header(asked.name(), asked.value());
            }
        }
        request
            .header(header::HOST, &host)
            .header(header::ORIGIN, format!("http://{host}"))
            .header(SESSION_HEADER, &self.served.session)
            .body(Body::from(body.into_bytes()))
            .map_err(|e| RemoteError::new("bad_request", format!("not a request: {e}")))
    }
}

/// The code a `RemoteError` names an atm error by: its kind, as the app's commands name it.
fn error_kind(error: &atm_common::Error) -> &'static str {
    use atm_common::Error as E;
    match error {
        E::NotFound(_) => "not_found",
        E::Invalid(_) => "invalid",
        E::Refused(_) => "refused",
        E::TooLarge(_) => "too_large",
        E::Conflict(_) => "conflict",
        E::Failed { .. } => "failed",
    }
}

/// The router's `response` as a reply: a header that isn't text is left out.
async fn reply(response: Response) -> Result<Reply, RemoteError> {
    let internal = |e: atm_protocol::ProtocolError| RemoteError::new("internal", e.to_string());
    let status = HttpStatus::new(response.status().as_u16()).map_err(internal)?;
    let headers = response
        .headers()
        .iter()
        .filter_map(|(name, value)| HttpHeader::new(name.as_str(), value.to_str().ok()?).ok());
    let headers = HttpHeaders::new(headers.collect()).map_err(internal)?;
    let too_large = |_| RemoteError::new("too_large", "the response is larger than a call carries");
    let bytes = axum::body::to_bytes(response.into_body(), MAX_BODY)
        .await
        .map_err(too_large)?;
    let body = HttpBody::new(bytes.to_vec()).map_err(internal)?;
    Ok(Reply::Http {
        status,
        headers,
        body,
    })
}

#[cfg(test)]
mod tests;
