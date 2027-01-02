use std::sync::Arc;

use atm_common::Instant;
use axum::Router;

#[cfg(unix)]
use crate::corridor_socket::OpenSocket;
use crate::ports::listen;
use crate::stop_signal::StopSignal;
use crate::{PORT_TRIES, ServerFacts, no_free_port, program_serving, serve_request};

/// Serve `runtime`'s workspaces on the first free port from `first_port`, record it in its state folder, run until
/// stopped (SIGTERM or SIGINT, which remove the record). Its projects are kept open between the requests that use them
/// ([`atm_lib::AtmRuntime::keeping_projects`]). Whoami and the record name `checkout`, the checkout of a build of a
/// branch ([`atm_common::checkout_label`]). The facts, the requests and the record are unit-tested.
///
/// # Errors
/// No free port, the record can't be written, or the server can't run.
pub fn serve(
    runtime: &atm_lib::AtmRuntime,
    first_port: u16,
    checkout: Option<&str>,
) -> Result<(), String> {
    let (v4, v6) = listen(first_port, PORT_TRIES).ok_or_else(|| no_free_port(first_port))?;
    let port = v4.local_addr().map_err(|e| e.to_string())?.port();
    let runtime = &runtime.clone().keeping_projects();
    let served = Arc::new(ServerFacts::of(runtime, port).built_from(checkout));
    let record = runtime.server_record();
    let tokio = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build();
    tokio.map_err(|e| e.to_string())?.block_on(async move {
        let app = Router::new()
            .fallback(serve_request)
            .with_state(Arc::clone(&served));
        for listener in std::iter::once(v4).chain(v6) {
            listener.set_nonblocking(true).map_err(|e| e.to_string())?;
            let listener =
                tokio::net::TcpListener::from_std(listener).map_err(|e| e.to_string())?;
            let app = app.clone();
            tokio::spawn(async move { axum::serve(listener, app).await });
        }
        #[cfg(unix)]
        let socket = crate::corridor_link::open_beside(runtime, &served, OpenSocket::open);
        let stop = StopSignal::listen().map_err(|e| e.to_string())?;
        let kept = record.keep(&served.record(&program_serving(), Instant::now()));
        kept.map_err(|e| e.to_string())?;
        stop.received().await;
        record.forget(std::process::id());
        #[cfg(unix)]
        OpenSocket::close(socket);
        Ok(())
    })
}
