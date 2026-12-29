use std::sync::Arc;

use atm_protocol::{AtmProtocol, Call, Event, Reply, Subscription};
use corridor::RemoteError;
use corridor::remote::{Ctx, EventSink, Handle, SendError};

use crate::corridor_link::CorridorLink;

impl Handle<AtmProtocol> for CorridorLink {
    async fn call(&self, call: Call, _: &Ctx) -> Result<Reply, RemoteError> {
        self.answer(call).await
    }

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
