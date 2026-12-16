//! A machine's connection through corridor for real (ATM-1035): a `corridor::Client<AtmProtocol>` per machine, handed
//! calls, a confirmed host key and subscriptions. Which states and failures are which and their words, and the states'
//! forwarding, are `remote.rs`'s, unit-tested; opening one is `corridor_opener.rs`'s, a subscription's events
//! `corridor_events.rs`'s.

use std::{future::Future, io, pin::Pin};

use atm_common::MachineOs;
use atm_protocol::{AtmProtocol, Call, Reply, Subscription};
use corridor::{Client, State};
use tokio::sync::watch;

use super::{LinkState, MachineLink, RemoteEvents};

/// A connection through corridor to `atm service`'s socket at its target.
pub struct CorridorMachineLink {
    pub(super) client: Client<AtmProtocol>,
    pub(super) states: watch::Receiver<LinkState>,
}

impl MachineLink for CorridorMachineLink {
    fn request(
        &self,
        call: Call,
    ) -> Pin<Box<dyn Future<Output = Result<Reply, corridor::Error>> + Send + '_>> {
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

    fn os(&self) -> Option<MachineOs> {
        match &*self.client.state().borrow() {
            State::Connected(host) => MachineOs::of_rust(&host.os),
            _ => None,
        }
    }

    fn subscribe(&self, to: Subscription) -> Result<Box<dyn RemoteEvents>, corridor::Error> {
        Ok(Box::new(self.client.subscribe(to)?))
    }
}
