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
