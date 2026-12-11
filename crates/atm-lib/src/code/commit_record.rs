//! Recording a commit that exists (`atm vcs commit --record`, T-343): the one a rebase or a cherry-pick made of the
//! task's commit, on the current branch, without committing anything.

use super::commit::{needs_git, record_on_task, short_id};
use crate::project::Project;
use atm_common::py::repr_str;
use atm_common::{CommitSha, Error, Result, TaskId};
use atm_vcs::Vcs;

/// Whether `id` appears in `text` as a whole word (not inside a longer ID: no letter, digit, `_` or `-` on either
/// side).
fn mentions(text: &str, id: &str) -> bool {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '-');
    text.match_indices(id).any(|(at, _)| {
        !part(text[..at].chars().next_back()) && !part(text[at + id.len()..].chars().next())
    })
}

/// The names a commit's message may call the task by: its ID, and with task keys (ADR-007 §9) its key, the key with
/// each earlier prefix, and its aliases. The first after the ID is the one shown.
fn names_of(record: &atm_common::ProjectRecord, task: &atm_common::Task) -> Vec<String> {
    let id = task.id().map(ToString::to_string).unwrap_or_default();
    let mut names: Vec<String> = vec![id];
    if let (Some(key), Some(n)) = (
        atm_common::keys::key_of(record, task),
        atm_common::keys::number_of(task),
    ) {
        names.push(key.to_string());
        names.extend(
            record
                .key_history()
                .map(|p| atm_common::ids::task_key(p, n)),
        );
        names.extend(task.aliases().map(ToString::to_string));
    }
    names
}

/// An existing commit `atm vcs commit --record` recorded on a task. `--json` prints it as it is, every field always
/// there (ATM-679, audit C11): `hint` null when there is none.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RecordedCommit {
    /// The task's stored ID
    pub task: TaskId,
    /// Its full object ID
    pub commit: CommitSha,
    /// The commit message's first line
    pub summary: String,
    /// Always true: what a reader of `--json` checks that the commit was recorded by
    pub recorded: bool,
    /// When the message names the task by none of its names: whether it is the task's commit at all
    pub hint: Option<String>,
}

impl RecordedCommit {
    /// What `atm vcs commit --record` says: the task, the commit's short ID and its summary, then the hint
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let line = format!(
            "{}: recorded {} {}",
            self.task,
            short_id(self.commit.as_str()),
            self.summary
        );
        std::iter::once(line.trim_end().to_string())
            .chain(self.hint.iter().map(|hint| format!("  {hint}")))
            .collect()
    }
}

/// `atm vcs commit --record`: record an existing commit on the current branch on the task, with a hint when the
/// commit's message names the task by none of its names.
///
/// # Errors
/// No git repository, an option given as the revision, no such commit, one not on the current branch.
pub fn record_commit(
    project: &mut Project,
    vcs: Option<&Vcs>,
    task_id: &TaskId,
    rev: &str,
) -> Result<RecordedCommit> {
    let vcs = needs_git(vcs)?;
    let given = atm_vcs::Rev::new(rev).map_err(|_| {
        Error::Invalid(format!(
            "--record takes a revision, not an option: {}",
            repr_str(rev)
        ))
    })?;
    let sha = vcs
        .resolve(&given)
        .ok_or_else(|| Error::failed(format!("no commit {rev} in this repository")))?;
    let commit = atm_vcs::Rev::object_id(&sha)?;
    if !vcs.in_history(&commit) {
        return Err(Error::failed(format!(
            "{} is not on the current branch (an ancestor of HEAD)",
            short_id(&sha)
        )));
    }
    let text = vcs.message(&commit)?;
    let sha = CommitSha::parse(&sha)?;
    let task = record_on_task(project, task_id, &sha)?;
    let names = names_of(project.store().record()?, &task);
    let shown = names.get(1).unwrap_or(&names[0]).clone();
    let hint = (!names.iter().any(|n| mentions(&text, n)))
        .then(|| format!("its message doesn't mention {shown}: is it the task's commit?"));
    let summary = text.lines().next().unwrap_or_default().to_string();
    Ok(RecordedCommit {
        task: task.id().unwrap_or(task_id).clone(),
        commit: sha,
        summary,
        recorded: true,
        hint,
    })
}

#[cfg(test)]
mod tests;
