use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::Duration;

/// How often `atm service` asks its projects' stores whether a sync is due.
pub const TICK: Duration = Duration::from_secs(10);

/// The thread on which `atm service`, whose stores sync only when asked, syncs its projects where a sync is due, every
/// `tick`, until it stops.
pub struct DueSyncs {
    stop: mpsc::Sender<()>,
    thread: JoinHandle<()>,
}

impl DueSyncs {
    /// Started on `workspaces`' projects, every `tick`; none when the system gives no thread.
    #[must_use]
    pub fn start(workspaces: atm_lib::Workspaces, tick: Duration) -> Option<Self> {
        let (stop, stopped) = mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("atm-due-syncs".into())
            .spawn(move || {
                while stopped.recv_timeout(tick) == Err(RecvTimeoutError::Timeout) {
                    let _ = workspaces.sync_due();
                }
            })
            .ok()?;
        Some(Self { stop, thread })
    }

    /// Stopped, once a sync going on has ended.
    pub fn stop(self) {
        drop(self.stop);
        let _ = self.thread.join();
    }
}
