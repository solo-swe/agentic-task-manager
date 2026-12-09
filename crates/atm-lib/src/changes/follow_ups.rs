//! What a status change tells about what follows it: the tasks a finished one made ready, the archive hint, and what
//! to do about a task reopened in a closed sprint.

use atm_common::archive::archive_hint;
use atm_common::py::repr_str;
use atm_common::rules::{ArchivedTask, unfinished_dependencies};
use atm_common::time::format_iso;
use atm_common::{Kind, Result, Task, Vocabulary, task_id as id_of};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use crate::leases::section;

/// The to-do tasks waiting on `task_id` whose dependencies are now all done.
pub(super) fn newly_ready(
    vocab: &Vocabulary,
    tasks: &[&Task],
    task_id: &str,
    archived: &ArchivedTask,
) -> Result<Vec<String>> {
    let mut ready = Vec::new();
    for t in tasks {
        let waits =
            atm_common::rules::contains(t.get("dependencies").filter(|d| d.is_array()), task_id);
        if waits
            && vocab.kind_of(t.get("status")) == Some(Kind::Todo)
            && unfinished_dependencies(vocab, tasks, t, archived)?.is_empty()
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
        .filter(|s| s.get("state").and_then(Value::as_str) == Some("closed"))?;
    let name = sprint.get("id").and_then(Value::as_str).unwrap_or_default();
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
) -> Option<Value> {
    let hint = archive_hint(&work.document, vocab, work.size(), now)?;
    let today: String = format_iso(now).chars().take(10).collect();
    let hints = section(&mut work.claims_store, "hints");
    if hints.get("archive").and_then(Value::as_str) == Some(today.as_str()) {
        return None;
    }
    hints.insert("archive".into(), json!(today));
    Some(hint)
}
