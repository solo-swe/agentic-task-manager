//! Committing a task's files (`atm vcs commit`): exactly the files named, with tasks.json (and the inbox, when git has
//! it), under the workflow's message, then the commit recorded on the task.

use atm_common::edits::touch;
use atm_common::py::{py_str, strip};
use atm_common::{Actor, Claim, Error, Result, TASK_DIR, TASKS_FILE, Task};
use atm_db::working::ChangeData;
use atm_vcs::Vcs;
use serde_json::Value;

use crate::lookup::{no_task, task_at};
use crate::project::Project;

/// The version control, when it is a repository: committing needs one.
pub(super) fn needs_git(vcs: Option<&Vcs>) -> Result<&Vcs> {
    vcs.filter(|v| v.in_repository())
        .ok_or_else(|| Error::failed("atm vcs commit needs a git repository"))
}

/// Apply the workflow's trailer rule: `forbid` removes Co-Authored-By lines, `{require}` adds the missing lines.
fn commit_message(text: &str, trailers: Option<&Value>) -> String {
    match trailers {
        Some(Value::String(rule)) if rule == "forbid" => {
            let kept: Vec<&str> = text
                .lines()
                .filter(|line| !strip(line).to_lowercase().starts_with("co-authored-by:"))
                .collect();
            kept.join("\n").trim_end().to_string()
        }
        Some(Value::Object(rule)) => {
            let lines: Vec<&str> = text.lines().collect();
            let missing: Vec<String> = rule
                .get("require")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(py_str)
                .filter(|l| !lines.contains(&l.as_str()))
                .collect();
            if missing.is_empty() {
                text.to_string()
            } else {
                format!("{}\n\n{}", text.trim_end(), missing.join("\n"))
            }
        }
        _ => text.to_string(),
    }
}

/// The task's commit is `sha` (known only once the commit exists: a change for the next commit). Returns the task.
pub(super) fn record_on_task(project: &mut Project, task_id: &str, sha: &str) -> Result<Task> {
    let actor = project.actor().map(ToString::to_string);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let at = task_at(work, task_id)?;
        let task = &mut work.tasks()[at];
        task.record_commit(sha);
        touch(task, actor.as_deref(), &stamp);
        Ok(task.clone())
    })
}

/// The files named relative to `cwd`, relative to the repository instead (what [`commit_task`] takes), checked as a
/// commit checks them.
///
/// # Errors
/// No git repository; what the version control refuses.
pub fn repository_paths(
    vcs: Option<&Vcs>,
    files: &[String],
    cwd: &std::path::Path,
) -> Result<Vec<String>> {
    needs_git(vcs)?.paths(files, Some(cwd))
}

/// `atm vcs commit --dir` (T-405): every changed file under the folders, relative to the repository. Refused as a
/// whole when one of them is a file another agent's claimed task lists in its `files` (the file, or a folder holding
/// it): another agent's unfinished work in the same tree.
///
/// # Errors
/// No git repository; what the version control refuses; a file another agent's claimed task lists.
pub fn folder_changes(
    project: &Project,
    vcs: Option<&Vcs>,
    task_id: &str,
    folders: &[String],
    cwd: &std::path::Path,
) -> Result<Vec<String>> {
    let changed = needs_git(vcs)?.changes_under(folders, Some(cwd))?;
    for claim in project.store().read_coordination().claims() {
        let owner_task = claim.task().unwrap_or_default();
        // An entry with nothing in it (one that isn't an object) is nobody's claim
        if claim == Claim::default()
            || owner_task == task_id
            || claim.agent().map(Actor::from).as_ref() == project.actor()
        {
            continue;
        }
        let other = project.store().get_task(owner_task)?;
        let listed: Vec<&str> = other.into_iter().flat_map(Task::files).collect();
        for path in &changed {
            let owner = listed.iter().find(|f| {
                let f = f.trim_end_matches('/');
                path == f || path.starts_with(&format!("{f}/"))
            });
            if let Some(owner) = owner {
                return Err(Error::failed(format!(
                    "--dir would commit {path}, which {owner_task} lists ({owner}), claimed by {}: name your own files with --file",
                    claim.agent().unwrap_or("None")
                )));
            }
        }
    }
    Ok(changed)
}

/// A commit `atm vcs commit` made for a task and recorded on it: `--json` prints it as it is.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TaskCommit {
    /// The task's stored ID
    pub task: String,
    /// Its full object ID
    pub commit: String,
    pub message: String,
    /// What went in, relative to the repository: the files named, the task file, and the inbox when git has it
    pub files: Vec<String>,
}

impl TaskCommit {
    /// What `atm vcs commit` says: the task, the commit's short ID and its message's first line.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "{}: committed {} {}",
            self.task,
            short_id(&self.commit),
            self.message.lines().next().unwrap_or_default()
        )
    }
}

/// A commit's short ID, as git shows it: its first seven characters.
pub(super) fn short_id(commit: &str) -> &str {
    &commit[..7.min(commit.len())]
}

/// `atm vcs commit`: commit exactly `files` (relative to the repository) plus tasks.json, with the workflow's message,
/// then record the commit on the task.
///
/// # Errors
/// No git repository or no files, an unknown task, an empty message, what git refuses.
pub fn commit_task(
    project: &mut Project,
    vcs: Option<&Vcs>,
    task_id: &str,
    files: &[String],
    message: Option<&str>,
) -> Result<TaskCommit> {
    let vcs = needs_git(vcs)?;
    if files.is_empty() {
        return Err(Error::Invalid(
            "atm vcs commit needs --file (once per file the task changed), --dir FOLDER, or --record REV".into(),
        ));
    }
    let store = project.store();
    let task = if let Some(task) = store.get_task(task_id)? {
        task.clone()
    } else {
        return Err(no_task(
            task_id,
            store.get_archived_task(task_id)?.is_some(),
        ));
    };
    let workflow = store.document()?.workflow()?;
    let template = workflow
        .as_ref()
        .and_then(|w| w.get("commit_template"))
        .map_or_else(|| "feat({id}): {name}".to_string(), py_str);
    let mut text = message.map_or(template, String::from);
    // `{id}` is how people know the task: its key with task keys (ADR-007 §9), `{uuid}` its stored ID
    let key = atm_common::keys::key_of(store.document()?, &task);
    let stored_id = task.id().unwrap_or_default();
    for (placeholder, value) in [
        ("{id}", key.clone().unwrap_or_else(|| stored_id.to_string())),
        ("{name}", task.name().unwrap_or_default().to_string()),
        ("{phase}", task.phase().unwrap_or_default()),
        ("{type}", task.task_type().unwrap_or_default().to_string()),
    ] {
        text = text.replace(placeholder, &value);
    }
    text = text.replace("{uuid}", stored_id);
    let text = commit_message(&text, workflow.as_ref().and_then(|w| w.get("trailers")));
    if strip(&text).is_empty() {
        return Err(Error::Invalid("the commit message is empty".into()));
    }
    let mut picked = vcs.paths(files, None)?;
    let task_file = format!("{TASK_DIR}/{TASKS_FILE}");
    if !picked.contains(&task_file) {
        picked.push(task_file);
    }
    // The inbox goes along too (ATM-760): an injection changes it with the tasks it names. Only a file there or tracked
    // (git refuses to commit a path it knows nothing of); one unchanged commits nothing
    for name in [
        atm_common::inbox::INBOX_FILE,
        atm_common::inbox::INBOX_ARCHIVE_FILE,
    ] {
        let file = format!("{TASK_DIR}/{name}");
        if !picked.contains(&file)
            && (vcs.tracked(&file) == Some(true) || vcs.file_stamp(&file).is_some())
        {
            picked.push(file);
        }
    }
    let sha = vcs.commit(&picked, &text)?;
    let task = record_on_task(project, task_id, &sha)?;
    Ok(TaskCommit {
        task: task.id().unwrap_or(task_id).to_string(),
        commit: sha,
        message: text,
        files: picked,
    })
}

/// The commit the project's working copy at `root` is on, by its full object ID, through the project's version
/// control; none outside a repository. A front end names a revision so (ATM-671) without knowing which VCS it is.
#[must_use]
pub fn head_commit(root: &std::path::Path) -> Option<String> {
    Vcs::git(root).head()
}

#[cfg(test)]
mod tests;
