//! A subscription's updates through corridor for real (ATM-1048): corridor's own subscription, read one update at a
//! time; dropping it ends it on the machine. What is done with each update is `remote.rs`'s `tell_updates`,
//! unit-tested.

use std::{future::Future, pin::Pin};

use atm_protocol::Event;
use corridor::{Subscription, Update};

use super::RemoteEvents;

impl RemoteEvents for Subscription<Event> {
    fn next(
        &mut self,
    ) -> Pin<Box<dyn Future<Output = Option<Result<Update<Event>, corridor::Error>>> + Send + '_>>
    {
        Box::pin(Subscription::next(self))
    }
}
