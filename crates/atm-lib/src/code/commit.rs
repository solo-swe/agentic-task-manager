use atm_common::project_info::{DEFAULT_COMMIT_TEMPLATE, TrailerRule, Workflow};
use atm_common::{
    Claim, CommitSha, Error, ProjectPath, Result, TASK_DIR, TASKS_FILE, Task, TaskId,
};
use atm_db::working::ChangeData;
use atm_vcs::Vcs;

use crate::lookup::{no_task, task_at};
use crate::project::Project;

pub(super) fn needs_git(vcs: Option<&Vcs>) -> Result<&Vcs> {
    vcs.filter(|v| v.in_repository())
        .ok_or_else(|| Error::failed("atm vcs commit needs a git repository"))
}

fn commit_message(text: &str, trailers: Option<&TrailerRule>) -> String {
    match trailers {
        Some(TrailerRule::Forbid) => {
            let kept: Vec<&str> = text
                .lines()
                .filter(|line| !line.trim().to_lowercase().starts_with("co-authored-by:"))
                .collect();
            kept.join("\n").trim_end().to_string()
        }
        Some(TrailerRule::Require(rule)) => {
            let lines: Vec<&str> = text.lines().collect();
            let missing: Vec<&str> = rule
                .lines()
                .iter()
                .map(String::as_str)
                .filter(|l| !lines.contains(l))
                .collect();
            if missing.is_empty() {
                text.to_string()
            } else {
                format!("{}\n\n{}", text.trim_end(), missing.join("\n"))
            }
        }
        None => text.to_string(),
    }
}

pub(super) fn record_on_task(
    project: &mut Project,
    task_id: &TaskId,
    sha: &CommitSha,
) -> Result<Task> {
    let actor = project.actor().cloned();
    let stamp = project.now();
    project.change(|work: &mut ChangeData| {
        let at = task_at(work, task_id)?;
        let task = &mut work.tasks()[at];
        task.record_commit(sha);
        task.touch(actor.as_ref(), stamp);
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
) -> Result<Vec<ProjectPath>> {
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
    task_id: &TaskId,
    folders: &[String],
    cwd: &std::path::Path,
) -> Result<Vec<ProjectPath>> {
    let changed = needs_git(vcs)?.changes_under(folders, Some(cwd))?;
    for claim in project.local_record().read().claims() {
        let Some(owner_task) = claim.task() else {
            continue;
        };
        if claim == Claim::default() || owner_task == task_id || claim.agent() == project.actor() {
            continue;
        }
        let other = project.store().get_task(owner_task)?;
        let listed: Vec<&str> = other
            .into_iter()
            .flat_map(Task::listed_files)
            .map(ProjectPath::as_str)
            .collect();
        for path in &changed {
            let owner = listed.iter().find(|f| {
                let f = f.trim_end_matches('/');
                path == f || path.as_str().starts_with(&format!("{f}/"))
            });
            if let Some(owner) = owner {
                return Err(Error::failed(format!(
                    "--dir would commit {path}, which {owner_task} lists ({owner}), claimed by {}: name your own files with --file",
                    claim
                        .agent()
                        .map_or_else(|| "None".to_string(), ToString::to_string)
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
    pub task: TaskId,
    /// Its full object ID
    pub commit: CommitSha,
    pub message: String,
    /// What went in, relative to the repository: the files named, the task file, and the inbox when git has it
    pub files: Vec<ProjectPath>,
    /// Said when a message given doesn't name the task the way a review reads it from a subject.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

impl TaskCommit {
    /// What `atm vcs commit` says: the task, the commit's short ID and its message's first line.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "{}: committed {} {}",
            self.task,
            short_id(self.commit.as_str()),
            self.message.lines().next().unwrap_or_default()
        )
    }
}

pub(super) fn short_id(commit: &str) -> &str {
    &commit[..7.min(commit.len())]
}

/// `atm vcs commit`: commit exactly `files` (relative to the repository, checked again as a commit checks them) plus
/// tasks.json, with the workflow's message, then record the commit on the task.
///
/// # Errors
/// No git repository or no files, an unknown task, an empty message, what git refuses.
pub fn commit_task(
    project: &mut Project,
    vcs: Option<&Vcs>,
    task_id: &TaskId,
    files: &[ProjectPath],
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
    let workflow = store.record()?.info().workflow()?;
    let template = workflow
        .as_ref()
        .and_then(Workflow::commit_template)
        .unwrap_or(DEFAULT_COMMIT_TEMPLATE)
        .to_string();
    let mut text = message.map_or(template, String::from);
    let key = atm_common::keys::key_of(store.record()?, &task);
    let stored_id = task.id().map(ToString::to_string).unwrap_or_default();
    let named_by = key
        .clone()
        .or_else(|| atm_common::TaskKey::parse(&stored_id).ok());
    for (placeholder, value) in [
        (
            "{id}",
            key.map_or_else(|| stored_id.clone(), |key| key.to_string()),
        ),
        ("{name}", task.name().unwrap_or_default().to_string()),
        ("{phase}", task.phase().unwrap_or_default()),
        (
            "{type}",
            task.task_type()
                .map(ToString::to_string)
                .unwrap_or_default(),
        ),
    ] {
        text = text.replace(placeholder, &value);
    }
    text = text.replace("{uuid}", &stored_id);
    let text = commit_message(&text, workflow.as_ref().and_then(Workflow::trailers));
    if text.trim().is_empty() {
        return Err(Error::Invalid("the commit message is empty".into()));
    }
    let warning = message.and_then(|_| subject_warning(&text, named_by.as_ref()));
    let named: Vec<String> = files.iter().map(ToString::to_string).collect();
    let mut picked = vcs.paths(&named, None)?;
    let task_file = ProjectPath::parse(&format!("{TASK_DIR}/{TASKS_FILE}"))?;
    if !picked.contains(&task_file) {
        picked.push(task_file);
    }
    for name in [
        atm_common::inbox::INBOX_FILE,
        atm_common::inbox::INBOX_ARCHIVE_FILE,
    ] {
        let file = ProjectPath::parse(&format!("{TASK_DIR}/{name}"))?;
        if !picked.contains(&file)
            && (vcs.tracked(&file) == Some(true) || vcs.file_stamp(&file).is_some())
        {
            picked.push(file);
        }
    }
    let made = vcs.commit(&picked, &text)?;
    let sha = CommitSha::of(&made);
    let task = record_on_task(project, task_id, &sha)?;
    if let Ok(mut reviews) = crate::reviews::store(project) {
        let _ = crate::reviews::reanchor_live(&mut *reviews, &made, &**vcs);
    }
    Ok(TaskCommit {
        task: task.id().unwrap_or(task_id).clone(),
        commit: sha,
        message: text,
        files: picked,
        warning,
    })
}

fn subject_warning(message: &str, task: Option<&atm_common::TaskKey>) -> Option<String> {
    let task = task?;
    (atm_review::code_review::subject_task(message).as_ref() != Some(task)).then(|| {
        format!(
            "the subject doesn't name {task} as its scope, so a review knows this commit's lines as {task}'s only by \
             the record on it: write it as `feat({task}): …`"
        )
    })
}

#[cfg(test)]
mod tests;
