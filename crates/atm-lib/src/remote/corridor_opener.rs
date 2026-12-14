//! Opening a machine's connection for real (ATM-1035): corridor's client to a target, its states told as atm's, and
//! over the system's `ssh` to where `remote.rs`'s `ssh_destination` says the machine is, unit-tested there.

use std::sync::Arc;

use atm_common::{Error, Machine, Result};
use corridor::{Client, State, Target};
use tokio::time::Instant;

use super::corridor_client::CorridorMachineLink;
use super::{LinkOpener, LinkState, MachineLink, forwarded, ssh_destination};

impl CorridorMachineLink {
    /// Start connecting to `target`, in the tokio runtime this runs in.
    ///
    /// # Errors
    /// corridor refuses the target.
    pub fn open(target: Target) -> Result<Self> {
        let client = Client::connect(target).map_err(|e| Error::failed(e.to_string()))?;
        let states = forwarded(client.state(), |state: &State| {
            LinkState::of(state, matches!(state, State::Connected(_)), Instant::now())
        });
        Ok(Self { client, states })
    }
}

/// Opens each machine's connection over the system's `ssh`, in the tokio runtime it is asked in.
pub struct CorridorOpener;

impl LinkOpener for CorridorOpener {
    fn open(&self, machine: &Machine) -> Result<Arc<dyn MachineLink>> {
        let target = Target::ssh(ssh_destination(machine)?);
        Ok(Arc::new(CorridorMachineLink::open(target)?))
    }
}
