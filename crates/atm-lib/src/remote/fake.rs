//! Machines' connections in memory, for the unit tests of what uses them (the memory runtime's): each answers its calls
//! as the test says and is in the state the test sets, sends its subscriptions the updates the test tells, and the
//! opener keeps what it opened, so a test sees which machines were reached and how often.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use atm_common::{Error, Machine, MachineId, MachineOs, Result};
use atm_protocol::{Call, Event, Reply, Subscription};
use corridor::Update;
use tokio::sync::{mpsc, watch};

use super::{LinkOpener, LinkState, MachineLink, RemoteEvents};

/// A connection in memory: connected unless a test sets another state, answering each call as `answer` says (a
/// reply, or corridor's failure). Stopped on an unknown host key, each call fails on it until the user trusts that
/// key, which connects it.
pub struct FakeMachineLink {
    #[allow(clippy::type_complexity)]
    // reason: the trait's answer, spelled out rather than an alias
    answer: Box<dyn Fn(&Call) -> std::result::Result<Reply, corridor::Error> + Send + Sync>,
    calls: Mutex<Vec<Call>>,
    trusted: Mutex<Vec<String>>,
    states: watch::Sender<LinkState>,
    /// Each subscription opened, and where its updates go while it is open
    #[allow(clippy::type_complexity)]
    // reason: a subscription and its sender, spelled out rather than an alias
    subscriptions: Mutex<Vec<(Subscription, mpsc::UnboundedSender<Update<Event>>)>>,
    closed: AtomicBool,
    /// The system it says the machine runs once connected
    os: Mutex<Option<MachineOs>>,
}

/// A fake subscription's updates: those its connection is told to send, until it ends them.
struct FakeEvents(mpsc::UnboundedReceiver<Update<Event>>);

impl RemoteEvents for FakeEvents {
    fn next(
        &mut self,
    ) -> Pin<
        Box<
            dyn Future<Output = Option<std::result::Result<Update<Event>, corridor::Error>>>
                + Send
                + '_,
        >,
    > {
        Box::pin(async move { self.0.recv().await.map(Ok) })
    }
}

impl FakeMachineLink {
    /// A connection answering each call with `answer`.
    pub fn answering(
        answer: impl Fn(&Call) -> std::result::Result<Reply, corridor::Error> + Send + Sync + 'static,
    ) -> Self {
        Self {
            answer: Box::new(answer),
            calls: Mutex::new(Vec::new()),
            trusted: Mutex::new(Vec::new()),
            states: watch::Sender::new(LinkState::Connected),
            subscriptions: Mutex::new(Vec::new()),
            closed: AtomicBool::new(false),
            os: Mutex::new(None),
        }
    }

    /// The machine runs `os`, as it says once connected.
    pub fn set_os(&self, os: MachineOs) {
        *self
            .os
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(os);
    }

    /// The subscriptions still open on it (none dropped or ended), in the order they were opened.
    #[must_use]
    pub fn subscriptions(&self) -> Vec<Subscription> {
        let mut open = self
            .subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        open.retain(|(_, sender)| !sender.is_closed());
        open.iter().map(|(s, _)| s.clone()).collect()
    }

    /// A change sent to every subscription open on it, as atm there sends one.
    pub fn tell_change(&self) {
        self.tell(&Update::Event(Event::Changed));
    }

    /// Every subscription open on it opened again, as corridor does after a reconnect.
    pub fn tell_resubscribed(&self) {
        self.tell(&Update::Resubscribed);
    }

    fn tell(&self, update: &Update<Event>) {
        for (_, sender) in self
            .subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
        {
            let _ = sender.send(update.clone());
        }
    }

    /// Every subscription open on it ended, as by the machine.
    pub fn end_subscriptions(&self) {
        self.subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    /// It is closed from now on: a new subscription is refused, as corridor's closed client refuses it.
    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }

    /// The fingerprints the user confirmed on it, in order.
    #[must_use]
    pub fn trusted(&self) -> Vec<String> {
        self.trusted
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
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
        // Stopped on a host key the user hasn't confirmed, as corridor's client: every call fails on it
        let answer = match &*self.states.borrow() {
            LinkState::HostKeyUnknown { fingerprint } => Err(corridor::Error::HostKeyUnknown {
                fingerprint: fingerprint.clone(),
            }),
            _ => (self.answer)(&call),
        };
        self.calls
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(call);
        Box::pin(std::future::ready(answer))
    }

    fn trust_host_key<'a>(
        &'a self,
        fingerprint: &'a str,
    ) -> Pin<Box<dyn Future<Output = std::io::Result<()>> + Send + 'a>> {
        let waiting = matches!(
            &*self.states.borrow(),
            LinkState::HostKeyUnknown { fingerprint: f } if f == fingerprint
        );
        let trusted = if waiting {
            self.trusted
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(fingerprint.to_string());
            self.states.send_replace(LinkState::Connected);
            Ok(())
        } else {
            Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "no host key with that fingerprint waits for the user",
            ))
        };
        Box::pin(std::future::ready(trusted))
    }

    fn states(&self) -> watch::Receiver<LinkState> {
        self.states.subscribe()
    }

    fn os(&self) -> Option<MachineOs> {
        if *self.states.borrow() != LinkState::Connected {
            return None;
        }
        *self
            .os
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn subscribe(
        &self,
        subscription: Subscription,
    ) -> std::result::Result<Box<dyn RemoteEvents>, corridor::Error> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(corridor::Error::Canceled);
        }
        let (sender, updates) = mpsc::unbounded_channel();
        self.subscriptions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((subscription, sender));
        Ok(Box::new(FakeEvents(updates)))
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
