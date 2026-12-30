use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::home::is_platform_state_dir;
use atm_common::{Environment, PathText, ProjectId, WorkspaceId};
use atm_lib::{AtmRuntime, OnChange};
use std::time::Instant;

use atm_protocol::{
    ACCEPT_ENCODING, ACCEPT_PIECES, CONTENT_ENCODING, Call, GZIP, HttpBody, HttpHeader,
    HttpHeaders, HttpStatus, MAX_BODY, MAX_UNZIPPED, PieceCount, RemoteId, Reply, SOCKET,
    Subscription,
};
use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::header;
use axum::response::Response;
use corridor::RemoteError;

use crate::{SESSION_HEADER, ServerFacts, serve_request};

mod shelf;

use shelf::PieceShelf;

const FILLED_IN: [&str; 8] = [
    "host",
    "origin",
    SESSION_HEADER,
    "sec-fetch-site",
    "content-length",
    "transfer-encoding",
    ACCEPT_ENCODING,
    ACCEPT_PIECES,
];

pub(crate) fn socket_path(home: &Path) -> PathBuf {
    home.join(SOCKET.trim_start_matches("~/"))
}

pub(crate) fn served_socket(state: &Path, environment: &dyn Environment) -> Option<PathBuf> {
    if !is_platform_state_dir(state, environment) {
        return None;
    }
    environment.home_folder().map(|home| socket_path(&home))
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SocketFile {
    Missing,
    Answering,
    Silent,
    Other,
}

impl SocketFile {
    pub(crate) fn of(is_socket: Option<bool>, answering: impl FnOnce() -> bool) -> Self {
        match is_socket {
            None => Self::Missing,
            Some(false) => Self::Other,
            Some(true) if answering() => Self::Answering,
            Some(true) => Self::Silent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SocketPlan {
    Bind,
    ReplaceStale,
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

#[derive(Clone)]
pub(crate) struct CorridorLink {
    served: Arc<ServerFacts>,
    shelf: Arc<PieceShelf>,
}

/// How a call asked for its reply: in gzip, and in pieces when too large for one message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ReplyForm {
    gzip: bool,
    pieces: bool,
}

impl CorridorLink {
    pub(crate) fn new(served: Arc<ServerFacts>) -> Self {
        Self {
            served,
            shelf: Arc::default(),
        }
    }

    pub(crate) async fn answer(&self, call: Call) -> Result<Reply, RemoteError> {
        let form = match &call {
            Call::Http { headers, .. } => ReplyForm {
                gzip: headers.asks_gzip(),
                pieces: headers.asks_pieces(),
            },
            Call::Piece { reply, index } => {
                return self
                    .shelf
                    .take(*reply, *index, Instant::now())
                    .map(|body| Reply::Piece { body })
                    .ok_or_else(|| {
                        RemoteError::new("not_found", "that piece is no longer kept: ask again")
                    });
            }
        };
        let request = self.request(call)?;
        let response = serve_request(State(Arc::clone(&self.served)), request).await;
        reply(response, form, &self.shelf, Instant::now()).await
    }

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

    fn request(&self, call: Call) -> Result<Request, RemoteError> {
        let Call::Http {
            method,
            path,
            headers,
            body,
        } = call
        else {
            return Err(RemoteError::new("bad_request", "a piece isn't a request"));
        };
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

/// The router's `response` as a reply, in the `form` its call asked for (ATM-1411): its body gzipped when asked and
/// the router left it uncoded; one too large for one message cut in pieces when asked, its later pieces kept on
/// `shelf`. Up to `MAX_UNZIPPED` read when either was asked, `MAX_BODY` otherwise.
async fn reply(
    response: Response,
    form: ReplyForm,
    shelf: &PieceShelf,
    now: Instant,
) -> Result<Reply, RemoteError> {
    let internal = |e: atm_protocol::ProtocolError| RemoteError::new("internal", e.to_string());
    let too_large = || RemoteError::new("too_large", "the response is larger than a call carries");
    let status = HttpStatus::new(response.status().as_u16()).map_err(internal)?;
    let mut headers: Vec<HttpHeader> = response
        .headers()
        .iter()
        .filter_map(|(name, value)| HttpHeader::new(name.as_str(), value.to_str().ok()?).ok())
        .collect();
    let zip = form.gzip && !HttpHeaders::new(headers.clone()).is_ok_and(|h| h.says_coding());
    let limit = if zip || form.pieces {
        MAX_UNZIPPED
    } else {
        MAX_BODY
    };
    let bytes = axum::body::to_bytes(response.into_body(), limit)
        .await
        .map_err(|_| too_large())?;
    let bytes = if zip {
        headers.retain(|h| {
            !h.name()
                .eq_ignore_ascii_case(header::CONTENT_LENGTH.as_str())
        });
        headers.push(HttpHeader::new(CONTENT_ENCODING, GZIP).map_err(internal)?);
        atm_protocol::gzip(&bytes).map_err(internal)?
    } else {
        bytes.to_vec()
    };
    let headers = HttpHeaders::new(headers).map_err(internal)?;
    if bytes.len() <= MAX_BODY {
        let body = HttpBody::new(bytes).map_err(internal)?;
        return Ok(Reply::Http {
            status,
            headers,
            body,
        });
    }
    if !form.pieces {
        return Err(too_large());
    }
    let mut cut = atm_protocol::pieces(&bytes).map_err(|_| too_large())?;
    let count = PieceCount::new(cut.len()).map_err(|_| too_large())?;
    let first = cut.remove(0);
    Ok(Reply::Pieces {
        status,
        headers,
        reply: shelf.keep(cut, now),
        count,
        first,
    })
}

#[cfg(test)]
mod tests;
