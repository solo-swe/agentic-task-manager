use std::io::{Read as _, Write as _};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;

use crate::{HttpHeader, HttpHeaders, MAX_BODY, ProtocolError};

/// The coding a reply's body is sent in when its call asks for it (`Accept-Encoding: gzip`), the reply saying so
/// (`Content-Encoding: gzip`): a project's tasks, repetitive JSON, come over in a tenth of their size and fit in one
/// call (found trying the app, ATM-1411). An atm on either side that doesn't know it neither asks nor answers so.
pub const GZIP: &str = "gzip";
/// The header a call asks for the coding by.
pub const ACCEPT_ENCODING: &str = "accept-encoding";
/// The header a reply says its body's coding by.
pub const CONTENT_ENCODING: &str = "content-encoding";
/// The largest body a reply carries once unzipped: past it the reply is refused, whatever its gzip's size.
pub const MAX_UNZIPPED: usize = 64 * 1024 * 1024;

impl HttpHeaders {
    /// Whether a call with these headers asks for its reply in gzip.
    #[must_use]
    pub fn asks_gzip(&self) -> bool {
        self.named(ACCEPT_ENCODING).any(|value| {
            value.split(',').any(|coding| {
                coding
                    .split(';')
                    .next()
                    .is_some_and(|c| c.trim().eq_ignore_ascii_case(GZIP))
            })
        })
    }

    /// Whether a reply with these headers says its body is gzip.
    #[must_use]
    pub fn says_gzip(&self) -> bool {
        self.named(CONTENT_ENCODING)
            .any(|value| value.trim().eq_ignore_ascii_case(GZIP))
    }

    /// Whether these headers say the body's coding at all.
    #[must_use]
    pub fn says_coding(&self) -> bool {
        self.named(CONTENT_ENCODING).next().is_some()
    }

    fn named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.as_slice()
            .iter()
            .filter(move |h| h.name().eq_ignore_ascii_case(name))
            .map(HttpHeader::value)
    }
}

/// `bytes` in gzip.
///
/// # Errors
/// `BodyTooLarge` when even its gzip is over `MAX_BODY`.
pub fn gzip(bytes: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder
        .write_all(bytes)
        .and_then(|()| encoder.finish())
        .map_err(|_| ProtocolError::Gzip)
        .and_then(|zipped| {
            if zipped.len() > MAX_BODY {
                Err(ProtocolError::BodyTooLarge(zipped.len()))
            } else {
                Ok(zipped)
            }
        })
}

/// `zipped` unzipped, at most `MAX_UNZIPPED` bytes.
///
/// # Errors
/// `Gzip` for bytes that aren't gzip, or that unzip past `MAX_UNZIPPED`.
pub fn gunzip(zipped: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    let mut unzipped = Vec::new();
    let limit = u64::try_from(MAX_UNZIPPED).unwrap_or(u64::MAX) + 1;
    GzDecoder::new(zipped)
        .take(limit)
        .read_to_end(&mut unzipped)
        .map_err(|_| ProtocolError::Gzip)?;
    if unzipped.len() > MAX_UNZIPPED {
        return Err(ProtocolError::Gzip);
    }
    Ok(unzipped)
}
