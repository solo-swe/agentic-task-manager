use serde::{Deserialize, Serialize};

use crate::{HttpBody, HttpHeaders, MAX_BODY, MAX_UNZIPPED, ProtocolError};

/// The header a call asks by for a reply too large for one message to come in pieces (found trying the app,
/// ATM-1411): the first with the reply's status and headers (`Reply::Pieces`), each later one fetched by its index
/// (`Call::Piece`). An atm on either side that doesn't know it neither asks nor answers so.
pub const ACCEPT_PIECES: &str = "atm-accept-pieces";
/// What a call that asks for pieces says in it.
pub const PIECES: &str = "yes";

/// The most pieces a reply comes in: `MAX_UNZIPPED` in pieces of `MAX_BODY`.
pub const MAX_PIECES: usize = MAX_UNZIPPED.div_ceil(MAX_BODY);

impl HttpHeaders {
    /// Whether a call with these headers takes a large reply in pieces.
    #[must_use]
    pub fn asks_pieces(&self) -> bool {
        self.named(ACCEPT_PIECES)
            .any(|value| value.trim().eq_ignore_ascii_case(PIECES))
    }
}

/// The key the server keeps a reply's later pieces under, for its caller to fetch them by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ReplyKey(u64);

impl ReplyKey {
    #[must_use]
    pub fn new(key: u64) -> Self {
        Self(key)
    }

    #[must_use]
    pub fn get(self) -> u64 {
        self.0
    }
}

/// How many pieces a reply comes in: 2 to [`MAX_PIECES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "usize", into = "usize")]
pub struct PieceCount(usize);

impl PieceCount {
    /// # Errors
    /// `Pieces` for fewer than 2 or more than [`MAX_PIECES`].
    pub fn new(count: usize) -> Result<Self, ProtocolError> {
        if (2..=MAX_PIECES).contains(&count) {
            Ok(Self(count))
        } else {
            Err(ProtocolError::Pieces(count))
        }
    }

    #[must_use]
    pub fn get(self) -> usize {
        self.0
    }

    /// The indexes of the pieces after the first, in order.
    pub fn later(self) -> impl Iterator<Item = PieceIndex> {
        (1..self.0).map(PieceIndex)
    }
}

impl TryFrom<usize> for PieceCount {
    type Error = ProtocolError;
    fn try_from(count: usize) -> Result<Self, Self::Error> {
        Self::new(count)
    }
}

impl From<PieceCount> for usize {
    fn from(count: PieceCount) -> Self {
        count.0
    }
}

/// A piece's place in its reply, the first's 0: under [`MAX_PIECES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "usize", into = "usize")]
pub struct PieceIndex(usize);

impl PieceIndex {
    /// # Errors
    /// `PieceIndex` for [`MAX_PIECES`] or more.
    pub fn new(index: usize) -> Result<Self, ProtocolError> {
        if index < MAX_PIECES {
            Ok(Self(index))
        } else {
            Err(ProtocolError::PieceIndex(index))
        }
    }

    #[must_use]
    pub fn get(self) -> usize {
        self.0
    }
}

impl TryFrom<usize> for PieceIndex {
    type Error = ProtocolError;
    fn try_from(index: usize) -> Result<Self, Self::Error> {
        Self::new(index)
    }
}

impl From<PieceIndex> for usize {
    fn from(index: PieceIndex) -> Self {
        index.0
    }
}

/// `bytes` cut in pieces of at most `MAX_BODY`, in order; empty bytes one empty piece.
///
/// # Errors
/// `PiecedTooLarge` past `MAX_UNZIPPED`.
pub fn pieces(bytes: &[u8]) -> Result<Vec<HttpBody>, ProtocolError> {
    if bytes.len() > MAX_UNZIPPED {
        return Err(ProtocolError::PiecedTooLarge(bytes.len()));
    }
    if bytes.is_empty() {
        return Ok(vec![HttpBody::default()]);
    }
    bytes
        .chunks(MAX_BODY)
        .map(|piece| HttpBody::new(piece.to_vec()))
        .collect()
}
