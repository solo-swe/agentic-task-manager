//! Where the user's machines are kept (docs/remote-projects-design.md §2.1, ATM-1034): one list per user, beside their
//! workspaces, never in a project. A [`MachineStore`] holds that record only; what a machine may be and how it reads is
//! atm-common's [`MachinesRecord`], and adding, renaming and removing one is atm-lib's.
//!
//! Its backends: a file in the state folder ([`FileMachineStore`]) and memory ([`MemoryMachineStore`], for tests). A
//! change reads the record as it is kept and writes it whole, in one step no other change interleaves with, so two
//! windows adding a machine each keep both.

use atm_common::json_text::to_json;
use atm_common::{MachinesRecord, Result};

mod files;
mod memory;

pub use files::{FileMachineStore, MACHINES_FILE};
pub use memory::MemoryMachineStore;

/// A change of the machines: it gets the record kept, and changes it or refuses.
pub type MachinesChange<'a> = &'a mut dyn FnMut(&mut MachinesRecord) -> Result<()>;

/// A user's machines, kept somewhere.
pub trait MachineStore: Send + Sync {
    /// The record kept: none listed when nothing is, or what is kept isn't a record (read as missing).
    fn machines(&self) -> MachinesRecord;

    /// Change the record in one step no other change interleaves with.
    ///
    /// # Errors
    /// What `change` refuses, nothing kept then; the store can't be written.
    fn update(&self, change: MachinesChange<'_>) -> Result<()>;
}

/// The text that follows `text` once `change` is made.
///
/// # Errors
/// What `change` refuses.
pub(crate) fn next_text(text: &str, change: MachinesChange<'_>) -> Result<String> {
    let mut record = MachinesRecord::of_text(text);
    change(&mut record)?;
    Ok(to_json(&record) + "\n")
}

#[cfg(test)]
mod tests;
