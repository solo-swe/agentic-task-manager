//! What the store's tests share: a git outside any repository or answering from a script, and an `OnChange` on a
//! channel to see what a subscription tells.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::OnChange;

/// The git of a folder outside any repository: every question fails, as git's does there, and nothing is started.
pub(crate) fn outside_git() -> Git {
    Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>)
}

/// The git that answers from `script`.
pub(crate) fn scripted(script: &Arc<ScriptedGit>) -> Git {
    Git::of(Arc::clone(script) as Arc<dyn GitCommands>)
}

/// An `OnChange` that sends on a channel, and its receiving end.
pub(crate) fn told() -> (OnChange, Receiver<()>) {
    let (sent, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = sent.send(());
    });
    (on_change, received)
}

/// Whether nothing more is told on `received` for a while (a second): what was told so far is dropped first.
pub(crate) fn quiet(received: &Receiver<()>) -> bool {
    while received.try_recv().is_ok() {}
    received.recv_timeout(Duration::from_secs(1)).is_err()
}
