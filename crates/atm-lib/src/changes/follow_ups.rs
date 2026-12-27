use atm_common::archive::{ArchiveHint, archive_hint};
use atm_common::quote::quoted;
use atm_common::rules::{ArchivedTask, ForeignDependency, unfinished_dependencies};
use atm_common::{ForeignReference, Instant, Kind, Result, Task, TaskId, Vocabulary};
use atm_db::working::ChangeData;

pub(super) fn newly_ready(
    vocab: &Vocabulary,
    tasks: &[&Task],
    task_id: &TaskId,
    archived: &ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Vec<TaskId>> {
    let mut ready = Vec::new();
    for t in tasks {
        let waits = t.dependencies().any(|d| d == task_id);
        if waits
            && t.kind(vocab) == Some(Kind::Todo)
            && unfinished_dependencies(vocab, tasks, t, archived, foreign)?.is_empty()
            && let Some(id) = t.id()
        {
            ready.push(id.clone());
        }
    }
    Ok(ready)
}

pub(super) fn stranded(vocab: &Vocabulary, task: &Task, task_id: &TaskId) -> Option<String> {
    let sprint = vocab
        .sprint_of(task)
        .filter(|s| s.state() == atm_common::SprintState::Closed)?;
    let name = sprint.id().as_str();
    Some(format!(
        "{task_id} is now open in the closed sprint {}, where the loop won't take it: atm sprint move {task_id} --to \
         backlog (or --to active)",
        quoted(name)
    ))
}

pub(super) fn archive_hint_once(
    work: &mut ChangeData,
    vocab: &Vocabulary,
    now: Instant,
) -> Option<ArchiveHint> {
    let hint = archive_hint(
        work.record.info(),
        work.record.tasks(),
        vocab,
        work.size(),
        now,
    )?;
    let today: String = now.to_string().chars().take(10).collect();
    if work.coordination.hint("archive") == Some(today.as_str()) {
        return None;
    }
    work.coordination.set_hint("archive", &today);
    Some(hint)
}
