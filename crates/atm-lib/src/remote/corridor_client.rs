//! A machine's connection through corridor for real (ATM-1035): a `corridor::Client<AtmProtocol>` per machine, its
//! states told as atm's. Which states and failures are which and their words, and the states' forwarding, are
//! `remote.rs`'s, unit-tested; opening one for a machine is `corridor_opener.rs`'s.

use std::{future::Future, io, pin::Pin};

use atm_common::{Error, Result};
use atm_protocol::{AtmProtocol, Call, Reply};
use corridor::{Client, State, Target};
use tokio::{sync::watch, time::Instant};

use super::{LinkState, MachineLink, forwarded};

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
            LinkState::of(state, matches!(state, State::Connected(_)), Instant::now())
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

    fn trust_host_key<'a>(
        &'a self,
        fingerprint: &'a str,
    ) -> Pin<Box<dyn Future<Output = io::Result<()>> + Send + 'a>> {
        Box::pin(self.client.trust_host_key(fingerprint))
    }

    fn states(&self) -> watch::Receiver<LinkState> {
        self.states.clone()
    }
}
