//! Committing a task's files (`atm vcs commit`): exactly the files named, with tasks.json (and the inbox, when git has
//! it), under the workflow's message, then the commit recorded on the task.

use atm_common::edits::touch;
use atm_common::py::{py_str, strip};
use atm_common::vocabulary::workflow_of;
use atm_common::{Error, Result, TASK_DIR, TASKS_FILE, Task};
use atm_db::working::ChangeData;
use atm_vcs::Vcs;
use serde_json::{Value, json};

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
    let actor = project.actor().map(String::from);
    let stamp = project.now_iso();
    project.change(|work: &mut ChangeData| {
        let at = task_at(work, task_id)?;
        let Some(task) = work.tasks()[at].as_object_mut() else {
            return Ok(Task::new());
        };
        task.insert("commit".into(), json!(sha));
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
    let store = project.store().read_claims();
    for claim in store
        .get("claims")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|c| c.values())
    {
        let owner_task = claim
            .get("task")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let agent = claim.get("agent").and_then(Value::as_str);
        if !claim.is_object() || owner_task == task_id || agent == project.actor() {
            continue;
        }
        let other = project.store().get_task(owner_task)?;
        let listed: Vec<&str> = other
            .and_then(|t| t.get("files"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for path in &changed {
            let owner = listed.iter().find(|f| {
                let f = f.trim_end_matches('/');
                path == f || path.starts_with(&format!("{f}/"))
            });
            if let Some(owner) = owner {
                return Err(Error::failed(format!(
                    "--dir would commit {path}, which {owner_task} lists ({owner}), claimed by {}: name your own files with --file",
                    atm_common::py::py_str_opt(claim.get("agent"))
                )));
            }
        }
    }
    Ok(changed)
}

/// `atm vcs commit`: commit exactly `files` (relative to the repository) plus tasks.json, with the workflow's message,
/// then record the commit on the task. Returns `{task, commit, message, files}`.
///
/// # Errors
/// No git repository or no files, an unknown task, an empty message, what git refuses.
pub fn commit_task(
    project: &mut Project,
    vcs: Option<&Vcs>,
    task_id: &str,
    files: &[String],
    message: Option<&str>,
) -> Result<Value> {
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
    let meta = store
        .document()?
        .get("meta")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let workflow = workflow_of(&meta)?;
    let template = workflow
        .as_ref()
        .and_then(|w| w.get("commit_template"))
        .map_or_else(|| "feat({id}): {name}".to_string(), py_str);
    let mut text = message.map_or(template, String::from);
    // `{id}` is how people know the task: its key with task keys (ADR-007 §9), `{uuid}` its stored ID
    let key = atm_common::keys::key_of(store.document()?, &task);
    for key_name in ["id", "name", "phase", "type"] {
        let value = match (key_name, &key) {
            ("id", Some(k)) => k.clone(),
            _ => task.get(key_name).map(py_str).unwrap_or_default(),
        };
        text = text.replace(&format!("{{{key_name}}}"), &value);
    }
    text = text.replace("{uuid}", &task.get("id").map(py_str).unwrap_or_default());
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
    Ok(json!({"task": task.get("id"), "commit": sha, "message": text, "files": picked}))
}

/// The commit the project's working copy at `root` is on, by its full object ID, through the project's version
/// control; none outside a repository. A front end names a revision so (ATM-671) without knowing which VCS it is.
#[must_use]
pub fn head_commit(root: &std::path::Path) -> Option<String> {
    Vcs::git(root).head()
}

#[cfg(test)]
mod tests;
