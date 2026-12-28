use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use atm_common::{ProjectRecord, Result, Task, TaskId};

use crate::interface::Dao;
use crate::record_query::Query;
use crate::task_store::TaskStore;
use crate::working::ChangeData;
use crate::{ChangeSet, OnChange, Store};

fn every<T, D: Dao<T>>(dao: &D) -> Result<Vec<T>> {
    let query = Query::new();
    let mut records = Vec::new();
    let mut after = None;
    loop {
        let page = dao.list(&query, after.as_ref())?;
        records.extend(page.entries);
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(records),
        }
    }
}

pub(crate) fn tasks_of<S: Store>(store: &S) -> Result<Vec<Task>> {
    every(&store.task_dao()?)
}

pub(crate) fn sprint_kinds<S: Store>(
    store: &S,
) -> Result<std::collections::BTreeMap<(String, &'static str), u32>> {
    let dao = store.task_dao()?;
    let mut counts = std::collections::BTreeMap::new();
    for kind in atm_common::Kind::ALL {
        let of_kind = Query::new().eq(
            crate::KIND,
            crate::FieldValue::Text(kind.as_str().to_owned()),
        );
        let counted = dao.count(&of_kind, Some(crate::Field::named("sprint")))?;
        for (value, count) in counted.values() {
            if let crate::FieldValue::Text(sprint) = value {
                counts.insert((sprint.clone(), kind.as_str()), count.get());
            }
        }
    }
    Ok(counts)
}

pub(crate) fn ready_of<S: Store>(store: &S) -> Result<Vec<TaskId>> {
    let ready = Query::new().eq(crate::READY, crate::FieldValue::Flag(true));
    let dao = store.task_dao()?;
    let mut ids = Vec::new();
    let mut after = None;
    loop {
        let page = dao.list(&ready, after.as_ref())?;
        ids.extend(page.entries.iter().filter_map(|t| t.id().cloned()));
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(ids),
        }
    }
}

pub(crate) fn held_settings<S: Store>(store: &S) -> Result<ProjectRecord> {
    let project = every(&store.project_dao()?)?
        .into_iter()
        .next()
        .unwrap_or_default();
    let mut settings = ProjectRecord::of(project, Vec::new());
    let sprints = every(&store.sprint_dao()?)?;
    if !sprints.is_empty() {
        settings.set_sprints(&sprints);
    }
    let releases = every(&store.release_dao()?)?;
    if !releases.is_empty() {
        settings.set_releases(&releases);
    }
    Ok(settings)
}

pub(crate) fn held_vocabulary<S: Store>(store: &S) -> Result<atm_common::Vocabulary> {
    atm_common::Vocabulary::of_record(&held_settings(store)?)
}

pub(crate) fn working_task<S: Store>(store: &S, id: &TaskId) -> Result<Option<Task>> {
    Ok(
        crate::task_reads::tasks_with_ids(&store.task_dao()?, std::slice::from_ref(id))?
            .into_iter()
            .next(),
    )
}

pub(crate) fn working_task_of(store: &TaskStore, id: &TaskId) -> Result<Option<Task>> {
    Ok(
        crate::task_reads::tasks_with_ids(&store.task_dao()?, std::slice::from_ref(id))?
            .into_iter()
            .next(),
    )
}

pub(crate) fn archived_of<S: Store>(store: &S) -> Result<Vec<Task>> {
    crate::task_reads::archived(&store.task_dao()?)
}

pub(crate) fn archived_task_of<S: Store>(store: &S, id: &TaskId) -> Result<Option<Task>> {
    crate::task_reads::archived_task(&store.task_dao()?, id)
}

pub(crate) fn held_tasks<S: Store>(store: &S) -> Vec<Task> {
    tasks_of(store).expect("the tasks list")
}

pub(crate) fn held_record<S: Store>(store: &S) -> ProjectRecord {
    held_settings(store)
        .expect("the settings read")
        .with_tasks(held_tasks(store))
}

pub(crate) fn change<S: Store>(
    store: &mut S,
    change: &mut dyn FnMut(&mut ChangeData) -> Result<()>,
) -> Result<()> {
    let record = held_record(store);
    let archive = store.archive_record()?;
    let held = archive.clone();
    let mut work = ChangeData::new(
        record.clone(),
        crate::working::WorkLocation::default(),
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
