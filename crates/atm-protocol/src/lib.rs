//! atm's protocol over corridor (docs/remote-access-design.md §5.4): the app sends a remote project's REST requests
//! through corridor to `atm service` on the development server, which hands each to its REST router in-process and
//! sends back the response. The routes stay the one implementation, with their checks, limits and `ETag`s; this crate
//! only carries them. A subscription (ATM-1048) names what a page shows there, and its events say only that it
//! changed: the page reads it again through the routes.
//!
//! Every value is checked as it is made and as it is read off the wire (`try_from`), so a call that reaches the
//! server's handler is one the router can be given, and fits in one corridor message.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use corridor::{Endpoint, Protocol};
use serde::{Deserialize, Serialize};

mod gzip;
mod pieces;
#[cfg(test)]
mod tests;

pub use gzip::{ACCEPT_ENCODING, CONTENT_ENCODING, GZIP, MAX_UNZIPPED, gunzip, gzip};
pub use pieces::{ACCEPT_PIECES, MAX_PIECES, PIECES, PieceCount, PieceIndex, ReplyKey, pieces};

/// Where `atm service` listens for corridor's bridge on a Linux or macOS server: a fixed path under the SSH user's
/// home, as corridor names it before it knows the server's platform, in a folder of its own outside atm's state folder
/// (which differs by platform and can be moved). The service makes the folder owner-only (ATM-1033).
pub const SOCKET: &str = "~/.local/share/atm/corridor.sock";

/// The largest message corridor carries (its frames' limit, 4 MiB): a call or a reply, encoded, stays under it.
pub const CORRIDOR_MESSAGE_LIMIT: usize = 4 * 1024 * 1024;

/// The largest body a request or a response carries: with base64's third more, and the largest headers and path,
/// the message stays under corridor's limit, with room for the JSON around them. The routes' own limits are lower
/// (a request body); a response over it is the server handler's to refuse (ATM-1033).
pub const MAX_BODY: usize = 3 * 1024 * 1024 - 128 * 1024;

/// The most headers a request or a response carries, and their names and values together at most.
pub const MAX_HEADERS: usize = 100;
pub const MAX_HEADER_BYTES: usize = 64 * 1024;

/// The longest path a request names, its query included.
pub const MAX_PATH: usize = 8 * 1024;

/// atm's protocol, which both the app's corridor client and `atm service`'s socket are typed by.
pub struct AtmProtocol;

impl Protocol for AtmProtocol {
    type Call = Call;
    type Reply = Reply;
    type Subscribe = Subscription;
    type Event = Event;

    const NAME: &'static str = "atm";
    const VERSION: u32 = 1;
    const COMPATIBLE: u32 = 1;
    const ENDPOINT: Endpoint = Endpoint::unix(SOCKET);
}

/// A call with one answer: an HTTP request for `atm service`'s REST router.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Call {
    Http {
        method: HttpMethod,
        path: RequestPath,
        headers: HttpHeaders,
        body: HttpBody,
    },
    /// A later piece of a reply that came in pieces ([`Reply::Pieces`]).
    Piece { reply: ReplyKey, index: PieceIndex },
}

/// The router's response to a call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Http {
        status: HttpStatus,
        headers: HttpHeaders,
        body: HttpBody,
    },
    /// A response too large for one message, to a call that asked for pieces ([`ACCEPT_PIECES`]): its first piece,
    /// the others kept under `reply` for the caller to fetch, each with a [`Call::Piece`].
    Pieces {
        status: HttpStatus,
        headers: HttpHeaders,
        reply: ReplyKey,
        count: PieceCount,
        first: HttpBody,
    },
    /// A later piece, as a [`Call::Piece`] asked.
    Piece { body: HttpBody },
}

/// What a page in the app shows of the server's, to be told of each change to (ATM-1048): the server's own
/// subscription to it, as its page's in a browser. Each names its workspace and project as the server lists them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Subscription {
    /// A workspace: its list of projects and each one's data.
    Workspace { workspace: RemoteId },
    /// One project's data: its tasks, reviews, inbox and documents, as its page shows them.
    Project {
        workspace: RemoteId,
        project: RemoteId,
    },
    /// One project's working copy, as a live review shows it.
    WorkingCopy {
        workspace: RemoteId,
        project: RemoteId,
    },
}

/// What a subscription tells: what it watches changed, so the page asks the routes again, with its `ETag`s. It
/// carries none of the data, as the app's own `ChangeNotice` doesn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Changed,
}

/// The longest workspace or project ID a subscription names.
pub const MAX_ID: usize = 128;

/// A workspace's or project's ID as the server lists it: ASCII letters, digits, `-`, `_` and `.`, at most [`MAX_ID`]
/// long, so every one atm makes is carried. It names, never reaches, a file: which ones exist is the server's to say.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RemoteId(String);

impl RemoteId {
    /// # Errors
    /// An empty ID, one over [`MAX_ID`], or one with another character (`ProtocolError::Id`).
    pub fn new(id: impl Into<String>) -> Result<Self, ProtocolError> {
        let id = id.into();
        let allowed = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        let fits = !id.is_empty() && id.len() <= MAX_ID && id.chars().all(allowed);
        if fits {
            Ok(Self(id))
        } else {
            Err(ProtocolError::Id(id))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RemoteId {
    type Error = ProtocolError;
    fn try_from(id: String) -> Result<Self, Self::Error> {
        Self::new(id)
    }
}

impl From<RemoteId> for String {
    fn from(id: RemoteId) -> Self {
        id.0
    }
}

/// The methods atm's routes answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum HttpMethod {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
}

impl HttpMethod {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
        }
    }
}

/// Why a value can't be carried.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProtocolError {
    #[error(
        "the path {0:?} isn't one from the server's root: no leading slash, no spaces, control characters, `#` or `..` parts"
    )]
    Path(String),
    #[error("the path is {0} bytes, over {MAX_PATH}")]
    PathTooLong(usize),
    #[error("the header name {0:?} isn't a token")]
    HeaderName(String),
    #[error("the header {0:?}'s value has a line break or a NUL in it")]
    HeaderValue(String),
    #[error(
        "{count} headers of {bytes} bytes, over {MAX_HEADERS} headers or {MAX_HEADER_BYTES} bytes"
    )]
    TooManyHeaders { count: usize, bytes: usize },
    #[error("the body is {0} bytes, over {MAX_BODY}")]
    BodyTooLarge(usize),
    #[error("the body isn't base64")]
    BodyEncoding,
    #[error("the body isn't gzip, or unzips past {MAX_UNZIPPED} bytes")]
    Gzip,
    #[error("{0} isn't a number of pieces (2 to {MAX_PIECES})")]
    Pieces(usize),
    #[error("{0} isn't a piece's index (under {MAX_PIECES})")]
    PieceIndex(usize),
    #[error("the reply is {0} bytes, over {MAX_UNZIPPED} even in pieces")]
    PiecedTooLarge(usize),
    #[error("{0} isn't an HTTP status (100 to 599)")]
    Status(u16),
    #[error(
        "{0:?} isn't a workspace or project ID: 1 to {MAX_ID} letters, digits, `-`, `_` or `.`"
    )]
    Id(String),
}

/// A request's path from the server's root, as the page's API URLs are (`api/v2/workspaces?x=1`): no leading slash,
/// its query included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct RequestPath(String);

impl RequestPath {
    /// # Errors
    /// A path over `MAX_PATH`, or not one from the server's root (`ProtocolError::Path`).
    pub fn new(path: impl Into<String>) -> Result<Self, ProtocolError> {
        let path = path.into();
        if path.len() > MAX_PATH {
            return Err(ProtocolError::PathTooLong(path.len()));
        }
        let route = path.split('?').next().unwrap_or_default();
        let refused = path.starts_with(['/', '\\'])
            || path
                .chars()
                .any(|c| c.is_control() || c.is_whitespace() || c == '#')
            || route.split('/').any(|part| part == "..");
        if refused {
            Err(ProtocolError::Path(path))
        } else {
            Ok(Self(path))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for RequestPath {
    type Error = ProtocolError;
    fn try_from(path: String) -> Result<Self, Self::Error> {
        Self::new(path)
    }
}

impl From<RequestPath> for String {
    fn from(path: RequestPath) -> Self {
        path.0
    }
}

impl fmt::Display for RequestPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// One header: a name of HTTP's token characters, and a value without line breaks or NULs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(String, String)", into = "(String, String)")]
pub struct HttpHeader {
    name: String,
    value: String,
}

impl HttpHeader {
    /// # Errors
    /// A name that isn't a token, or a value with a line break or a NUL.
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Result<Self, ProtocolError> {
        let (name, value) = (name.into(), value.into());
        let token = |c: char| c.is_ascii_alphanumeric() || "!#$%&'*+-.^_`|~".contains(c);
        if name.is_empty() || !name.chars().all(token) {
            return Err(ProtocolError::HeaderName(name));
        }
        if value.contains(['\r', '\n', '\0']) {
            return Err(ProtocolError::HeaderValue(name));
        }
        Ok(Self { name, value })
    }

    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    fn bytes(&self) -> usize {
        self.name.len() + self.value.len()
    }
}

impl TryFrom<(String, String)> for HttpHeader {
    type Error = ProtocolError;
    fn try_from((name, value): (String, String)) -> Result<Self, Self::Error> {
        Self::new(name, value)
    }
}

impl From<HttpHeader> for (String, String) {
    fn from(header: HttpHeader) -> Self {
        (header.name, header.value)
    }
}

/// A request's or response's headers, in order, at most `MAX_HEADERS` of `MAX_HEADER_BYTES` together.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Vec<HttpHeader>", into = "Vec<HttpHeader>")]
pub struct HttpHeaders(Vec<HttpHeader>);

impl HttpHeaders {
    /// # Errors
    /// More than `MAX_HEADERS` headers, or more than `MAX_HEADER_BYTES` of names and values.
    pub fn new(headers: Vec<HttpHeader>) -> Result<Self, ProtocolError> {
        let bytes = headers.iter().map(HttpHeader::bytes).sum();
        if headers.len() > MAX_HEADERS || bytes > MAX_HEADER_BYTES {
            return Err(ProtocolError::TooManyHeaders {
                count: headers.len(),
                bytes,
            });
        }
        Ok(Self(headers))
    }

    #[must_use]
    pub fn as_slice(&self) -> &[HttpHeader] {
        &self.0
    }
}

impl TryFrom<Vec<HttpHeader>> for HttpHeaders {
    type Error = ProtocolError;
    fn try_from(headers: Vec<HttpHeader>) -> Result<Self, Self::Error> {
        Self::new(headers)
    }
}

impl From<HttpHeaders> for Vec<HttpHeader> {
    fn from(headers: HttpHeaders) -> Self {
        headers.0
    }
}

/// A request's or response's body, at most `MAX_BODY` bytes; base64 in the call's JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HttpBody(Vec<u8>);

impl HttpBody {
    /// # Errors
    /// A body over `MAX_BODY`.
    pub fn new(bytes: Vec<u8>) -> Result<Self, ProtocolError> {
        if bytes.len() > MAX_BODY {
            return Err(ProtocolError::BodyTooLarge(bytes.len()));
        }
        Ok(Self(bytes))
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

impl Serialize for HttpBody {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&BASE64.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for HttpBody {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        if text.len() > MAX_BODY.div_ceil(3) * 4 {
            return Err(serde::de::Error::custom(ProtocolError::BodyTooLarge(
                text.len() / 4 * 3,
            )));
        }
        let bytes = BASE64
            .decode(text)
            .map_err(|_| serde::de::Error::custom(ProtocolError::BodyEncoding))?;
        Self::new(bytes).map_err(serde::de::Error::custom)
    }
}

/// A response's status, 100 to 599.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct HttpStatus(u16);

impl HttpStatus {
    /// # Errors
    /// A number outside 100 to 599.
    pub fn new(code: u16) -> Result<Self, ProtocolError> {
        if (100..=599).contains(&code) {
            Ok(Self(code))
        } else {
            Err(ProtocolError::Status(code))
        }
    }

    #[must_use]
    pub fn code(self) -> u16 {
        self.0
    }
}

impl TryFrom<u16> for HttpStatus {
    type Error = ProtocolError;
    fn try_from(code: u16) -> Result<Self, Self::Error> {
        Self::new(code)
    }
}

impl From<HttpStatus> for u16 {
    fn from(status: HttpStatus) -> Self {
        status.0
    }
}
