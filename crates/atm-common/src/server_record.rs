//! What the dashboard server says of itself (docs/multi-project-api.md): the record it writes in the user's state
//! folder once it listens ([`ServerRecord`], `server.json`), and its answer to whoami ([`ServerIdentity`]). `atm
//! service` finds, checks, refreshes and stops the server by them.
//!
//! Both are read leniently, as another atm's server may have written them: a field of the wrong type reads as absent
//! (never as a refusal of the whole), and only what identifies a server (its process, where it listens) is required.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::Instant;

/// The running server's record: written by the server, read by `atm service`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRecord {
    /// The server's process.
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
    /// The program serving, as atm shows a path: another install's server isn't this one's to restart.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub plugin_root: Option<String>,
    /// The ID of the state folder it serves ([`crate::dashboard::home_id`]).
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub home: Option<String>,
    /// When it started: written as atm writes a time; one written elsewhere with a fraction of a second is read to the
    /// second.
    #[serde(
        default,
        deserialize_with = "lenient_time",
        skip_serializing_if = "Option::is_none"
    )]
    pub started_at: Option<Instant>,
}

impl ServerRecord {
    /// The record `text` is; none for a text that isn't one (not JSON, not an object, no pid or port that is one).
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::of_value(serde_json::from_str(text).ok()?)
    }

    /// The record a stored value is; none for one that isn't (serde would read a struct from an array too).
    #[must_use]
    pub fn of_value(value: Value) -> Option<Self> {
        value
            .is_object()
            .then(|| serde_json::from_value(value).ok())
            .flatten()
    }
}

/// An atm server's answer to whoami: `atm: true` and what it is. Older servers answer with less; a per-project server
/// (atm 0.10–0.14) names its task folder instead of a state folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerIdentity {
    /// Its process.
    pub pid: u32,
    /// The port it listens on.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub port: Option<u16>,
    /// The version of the dashboard it serves.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub version: Option<String>,
    /// The build of that dashboard.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    pub build: Option<String>,
    /// The ID of the state folder it serves.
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
    /// The identity whoami's `body` gives: none unless it is an object whose `atm` is true (as the Python atm read
    /// truth), with a pid.
    #[must_use]
    pub fn parse(body: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(body).ok()?;
        if !value.get("atm").is_some_and(crate::py::truthy) {
            return None;
        }
        serde_json::from_value(value).ok()
    }
}

/// A field read as what it should be, or absent when it is anything else.
fn lenient<'de, D: Deserializer<'de>, T: serde::de::DeserializeOwned>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).ok())
}

/// A time as RFC 3339 has it (a fraction of a second dropped), or absent when it isn't one.
fn lenient_time<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Instant>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(value.as_str().and_then(Instant::parse_rfc3339))
}

#[cfg(test)]
mod tests;
