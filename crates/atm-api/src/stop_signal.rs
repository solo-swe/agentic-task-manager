//! What stops the server process: SIGTERM or SIGINT (Ctrl+C on Windows).

/// The signals that stop the server, listened for from when it is made: a stop that comes before the server waits for
/// it still stops it, rather than ending the process with its record left behind.
pub struct StopSignal {
    #[cfg(unix)]
    term: tokio::signal::unix::Signal,
    #[cfg(unix)]
    int: tokio::signal::unix::Signal,
}

impl StopSignal {
    /// Listening from now. Inside the server's tokio runtime.
    ///
    /// # Errors
    /// The signals can't be listened for: a server that can't be stopped gracefully isn't started.
    #[cfg_attr(
        not(unix),
        expect(
            clippy::unnecessary_wraps,
            reason = "the same signature everywhere: only Unix's signals can fail to be listened for"
        )
    )]
    pub fn listen() -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            let term = signal(SignalKind::terminate())?;
            Ok(Self {
                term,
                int: signal(SignalKind::interrupt())?,
            })
        }
        #[cfg(not(unix))]
        Ok(Self {})
    }

    /// Until one comes.
    pub async fn received(self) {
        #[cfg(unix)]
        {
            let Self { mut term, mut int } = self;
            tokio::select! {
                _ = term.recv() => {}
                _ = int.recv() => {}
            }
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
    }
}
