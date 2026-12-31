use atm_common::{CoordinationRecord, MalformedValue, Result, Revision};

use crate::jsongit::lock::Lock;
use crate::subscription::{OnChange, Subscription};
use crate::working::{WorkLocation, WorkingCopy};

/// Where a project keeps what stays on the machine: `claims.json` in the clone's git folder (`json-git`), or memory
/// (tests).
pub trait LocalRecord: Send + Sync {
    /// The record as kept now, read without a lock (its file is replaced atomically): one that can't be read reads as
    /// empty.
    fn read(&self) -> CoordinationRecord;

    /// The values the record holds that atm couldn't read (read as absent, kept as they are), for `atm doctor`: none
    /// where it holds nothing atm can't read.
    fn malformed(&self) -> Vec<MalformedValue> {
        Vec::new()
    }

    /// The clone's working copies, main first; none where there are none.
    fn working_copies(&self) -> Vec<WorkingCopy>;

    /// The working copy this atm runs in and the branch checked out there (a detached `HEAD`'s short SHA): what a
    /// change records its claims and completions at. Neither, outside a working copy.
    fn here(&self) -> WorkLocation;

    /// The revision the record is at, for the REST API's `ETag`s; none while there is none.
    fn revision(&self) -> Option<Revision>;

    /// The record held for a change: read strictly and locked until written or dropped. A project takes it inside its
    /// task store's change, after the store's lock, so two commands never wait on each other.
    ///
    /// # Errors
    /// The lock can't be taken in time, or the record is there and can't be read: written back, it would drop every
    /// claim it holds (ATM-674).
    fn hold(&self) -> Result<LocalChange>;

    /// Write what `change` holds, when it changed, and let its lock go.
    ///
    /// # Errors
    /// When it can't be written.
    fn write(&self, change: LocalChange) -> Result<()>;

    /// Be told when the record changes, until the [`Subscription`] is dropped, as [`crate::Store::subscribe`] is.
    ///
    /// # Errors
    /// When it can't be watched.
    fn subscribe(&self, on_change: OnChange) -> Result<Subscription>;
}

/// The local record held for one change ([`LocalRecord::hold`]): changed in place, then written if it changed.
pub struct LocalChange {
    pub record: CoordinationRecord,
    before: CoordinationRecord,
    _lock: Option<Lock>,
}

impl LocalChange {
    /// `record` as read, held by `lock` (none where nothing but the store's lock guards it).
    #[must_use]
    pub fn new(record: CoordinationRecord, lock: Option<Lock>) -> Self {
        Self {
            before: record.clone(),
            record,
            _lock: lock,
        }
    }

    /// Whether the record changed since it was read (keys in another order are no change).
    #[must_use]
    pub fn changed(&self) -> bool {
        self.record != self.before
    }

    /// Whether its claims changed since it was read.
    #[must_use]
    pub fn claims_changed(&self) -> bool {
        self.record.claims() != self.before.claims()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_changed_in_the_record_is_known() {
        let mut change = LocalChange::new(CoordinationRecord::default(), None);
        assert!(!change.changed());
        change.record.set_hint("archive", "2026-05-01");
        assert!(change.changed());
        assert!(!change.claims_changed(), "a hint is no claim");
        change.record = CoordinationRecord::default();
        assert!(!change.changed(), "changed back");
        change.record.set_claim(
            &atm_common::TaskId::parse("T-1").unwrap(),
            &atm_common::Claim::default(),
        );
        assert!(change.changed());
    }
}
