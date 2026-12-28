mod kept;
mod unarchive;

pub use unarchive::{UnarchiveReport, unarchive_tasks};

use std::collections::HashSet;

use atm_common::archive::{ArchiveMode, archivable_by};
use atm_common::keys::{keys_format, next_task_number};
use atm_common::{Error, Instant, ProjectRecord, Result, SprintId, Task, TaskId, Vocabulary};
use atm_db::ArchiveSupport;
use atm_db::working::ChangeData;
use serde::Serialize;

use crate::edit::next_free_number;
use crate::project::Project;
use kept::kept_finished;

/// What `atm db archive` did, or would do. A task's ID is none for a task stored without one, which the schema refuses
/// but a file edited by hand can hold (two such tasks are the same task here, as they always were).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveReport {
    /// The IDs of the tasks moved (or that would move).
    pub moved: Vec<Option<TaskId>>,
    /// The tasks found in both files, whose archive copy was dropped.
    pub duplicates_dropped: Vec<Option<TaskId>>,
    /// The finished tasks that stay, and why, in file order.
    pub kept: Vec<KeptTask>,
    /// The task data's stored size afterwards.
    pub sizes: atm_db::StoredSize,
}

/// A finished task that stays in `tasks.json` when the others are archived, and why (T-352): `--json` serves it as
/// it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KeptTask {
    pub id: Option<TaskId>,
    /// In words: `in open PR #7`, `finished in the last 14 days`, …
    pub reason: String,
}

/// What `atm db archive` is asked for.
#[derive(Debug, Clone, Default)]
pub struct ArchiveRequest {
    /// Only the finished tasks of these sprints (`--sprint`), each named in any case.
    pub sprints: Vec<SprintId>,
    /// Only those finished before this date or time (`--before`).
    pub before: Option<String>,
    /// Keep those finished in the last this many days (`--keep-days`), instead of `meta.archive.keep_days`.
    pub keep_days: Option<f64>,
    /// Only say what would move (`--dry-run`).
    pub dry_run: bool,
}

fn id_of(task: &Task) -> Option<TaskId> {
    task.id().cloned()
}

fn drop_duplicates(tasks: &[Task], archive: &mut ProjectRecord) -> Vec<Option<TaskId>> {
    let ids: Vec<Option<TaskId>> = tasks.iter().map(id_of).collect();
    let archived = archive.tasks_mut();
    let dropped: Vec<Option<TaskId>> = archived
        .iter()
        .map(id_of)
        .filter(|id| ids.contains(id))
        .collect();
    archived.retain(|t| !ids.contains(&id_of(t)));
    dropped
}

fn parse_before(before: Option<&str>) -> Result<Option<Instant>> {
    let Some(before) = before.filter(|b| !b.is_empty()) else {
        return Ok(None);
    };
    let text = if before.contains('T') {
        before.to_string()
    } else {
        format!("{before}T00:00:00Z")
    };
    Instant::parse(&text)
        .map(Some)
        .ok_or_else(|| Error::Invalid(format!("--before {before}: use a date like 2026-05-01")))
}

struct ArchivePlan {
    moving: Vec<Task>,
    dropped: Vec<Option<TaskId>>,
    kept: Vec<KeptTask>,
}

struct ArchiveSource<'a> {
    settings: &'a atm_common::Project,
    vocab: &'a Vocabulary,
    tasks: &'a [Task],
}

fn plan_archive(
    source: &ArchiveSource,
    archive: &mut ProjectRecord,
    request: &ArchiveRequest,
    before: Option<Instant>,
    now: Instant,
) -> Result<ArchivePlan> {
    let ArchiveSource {
        settings,
        vocab,
        tasks,
    } = *source;
    let dropped = drop_duplicates(tasks, archive);
    let mut moving: Vec<Task> =
        archivable_by(settings, tasks, vocab, before, request.keep_days, now)
            .into_iter()
            .cloned()
            .collect();
    let mut names = None;
    if !request.sprints.is_empty() {
        let mut chosen = HashSet::new();
        for name in &request.sprints {
            let Some(sprint) = vocab.find_sprint(name) else {
                return Err(Error::Invalid(format!(
                    "no sprint {}",
                    atm_common::quote::quoted(name.as_str())
                )));
            };
            chosen.insert(sprint.id().clone());
        }
        moving.retain(|t| vocab.sprint_id_of(t).is_some_and(|id| chosen.contains(id)));
        names = Some(chosen);
    }
    let kept = kept_finished(
        source,
        &moving,
        before,
        request.keep_days,
        names.as_ref(),
        now,
    );
    Ok(ArchivePlan {
        moving,
        dropped,
        kept,
    })
}

fn write_archive(
    work: &mut ChangeData,
    mut archive: ProjectRecord,
    moving: Vec<Task>,
    now: Instant,
) -> Result<()> {
    let ids: Vec<Option<TaskId>> = moving.iter().map(id_of).collect();
    work.moving_into_archive();
    if keys_format(work.record.info()) {
        let next = next_task_number(&work.record, archive.tasks())?;
        work.record.set_next_number(next);
    } else {
        let next = next_free_number(&work.record);
        work.record.set_next_id(next);
    }
    archive.set_archived_at(now);
    archive.tasks_mut().extend(moving);
    let count = archive.tasks().len() as u64;
    work.tasks().retain(|t| !ids.contains(&id_of(t)));
    work.record.set_archived_count(count);
    *work.archive()? = archive;
    Ok(())
}

pub(crate) fn keeps_an_archive(project: &Project) -> Result<()> {
    match project.store().capabilities().archive {
        ArchiveSupport::Kept => Ok(()),
        ArchiveSupport::NotNeeded(why) => Err(Error::failed(why)),
    }
}

/// Whether the project keeps an archive, as the dashboard is told it (ATM-1216).
#[must_use]
pub fn archive_mode(project: &Project) -> ArchiveMode {
    match project.store().capabilities().archive {
        ArchiveSupport::Kept => ArchiveMode::Kept,
        ArchiveSupport::NotNeeded(_) => ArchiveMode::NotNeeded,
    }
}

/// `atm db archive`: move the finished tasks (DM-5.1) to the archive, those of the sprints asked for only and
/// finished before `before` if given, keeping those finished in the last keep days. With `dry_run`, only what it
/// would do.
///
/// # Errors
/// A `--before` that isn't a date, an unknown sprint, a store error.
pub fn archive_finished(project: &mut Project, request: &ArchiveRequest) -> Result<ArchiveReport> {
    keeps_an_archive(project)?;
    let before = parse_before(request.before.as_deref())?;
    let now = project.now();
    if request.dry_run {
        let data = project.data();
        let mut archive = ProjectRecord::of(atm_common::Project::default(), data.archived_tasks()?);
        let source = ArchiveSource {
            settings: &data.settings(&project.settings()?),
            vocab: &data.vocabulary()?,
            tasks: &data.tasks(&atm_db::Query::new())?,
        };
        let ArchivePlan {
            moving,
            dropped,
            kept,
        } = plan_archive(&source, &mut archive, request, before, now)?;
        return Ok(ArchiveReport {
            moved: moving.iter().map(id_of).collect(),
            duplicates_dropped: dropped,
            kept,
            sizes: data.store().stored_size(),
        });
    }
    let (moved, duplicates_dropped, kept) =
        crate::changes::change_every_task(project, |work: &mut ChangeData| {
            let record = work.record.clone();
            let mut archive = work.archive()?.clone();
            let source = ArchiveSource {
                settings: record.info(),
                vocab: &Vocabulary::of_record(&record)?,
                tasks: record.tasks(),
            };
            let ArchivePlan {
                moving,
                dropped,
                kept,
            } = plan_archive(&source, &mut archive, request, before, now)?;
            let ids: Vec<Option<TaskId>> = moving.iter().map(id_of).collect();
            if !moving.is_empty() || !dropped.is_empty() {
                write_archive(work, archive, moving, now)?;
            }
            Ok((ids, dropped, kept))
        })?;
    Ok(ArchiveReport {
        moved,
        duplicates_dropped,
        kept,
        sizes: project.store().stored_size(),
    })
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
