//! Machines' connections in memory, for the unit tests of what uses them (the memory runtime's): each answers its calls
//! as the test says and is in the state the test sets, and the opener keeps what it opened, so a test sees which
//! machines were reached and how often.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use atm_common::{Error, Machine, MachineId, Result};
use atm_protocol::{Call, Reply};
use tokio::sync::watch;

use super::{LinkOpener, LinkState, MachineLink};

/// A connection in memory: connected unless a test sets another state, answering each call as `answer` says (a
/// reply, or corridor's failure).
pub struct FakeMachineLink {
    #[allow(clippy::type_complexity)]
    // reason: the trait's answer, spelled out rather than an alias
    answer: Box<dyn Fn(&Call) -> std::result::Result<Reply, corridor::Error> + Send + Sync>,
    calls: Mutex<Vec<Call>>,
    states: watch::Sender<LinkState>,
}

impl FakeMachineLink {
    /// A connection answering each call with `answer`.
    pub fn answering(
        answer: impl Fn(&Call) -> std::result::Result<Reply, corridor::Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            answer: Box::new(answer),
            calls: Mutex::new(Vec::new()),
            states: watch::Sender::new(LinkState::Connected),
        }
    }

    /// Its state is `state` from now on, told to its receivers.
    pub fn set_state(&self, state: LinkState) {
        self.states.send_replace(state);
    }

    /// The calls it was sent, in order.
    #[must_use]
    pub fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl MachineLink for FakeMachineLink {
    fn request(
        &self,
        call: Call,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Reply, corridor::Error>> + Send + '_>>
    {
        let answer = (self.answer)(&call);
        self.calls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(call);
        Box::pin(std::future::ready(answer))
    }

    fn states(&self) -> watch::Receiver<LinkState> {
        self.states.subscribe()
    }
}

/// Opens the connections a test gives, by machine; a machine it gives none for can't be reached.
#[derive(Default)]
pub struct FakeLinkOpener {
    links: Mutex<Vec<(MachineId, Arc<FakeMachineLink>)>>,
    opened: Mutex<Vec<MachineId>>,
}

impl FakeLinkOpener {
    /// The same, opening `link` for the machine `machine`.
    #[must_use]
    pub fn with(self, machine: &MachineId, link: Arc<FakeMachineLink>) -> Self {
        self.links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((machine.clone(), link));
        self
    }

    /// The machines whose connections were opened, in order.
    #[must_use]
    pub fn opened(&self) -> Vec<MachineId> {
        self.opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

impl LinkOpener for FakeLinkOpener {
    fn open(&self, machine: &Machine) -> Result<Arc<dyn MachineLink>> {
        self.opened
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(machine.id().clone());
        let links = self
            .links
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let link = links
            .iter()
            .find(|(id, _)| id == machine.id())
            .map(|(_, link)| Arc::clone(link));
        link.map(|link| link as Arc<dyn MachineLink>)
            .ok_or_else(|| Error::failed(format!("{} can't be reached in a test", machine.name())))
    }
}
