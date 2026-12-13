//! Where the user's dashboard server's record is kept (docs/multi-project-api.md): written by the server once it
//! listens, read by `atm service` to find, check, refresh and stop it, and removed when it ends. One per user. What it
//! says is atm-common's [`ServerRecord`]. Beside it, the lock one `atm service` holds while it looks for the server
//! and starts one ([`ServerStartLock`]), so two at once start one server.
//!
//! Its backends: a file in the state folder ([`FileServerRecordStore`], `server.json`, its lock the OS's lock on
//! `server.lock`) and memory ([`MemoryServerRecordStore`], for tests).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use atm_common::dashboard::SERVER_RECORD;
use atm_common::home::{ensure_home, write_private_atomic};
use atm_common::json_text::to_json;
use atm_common::server_record::ServerRecord;
use atm_common::{Error, PathText, Result};

/// The state folder's file whose OS lock is the [`ServerStartLock`] of a [`FileServerRecordStore`].
pub const SERVER_LOCK: &str = "server.lock";

/// Held while one `atm service` looks for the running server and starts one (ATM-673, audit C7); let go when dropped.
#[derive(Debug)]
pub enum ServerStartLock {
    /// The OS's lock on the state folder's [`SERVER_LOCK`]: let go by the OS when its holder ends, however it ends, so
    /// there is never a stale lock to break
    File(std::fs::File),
    /// A memory store's: its flag, cleared when dropped
    Memory(Arc<AtomicBool>),
}

impl Drop for ServerStartLock {
    fn drop(&mut self) {
        if let Self::Memory(held) = self {
            held.store(false, Ordering::SeqCst);
        }
    }
}

/// The user's dashboard server's record, kept somewhere.
pub trait ServerRecordStore: Send + Sync {
    /// The lock to look for the server and start one under: none while another holds it (the caller waits, on its
    /// clock).
    ///
    /// # Errors
    /// It can't be had: the state folder can't be written, or the system refuses the lock.
    fn try_start_lock(&self) -> Result<Option<ServerStartLock>>;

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
    home: PathBuf,
    file: PathBuf,
}

impl FileServerRecordStore {
    /// The record of the state folder `home`.
    #[must_use]
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            file: home.join(SERVER_RECORD),
        }
    }
}

/// What one try at an OS lock says: taken, held by another (wait), or refused by the system.
fn lock_taken(tried: std::result::Result<(), std::fs::TryLockError>) -> std::io::Result<bool> {
    match tried {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

impl ServerRecordStore for FileServerRecordStore {
    fn try_start_lock(&self) -> Result<Option<ServerStartLock>> {
        ensure_home(&self.home)
            .map_err(|e| Error::failed(format!("{}: {e}", self.home.shown())))?;
        let path = self.home.join(SERVER_LOCK);
        let failed = |e: &dyn std::fmt::Display| Error::failed(format!("{}: {e}", path.shown()));
        // A folder an older atm's lock left there: no one holds it now that this lock is a file
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        }
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| failed(&e))?;
        let taken = lock_taken(file.try_lock()).map_err(|e| failed(&e))?;
        Ok(taken.then_some(ServerStartLock::File(file)))
    }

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

/// The record in memory, its lock a flag.
#[derive(Debug, Default)]
pub struct MemoryServerRecordStore {
    record: Mutex<Option<ServerRecord>>,
    starting: Arc<AtomicBool>,
}

impl ServerRecordStore for MemoryServerRecordStore {
    fn try_start_lock(&self) -> Result<Option<ServerStartLock>> {
        let taken = self
            .starting
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok();
        Ok(taken.then(|| ServerStartLock::Memory(Arc::clone(&self.starting))))
    }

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
