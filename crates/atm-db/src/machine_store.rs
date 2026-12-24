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

pub(crate) fn next_text(text: &str, change: MachinesChange<'_>) -> Result<String> {
    let mut record = MachinesRecord::of_text(text);
    change(&mut record)?;
    Ok(record.to_text())
}

#[cfg(test)]
mod tests;
