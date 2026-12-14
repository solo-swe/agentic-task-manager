//! A machine's connection through corridor for real (ATM-1035): a `corridor::Client<AtmProtocol>` per machine, its
//! states told as atm's. How a machine is reached, which states and failures are which and their words, and the
//! states' forwarding are `remote.rs`'s, unit-tested.

use std::{future::Future, pin::Pin, sync::Arc};

use atm_common::{Error, Machine, Result};
use atm_protocol::{AtmProtocol, Call, Reply};
use corridor::{Client, State, Target};
use tokio::sync::watch;

use super::{LinkOpener, LinkState, MachineLink, forwarded, ssh_destination};

/// Opens each machine's connection over the system's `ssh`, in the tokio runtime it is asked in.
pub struct CorridorOpener;

impl LinkOpener for CorridorOpener {
    fn open(&self, machine: &Machine) -> Result<Arc<dyn MachineLink>> {
        let target = Target::ssh(ssh_destination(machine)?);
        Ok(Arc::new(CorridorMachineLink::open(target)?))
    }
}

/// A connection through corridor to `atm service`'s socket at its target.
pub struct CorridorMachineLink {
    client: Client<AtmProtocol>,
    states: watch::Receiver<LinkState>,
}

impl CorridorMachineLink {
    /// Start connecting to `target`, in the tokio runtime this runs in.
    ///
    /// # Errors
    /// corridor refuses the target.
    pub fn open(target: Target) -> Result<Self> {
        let client = Client::connect(target).map_err(|e| Error::failed(e.to_string()))?;
        let states = forwarded(client.state(), |state: &State| {
            let connected = matches!(state, State::Connected(_));
            LinkState::of(state, connected, tokio::time::Instant::now())
        });
        Ok(Self { client, states })
    }
}

impl MachineLink for CorridorMachineLink {
    fn request(
        &self,
        call: Call,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Reply, corridor::Error>> + Send + '_>>
    {
        Box::pin(self.client.call(call))
    }

    fn states(&self) -> watch::Receiver<LinkState> {
        self.states.clone()
    }
}
