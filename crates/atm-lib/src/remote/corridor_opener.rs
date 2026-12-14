//! Opening a machine's connection for real (ATM-1035): over the system's `ssh`, to where `remote.rs`'s
//! `ssh_destination` says the machine is, unit-tested there.

use std::sync::Arc;

use atm_common::{Machine, Result};
use corridor::Target;

use super::corridor_client::CorridorMachineLink;
use super::{LinkOpener, MachineLink, ssh_destination};

/// Opens each machine's connection over the system's `ssh`, in the tokio runtime it is asked in.
pub struct CorridorOpener;

impl LinkOpener for CorridorOpener {
    fn open(&self, machine: &Machine) -> Result<Arc<dyn MachineLink>> {
        let target = Target::ssh(ssh_destination(machine)?);
        Ok(Arc::new(CorridorMachineLink::open(target)?))
    }
}
