//! The repository's web address (`meta.repository`, `atm vcs repository`): what the dashboard's commit and PR links
//! are made from, the tasks' PR links moving with it when it moves (T-273), and the base branch a workflow defaults to.

use atm_common::py::{py_str, repr_str};
use atm_common::repository::{move_pr_links, repository_url};
use atm_common::{Error, Result};
use atm_db::working::ChangeData;
use atm_vcs::Vcs;
use serde_json::{Value, json};

use crate::project::Project;

/// `atm vcs repository`: `meta.repository`, if set.
///
/// # Errors
/// A task file that can't be read.
pub fn get_repository(project: &Project) -> Result<Option<String>> {
    Ok(project.store().document()?["meta"]
        .get("repository")
        .filter(|r| atm_common::py::truthy(r))
        .map(py_str))
}

/// `atm vcs repository URL [--from OLD]`: set `meta.repository` to the web address of `url` (an http(s) URL or a git
/// remote). When the repository moved (from `previous`, else the address set before), the tasks' PR links move with
/// it, in tasks.json and the archive (T-273). Returns `{repository, moved_links, previous}`.
///
/// # Errors
/// An address that isn't one.
pub fn set_repository(project: &mut Project, url: &str, previous: Option<&str>) -> Result<Value> {
    let address = repository_url(url).ok_or_else(|| {
        Error::Invalid(format!(
            "{} is not a repository address: give an http(s) URL or a git remote",
            repr_str(url)
        ))
    })?;
    let old = match previous {
        Some(previous) => Some(repository_url(previous).ok_or_else(|| {
            Error::Invalid(format!(
                "--from {} is not a repository address: give an http(s) URL or a git remote",
                repr_str(previous)
            ))
        })?),
        None => None,
    };
    project.change(|work: &mut ChangeData| {
        if !work.document.get("meta").is_some_and(Value::is_object) {
            work.document["meta"] = json!({});
        }
        let set_before = work.document["meta"]
            .get("repository")
            .map(py_str)
            .unwrap_or_default();
        let before = old.clone().or_else(|| repository_url(&set_before));
        work.document["meta"]["repository"] = json!(address);
        let mut moved = 0;
        if let Some(before) = before.as_deref().filter(|b| *b != address) {
            moved += move_pr_links(work.tasks(), before, &address);
            if let Some(tasks) = work.archive()?["tasks"].as_array_mut() {
                moved += move_pr_links(tasks, before, &address);
            }
        }
        Ok(json!({"repository": address, "moved_links": moved, "previous": before}))
    })
}

/// `atm db init`: fill `meta.repository` from the version control's remote when there is none. The address set, if
/// it set one.
///
/// # Errors
/// A store error.
pub fn ensure_repository(project: &mut Project, vcs: Option<&Vcs>) -> Result<Option<String>> {
    if !project.store().exists() {
        return Ok(None);
    }
    let Some(url) = vcs
        .and_then(|v| v.remote_url())
        .and_then(|remote| repository_url(&remote))
    else {
        return Ok(None);
    };
    project.change(|work: &mut ChangeData| {
        if !work.document.get("meta").is_some_and(Value::is_object) {
            work.document["meta"] = json!({});
        }
        if work.document["meta"]
            .get("repository")
            .is_some_and(atm_common::py::truthy)
        {
            return Ok(None);
        }
        work.document["meta"]["repository"] = json!(url);
        Ok(Some(url.clone()))
    })
}

/// The remote's default branch (`origin/HEAD`), else `main`: the base of a workflow that names none.
#[must_use]
pub fn default_base(cwd: &std::path::Path) -> String {
    let root = atm_db::jsongit::paths::project_root(cwd);
    atm_db::git::git(
        &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        &root,
    )
    .and_then(|r| r.split_once('/').map(|(_, branch)| branch.to_string()))
    .unwrap_or_else(|| "main".into())
}

#[cfg(test)]
mod tests;
