use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use atm_common::Result;

use crate::working::ChangeData;
use crate::{ChangeSet, OnChange, Store};

pub(crate) fn change<S: Store + ?Sized>(
    store: &mut S,
    change: &mut dyn FnMut(&mut ChangeData) -> Result<()>,
) -> Result<()> {
    let record = store.record()?.clone();
    let archive = store.archive_record()?;
    let held = archive.clone();
    let mut work = ChangeData::new(
        record.clone(),
        store.here(),
        atm_common::ByteCount::default(),
        Box::new(move || Ok(held.clone())),
    );
    change(&mut work)?;
    let deferred = work.take_deferred();
    store.write_changes(&mut || Ok(ChangeSet::of_work(&record, &archive, &work)))?;
    deferred.map_or(Ok(()), Err)
}

pub(crate) fn outside_git() -> Git {
    Git::of(Arc::new(ScriptedGit::new()) as Arc<dyn GitCommands>)
}

pub(crate) fn scripted(script: &Arc<ScriptedGit>) -> Git {
    Git::of(Arc::clone(script) as Arc<dyn GitCommands>)
}

pub(crate) fn told() -> (OnChange, Receiver<()>) {
    let (sent, received) = channel();
    let on_change: OnChange = Arc::new(move || {
        let _ = sent.send(());
    });
    (on_change, received)
}

pub(crate) fn quiet(received: &Receiver<()>) -> bool {
    while received.try_recv().is_ok() {}
    received.recv_timeout(Duration::from_secs(1)).is_err()
}
