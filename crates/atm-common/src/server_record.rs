//! What the dashboard server says of itself (docs/multi-project-api.md): the record it writes in the user's state
//! folder once it listens ([`ServerRecord`], `server.json`), and its answer to whoami ([`ServerIdentity`]). `atm
//! service` finds, checks, refreshes and stops the server by them.
//!
//! Both are read leniently, as another atm's server may have written them: a field of the wrong type reads as absent
//! (never as a refusal of the whole), and only what identifies a server (its process, where it listens) is required.

use serde::{Deserialize, Serialize};

use crate::Instant;
use crate::json_record::{lenient, lenient_rfc3339};

/// The running server's record: who the server is, and what only the record says (the program serving, when it
/// started). Written by the server, read by `atm service`; stored flat, as whoami's answer is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRecord {
    /// The server.
    #[serde(flatten)]
    pub server: ServerIdentity,
    /// The program serving, as atm shows a path: another install's server isn't this one's to restart.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub plugin_root: Option<String>,
    /// When it started: written as atm writes a time; one written elsewhere with a fraction of a second is read to the
    /// second.
    #[serde(
        default,
        deserialize_with = "lenient_rfc3339",
        skip_serializing_if = "Option::is_none"
    )]
    pub started_at: Option<Instant>,
}

impl ServerRecord {
    /// The record `text` is; none for a text that isn't one (not JSON, not an object, no pid or port that is one).
    /// Its flattened identity makes serde read it from an object only.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }
}

/// A dashboard server: its process, where it listens and what it serves, as it answers whoami (with `atm: true`) and
/// as its record names it. Older servers say less; a per-project server (atm 0.10–0.14) names its task folder instead
/// of a state folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerIdentity {
    /// Its process.
    pub pid: u32,
    /// The port it listens on, on localhost.
    pub port: u16,
    /// The version of the dashboard it serves (atm's).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub version: Option<String>,
    /// The build of that dashboard: it changes when the dashboard is rebuilt.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub build: Option<String>,
    /// The ID of the state folder it serves ([`crate::dashboard::home_id`]).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub home: Option<String>,
    /// The task folder a per-project server (atm 0.10–0.14) serves, as it showed it.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub folder: Option<String>,
}

impl ServerIdentity {
    /// The identity whoami's `body` gives: none unless it is an object whose `atm` is `true`, with a pid. Its port is the one it names, or `answered_on`, the one it was asked on, when it names none
    /// (a per-project server's answer didn't).
    #[must_use]
    pub fn parse(body: &str, answered_on: u16) -> Option<Self> {
        let answer: WhoamiAnswer = serde_json::from_str(body).ok()?;
        (answer.atm == Some(true)).then(|| Self {
            pid: answer.pid,
            port: answer.port.unwrap_or(answered_on),
            version: answer.version,
            build: answer.build,
            home: answer.home,
            folder: answer.folder,
        })
    }
}

/// Whoami's answer as a server gives it: a server's identity, its `atm` saying it is atm's, its port none when it
/// names none that is one (a per-project server's answer named none). Read from an object only.
#[derive(Deserialize)]
#[serde(remote = "Self")]
struct WhoamiAnswer {
    #[serde(default, deserialize_with = "lenient")]
    atm: Option<bool>,
    pid: u32,
    #[serde(default, deserialize_with = "lenient")]
    port: Option<u16>,
    #[serde(default, deserialize_with = "lenient")]
    version: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    build: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    home: Option<String>,
    #[serde(default, deserialize_with = "lenient")]
    folder: Option<String>,
}

impl<'de> Deserialize<'de> for WhoamiAnswer {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::json_record::from_object(deserializer, Self::deserialize)
    }
}

#[cfg(test)]
mod tests;
