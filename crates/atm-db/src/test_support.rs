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

pub(crate) fn a_deleted_task_should_be_kept_out_of_reads_and_made_again_over_its_deletion<
    D: Dao<Task, Id = TaskId>,
>(
    mut dao: D,
    kept: &TaskId,
) {
    use atm_common::ClockedRecord;
    let mut deleted = dao.read(kept).unwrap().unwrap();
    deleted.set_deleted(Some(atm_common::hlc::Hlc::parse("9000.0@aa").unwrap()));
    let written = dao.update(&deleted).unwrap();
    assert!(written.is_deleted(), "the record kept with its deletion");
    assert_eq!(dao.read(kept).unwrap(), None);
    let listed = every(&dao).unwrap();
    assert!(
        listed.iter().all(|t| t.id() != Some(kept)),
        "left out of the list"
    );
    assert_eq!(listed.len(), 1);
    assert_eq!(
        dao.count(&Query::new(), None).unwrap().total(),
        atm_common::task_page::ListCount::of_len(1)
    );
    let mut again = deleted.clone();
    again.set_deleted(None);
    again.set_clocks(serde_json::from_value(serde_json::json!({"name": "9500.0@bb"})).unwrap());
    let made = dao.create(&again).unwrap();
    assert!(!made.is_deleted() && made.deleted().is_none(), "{made:?}");
    assert!(
        dao.read(kept).unwrap().is_some(),
        "made again over its deletion"
    );
    assert!(matches!(
        dao.create(&again),
        Err(atm_common::Error::Conflict(_))
    ));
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

pub(crate) trait ChangeSetStore: Store {
    fn write_changes(&mut self, changes: &mut dyn FnMut() -> Result<ChangeSet>) -> Result<()>;

    fn archive_record(&self) -> Result<ProjectRecord>;
}

pub(crate) fn change<S: ChangeSetStore>(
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
    store.write_changes(&mut || Ok(change_set_of(&record, &archive, &work)))?;
    deferred.map_or(Ok(()), Err)
}

fn first_copies(record: &ProjectRecord) -> Vec<&Task> {
    let mut seen = std::collections::HashSet::new();
    record
        .tasks()
        .iter()
        .filter(|t| t.id().is_some_and(|id| seen.insert(id)))
        .collect()
}

fn departures(
    from_before: &ProjectRecord,
    from_after: &ProjectRecord,
    other_before: &ProjectRecord,
    other_after: &ProjectRecord,
) -> Vec<(Task, Option<Task>)> {
    let mut leaving: Vec<(usize, Task, Option<Task>)> = first_copies(from_before)
        .into_iter()
        .filter_map(|before| {
            let id = before.id()?;
            if from_after.task(id).is_some() {
                return None;
            }
            let moved = other_after
                .tasks()
                .iter()
                .position(|t| t.id() == Some(id))
                .filter(|_| other_before.task(id).is_none());
            let into = moved.map(|at| other_after.tasks()[at].clone());
            Some((moved.unwrap_or(usize::MAX), before.clone(), into))
        })
        .collect();
    leaving.sort_by_key(|(at, _, _)| *at);
    leaving
        .into_iter()
        .map(|(_, before, into)| (before, into))
        .collect()
}

fn change_set_of(record: &ProjectRecord, archive: &ProjectRecord, work: &ChangeData) -> ChangeSet {
    use crate::TaskPlace::{Archive, Working};
    let after = &work.record;
    let mut changes = ChangeSet::default();
    for before in first_copies(record) {
        if let Some(changed) = before.id().and_then(|id| after.task(id)) {
            changes.update(before.clone(), changed.clone());
        }
    }
    let archive_after = work.changed_archive();
    let came_back = |id: &TaskId| {
        archive.task(id).is_some() && archive_after.is_some_and(|a| a.task(id).is_none())
    };
    for made in first_copies(after) {
        if let Some(id) = made.id()
            && record.task(id).is_none()
            && !came_back(id)
        {
            let mut made = made.clone();
            if after.collection() != atm_common::Collection::Tasks {
                made.set_collection(after.collection());
            }
            changes.create(made);
        }
    }
    if after.collection() == atm_common::Collection::Tasks {
        changes.change_settings(record, after);
    }
    let no_archive = archive.with_tasks(Vec::new());
    let archive_now = archive_after.unwrap_or(&no_archive);
    for (before, moved) in departures(record, after, archive, archive_now) {
        changes.remove(Working, before, moved);
    }
    let Some(archive_after) = archive_after else {
        return changes;
    };
    for before in first_copies(archive) {
        if let Some(changed) = before.id().and_then(|id| archive_after.task(id)) {
            changes.update_archived(before.clone(), changed.clone());
        }
    }
    for (before, moved) in departures(archive, archive_after, record, after) {
        changes.remove(Archive, before, moved);
    }
    changes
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
