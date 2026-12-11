//! Where the user's dashboard server's record is kept (docs/multi-project-api.md): written by the server once it
//! listens, read by `atm service` to find, check, refresh and stop it, and removed when it ends. One per user. What it
//! says is atm-common's [`ServerRecord`].
//!
//! Its backends: a file in the state folder ([`FileServerRecordStore`], `server.json`) and memory
//! ([`MemoryServerRecordStore`], for tests).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use atm_common::dashboard::SERVER_RECORD;
use atm_common::home::write_private_atomic;
use atm_common::json_text::to_json;
use atm_common::server_record::ServerRecord;
use atm_common::{Error, PathText, Result};

/// The user's dashboard server's record, kept somewhere.
pub trait ServerRecordStore: Send + Sync {
    /// The record kept; none when there is none, or it isn't one.
    fn record(&self) -> Option<ServerRecord>;

    /// Keep `record`, private to the user.
    ///
    /// # Errors
    /// It can't be kept.
    fn keep(&self, record: &ServerRecord) -> Result<()>;

    /// Remove the record kept, whoever's server it names.
    fn remove(&self);

    /// Remove the record kept if it names the server `pid` (a newer server's is left alone).
    fn forget(&self, pid: u32) {
        if self.record().is_some_and(|r| r.server.pid == pid) {
            self.remove();
        }
    }
}

/// The record in its file in a state folder.
#[derive(Debug, Clone)]
pub struct FileServerRecordStore {
    file: PathBuf,
}

impl FileServerRecordStore {
    /// The record of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            file: home.join(SERVER_RECORD),
        }
    }
}

impl ServerRecordStore for FileServerRecordStore {
    fn record(&self) -> Option<ServerRecord> {
        ServerRecord::parse(&std::fs::read_to_string(&self.file).ok()?)
    }

    fn keep(&self, record: &ServerRecord) -> Result<()> {
        write_private_atomic(&self.file, &(to_json(record) + "\n"))
            .map_err(|e| Error::failed(format!("{}: {e}", self.file.shown())))
    }

    fn remove(&self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

/// The record in memory.
#[derive(Debug, Default)]
pub struct MemoryServerRecordStore {
    record: Mutex<Option<ServerRecord>>,
}

impl ServerRecordStore for MemoryServerRecordStore {
    fn record(&self) -> Option<ServerRecord> {
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn keep(&self, record: &ServerRecord) -> Result<()> {
        *self.record.lock().unwrap_or_else(PoisonError::into_inner) = Some(record.clone());
        Ok(())
    }

    fn remove(&self) {
        *self.record.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[cfg(test)]
mod tests;
