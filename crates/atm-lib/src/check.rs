//! `atm doctor` (the Python atm's `lib/edit.py` `check_data` and `check_project`): what is wrong with the task data
//! as stored, as errors (exit code 1) and warnings. A task's own checks are [`task`]'s, its resolution's
//! [`resolution`]'s, the releases' [`releases`]', and the fields atm couldn't read in its records [`malformed`]'s;
//! this module checks the document as a whole.

mod malformed;
mod releases;
mod resolution;
mod task;

use std::collections::HashSet;
use std::path::Path;

use atm_common::archive::open_in_closed_sprints;
use atm_common::py::{py_str, repr_str};
use atm_common::rules::ForeignDependency;
use atm_common::{ForeignReference, Result, Task, Vocabulary};
use serde_json::{Value, json};

use crate::edit::find_cycle;
use crate::project::Project;

/// What `atm doctor` found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoctorReport {
    /// What stops the data from working.
    pub errors: Vec<String>,
    /// What is worth a look.
    pub warnings: Vec<String>,
    /// How many tasks there are; none when the data isn't task data at all.
    pub count: Option<usize>,
}

fn is_list_of_strings(value: &Value) -> bool {
    value
        .as_array()
        .is_some_and(|items| items.iter().all(Value::is_string))
}

/// Problems in a task document: (errors, warnings). `archived` are the archive's tasks: dependencies on them are
/// fine, and an ID in both files is an error. A dependency on another project's task (ADR-007 §7) is looked up by
/// `foreign`, and warned about when it can't be found. With `files`, also a warning for each file a finished task lists
/// that doesn't exist under `root` (often just history: files get renamed and deleted later).
///
/// # Panics
/// Never: the default vocabularies always work.
#[must_use]
pub fn check_data(
    document: &Value,
    root: Option<&Path>,
    files: bool,
    archived: &[Task],
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> (Vec<String>, Vec<String>) {
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    let vocab = Vocabulary::of_stored(document).unwrap_or_else(|e| {
        errors.push(e.to_string());
        Vocabulary::of_stored(&json!({})).expect("the defaults work")
    });
    malformed::check_settings(document.get("meta"), &mut warnings);
    malformed::check_plans(&vocab, &mut warnings);
    let tasks: Vec<Value> = document["tasks"].as_array().cloned().unwrap_or_default();
    let ids: Vec<Value> = tasks
        .iter()
        .filter(|t| t.is_object())
        .map(|t| t.get("id").cloned().unwrap_or(Value::Null))
        .collect();
    let mut repeated: Vec<&Value> = ids
        .iter()
        .filter(|i| ids.iter().filter(|j| j == i).count() > 1)
        .collect();
    repeated.sort_by_key(|i| py_str(i));
    repeated.dedup();
    for id in repeated {
        let count = ids.iter().filter(|j| *j == id).count();
        errors.push(format!("{}: the ID is used by {count} tasks", py_str(id)));
    }
    let archived_ids: HashSet<String> = archived
        .iter()
        .filter_map(Task::id)
        .map(String::from)
        .collect();
    let live_ids: HashSet<String> = ids
        .iter()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect();
    let mut both: Vec<&String> = live_ids.intersection(&archived_ids).collect();
    both.sort();
    for id in both {
        errors.push(format!(
            "{id}: in both tasks.json and the archive (atm db archive keeps the tasks.json copy)"
        ));
    }
    let known: HashSet<String> = live_ids.union(&archived_ids).cloned().collect();
    for (i, task) in tasks.iter().enumerate() {
        let Some(task) = task.as_object().filter(|t| {
            t.get("id")
                .and_then(Value::as_str)
                .is_some_and(|id| !id.is_empty())
        }) else {
            errors.push(format!(
                "task #{}: needs an \"id\" (a non-empty string)",
                i + 1
            ));
            continue;
        };
        task::check_task(
            &vocab,
            task,
            &known,
            foreign,
            root,
            files,
            &mut errors,
            &mut warnings,
        );
        malformed::check_task(&py_str(&task["id"]), task, &mut warnings);
    }
    malformed::check_archive(archived, &mut warnings);
    let well_formed: Vec<Value> = tasks
        .iter()
        .filter(|t| t.get("id").is_some_and(Value::is_string) && t.is_object())
        .cloned()
        .collect();
    let well_formed: atm_common::ProjectRecord =
        serde_json::from_value(json!({"tasks": well_formed})).unwrap_or_default();
    for t in open_in_closed_sprints(&vocab, &well_formed) {
        let id = t.id.as_deref().unwrap_or("None");
        warnings.push(format!(
            "{id}: {} in the closed sprint {}, where the loop won't take it: atm sprint move {id} --to backlog (or \
             --to active)",
            t.status.as_deref().unwrap_or("None"),
            repr_str(&t.sprint)
        ));
    }
    releases::check_sprint_releases(&vocab, &mut errors);
    releases::check_merged_releases(&vocab, &tasks, &mut warnings);
    let graph: Vec<Task> = tasks
        .iter()
        .filter(|t| t.get("dependencies").is_none_or(Value::is_array))
        .filter_map(|t| serde_json::from_value(t.clone()).ok())
        .collect();
    let refs: Vec<&Task> = graph.iter().collect();
    if let Some(cycle) = find_cycle(&refs) {
        errors.push(format!("dependency cycle: {}", cycle.join(" -> ")));
    }
    (errors, warnings)
}

/// Two registered projects with one short name (ADR-007 §8): the warning `atm doctor` and `atm project status` give,
/// naming the others; none when no other registered project uses this project's key `key` (none: it has none).
#[must_use]
pub fn shared_key_warning(project: &Project, key: Option<&str>) -> Option<String> {
    let key = key?;
    let others = crate::workspaces::Workspaces::at(&project.state_dir())
        .key_users(key, project.address().as_ref());
    if others.is_empty() {
        return None;
    }
    let names: Vec<String> = others
        .iter()
        .map(|(w, p)| format!("{p} (workspace {w})"))
        .collect();
    Some(format!(
        "Two projects in your workspaces use the key {key} ({}): their keys read the same across projects, so they \
         show by UUID there; rename one with `atm project key set`",
        names.join(", ")
    ))
}

/// `atm doctor`: what is wrong with the task data as stored. With `files`, a finished task's files that don't exist
/// are warned about too (relative to the working copy).
///
/// # Errors
/// When there is no task data at all.
pub fn check_project(project: &Project, files: bool) -> Result<DoctorReport> {
    let raw = project.store().raw()?;
    let Some(document) = raw.document else {
        return Ok(DoctorReport {
            errors: vec![
                "tasks.json is not a task file (expected an object with a 'tasks' list)".into(),
            ],
            warnings: Vec::new(),
            count: None,
        });
    };
    let runtime = project.runtime();
    let (found, mut warnings) = check_data(
        &document,
        project.store().working_copy(),
        files,
        &raw.archive,
        &|other| crate::foreign::status(runtime, other),
    );
    // The key as stored, whatever it is: the doctor names a key that isn't one too
    warnings.extend(shared_key_warning(
        project,
        document["meta"]["key"].as_str(),
    ));
    // The configuration's keys this atm doesn't know: the project's, and the user's own (ADR-013 §5)
    if let Some(root) = project.root() {
        let file = atm_db::open::config_path(root);
        warnings.extend(crate::config::unknown_keys_warning(
            &file,
            &project.config().unknown_keys(),
        ));
    }
    warnings.extend(crate::config::config_file_warnings(
        project.environment().as_ref(),
    ));
    let inbox_error = match project.store().inbox(false) {
        Ok(inbox) => {
            malformed::check_inbox(&inbox, &mut warnings);
            None
        }
        Err(e) => Some(e.to_string()),
    };
    malformed::check_coordination(&project.store().read_coordination(), &mut warnings);
    malformed::check_workspace_entries(project, &mut warnings);
    let mut errors: Vec<String> = raw.archive_error.into_iter().collect();
    errors.extend(found);
    errors.extend(inbox_error);
    let (review_errors, review_warnings) = crate::reviews::check(project, &document);
    errors.extend(review_errors);
    warnings.extend(review_warnings);
    Ok(DoctorReport {
        errors,
        warnings,
        count: document["tasks"].as_array().map(Vec::len),
    })
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
