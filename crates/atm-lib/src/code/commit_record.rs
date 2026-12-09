//! Recording a commit that exists (`atm vcs commit --record`, T-343): the one a rebase or a cherry-pick made of the
//! task's commit, on the current branch, without committing anything.

use atm_common::py::{py_str, repr_str};
use atm_common::{Error, Result};
use atm_vcs::Vcs;
use serde_json::{Value, json};

use super::commit::{needs_git, record_on_task};
use crate::project::Project;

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
fn names_of(document: &atm_common::ProjectRecord, task: &atm_common::Task) -> Vec<String> {
    let id = task.get("id").map(py_str).unwrap_or_default();
    let mut names: Vec<String> = vec![id];
    if let (Some(key), Some(n)) = (
        atm_common::keys::key_of(document, task),
        atm_common::keys::number_of(task),
    ) {
        names.push(key);
        names.extend(
            document
                .setting("key_history")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|p| atm_common::ids::task_key(p, n)),
        );
        names.extend(
            task.get("aliases")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from),
        );
    }
    names
}

/// `atm vcs commit --record`: record an existing commit on the current branch on the task. Returns `{task, commit,
/// recorded, summary, hint}`: the hint when the commit's message names the task by none of its names.
///
/// # Errors
/// No git repository, an option given as the revision, no such commit, one not on the current branch.
pub fn record_commit(
    project: &mut Project,
    vcs: Option<&Vcs>,
    task_id: &str,
    rev: &str,
) -> Result<Value> {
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
            &sha[..7.min(sha.len())]
        )));
    }
    let text = vcs.message(&commit)?;
    let task = record_on_task(project, task_id, &sha)?;
    let names = names_of(project.store().document()?, &task);
    let shown = names.get(1).unwrap_or(&names[0]).clone();
    let hint = (!names.iter().any(|n| mentions(&text, n)))
        .then(|| format!("its message doesn't mention {shown}: is it the task's commit?"));
    let summary = text.lines().next().unwrap_or_default();
    Ok(json!({"task": names[0], "commit": sha, "recorded": true, "summary": summary, "hint": hint}))
}

#[cfg(test)]
mod tests;
