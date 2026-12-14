//! What corridor's bridge hands the socket, for real (ATM-1033, ATM-1048): each call answered by `corridor_link`, and
//! each subscription's changes sent as events while corridor keeps it open. Every call's answer and what a
//! subscription watches are `corridor_link`'s, unit-tested.

use std::sync::Arc;

use atm_protocol::{AtmProtocol, Call, Event, Reply, Subscription};
use corridor::RemoteError;
use corridor::remote::{Ctx, EventSink, Handle, SendError};

use crate::corridor_link::CorridorLink;

impl Handle<AtmProtocol> for CorridorLink {
    async fn call(&self, call: Call, _: &Ctx) -> Result<Reply, RemoteError> {
        self.answer(call).await
    }

    /// Each change atm-lib tells sent as an event, changes told meanwhile as one (a queue of one), until the client
    /// ends it or the connection does: corridor drops this future then (an event it can't send ends it too). Its
    /// subscription, held by the future (with what tells the queue), ends with it.
    async fn subscribe(
        &self,
        subscription: Subscription,
        events: EventSink<Event>,
        _: &Ctx,
    ) -> Result<(), RemoteError> {
        let (tell, mut changes) = tokio::sync::mpsc::channel(1);
        let on_change = Arc::new(move || {
            let _ = tell.try_send(());
        });
        let _watching = self.watch(&subscription, on_change)?;
        let gone = |e: SendError| RemoteError::new("closed", format!("{e:?}"));
        loop {
            changes.recv().await;
            events.send(Event::Changed).await.map_err(gone)?;
        }
    }
}
