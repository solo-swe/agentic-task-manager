//! What atm's stores share (ATM-563): running git for a working copy's place, the folder lock, the folder watcher, and
//! typed values as sidedb keeps them ([`sidedb_scalar`], for the stores on sidedb). The task store (atm-db) and the
//! review store (atm-review) both build on it, so neither depends on the other (docs/code-review-design.md §3.1).

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

pub mod git;
pub mod lock;
pub mod processes;
pub mod sidedb_scalar;
pub mod watch;

use std::path::Path;

use serde::de::DeserializeOwned;

/// A JSON file read as a `T`: none when it is missing, not JSON, or not a `T`.
#[must_use]
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let bytes = std::fs::read(path).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    serde_json::from_str(text).ok()
}
