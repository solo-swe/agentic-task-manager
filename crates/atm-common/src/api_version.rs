//! The version of atm's change API (ATM-1196): the request bodies and answers the page and the app send and read,
//! apart from atm's own version. Its major moves on an incompatible change to a body or an answer, its minor on an
//! added one. whoami answers it, and the page has it from the build (`API_VERSION` in the generated `api.ts`), so a
//! page and an atm that don't fit hold their changes back instead of sending what the other can't read.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A change API version, `MAJOR.MINOR`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiVersion {
    major: u32,
    minor: u32,
}

/// The change API this atm speaks. Moved by hand, with the fingerprint in `atm-lib`'s `page_types` tests, which fails
/// when a request or answer type changes without it.
pub const API_VERSION: ApiVersion = ApiVersion::new(2, 12);

/// How a server's API fits a client's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiFit {
    /// The same major, the server's minor at least the client's: everything the client sends, the server reads.
    Compatible,
    /// The server is behind: an older major, or the same one without what the client added since.
    ServerOlder,
    /// The server is a newer major: what the client sends is from before.
    ServerNewer,
}

impl ApiVersion {
    #[must_use]
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    /// How `server`'s API fits this one, the client's.
    #[must_use]
    pub fn fit(self, server: Self) -> ApiFit {
        if server.major > self.major {
            ApiFit::ServerNewer
        } else if server.major < self.major || server.minor < self.minor {
            ApiFit::ServerOlder
        } else {
            ApiFit::Compatible
        }
    }
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

/// Text that isn't `MAJOR.MINOR`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MalformedApiVersion(pub String);

impl fmt::Display for MalformedApiVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not an API version (MAJOR.MINOR): {:?}", self.0)
    }
}

impl std::error::Error for MalformedApiVersion {}

impl FromStr for ApiVersion {
    type Err = MalformedApiVersion;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let malformed = || MalformedApiVersion(text.to_string());
        let (major, minor) = text.split_once('.').ok_or_else(malformed)?;
        let number = |part: &str| {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return Err(malformed());
            }
            part.parse::<u32>().map_err(|_| malformed())
        };
        Ok(Self::new(number(major)?, number(minor)?))
    }
}

impl Serialize for ApiVersion {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for ApiVersion {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
