//! What a status change tells about what follows it: the tasks a finished one made ready, the archive hint, and what
//! to do about a task reopened in a closed sprint.

use atm_common::archive::{ArchiveHint, archive_hint};
use atm_common::py::repr_str;
use atm_common::rules::{ArchivedTask, ForeignDependency, unfinished_dependencies};
use atm_common::time::format_iso;
use atm_common::{ForeignReference, Kind, Result, Task, Vocabulary, task_id as id_of};
use atm_db::working::ChangeData;

/// The to-do tasks waiting on `task_id` whose dependencies are now all done.
pub(super) fn newly_ready(
    vocab: &Vocabulary,
    tasks: &[&Task],
    task_id: &str,
    archived: &ArchivedTask,
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> Result<Vec<String>> {
    let mut ready = Vec::new();
    for t in tasks {
        let waits = t.dependencies().any(|d| d == task_id);
        if waits
            && t.kind(vocab) == Some(Kind::Todo)
            && unfinished_dependencies(vocab, tasks, t, archived, foreign)?.is_empty()
            && let Some(id) = id_of(t)
        {
            ready.push(id.to_string());
        }
    }
    Ok(ready)
}

/// What to do about `task`, reopened in a closed sprint: open where the loop's default selection never looks (T-330).
pub(super) fn stranded(vocab: &Vocabulary, task: &Task, task_id: &str) -> Option<String> {
    let sprint = vocab
        .sprint_of(task)
        .filter(|s| s.state() == atm_common::SprintState::Closed)?;
    let name = sprint.id();
    Some(format!(
        "{task_id} is now open in the closed sprint {}, where the loop won't take it: atm sprint move {task_id} --to \
         backlog (or --to active)",
        repr_str(name)
    ))
}

/// The archive hint after done (`atm db archive` would move …), at most once a day per clone (CLI-5.2), so a loop
/// doesn't repeat it: given, it is recorded as today's.
pub(super) fn archive_hint_once(
    work: &mut ChangeData,
    vocab: &Vocabulary,
    now: i64,
) -> Option<ArchiveHint> {
    let hint = archive_hint(&work.record, vocab, work.size(), now)?;
    let today: String = format_iso(now).chars().take(10).collect();
    if work.coordination.hint("archive") == Some(today.as_str()) {
        return None;
    }
    work.coordination.set_hint("archive", &today);
    Some(hint)
}
