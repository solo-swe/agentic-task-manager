//! `atm doctor`: what is wrong with the task data
//! as stored, as errors (exit code 1) and warnings. The records are read typed, once, and judged by three rules
//! (CR-298): a required field missing or empty is an error ([`required`]); an optional one missing or empty is fine;
//! a field of a value atm can't read is an error, in every record ([`malformed`], the only place one is named). The
//! other checks are of what the values mean. A task's own checks are [`task`]'s, its resolution's [`resolution`]'s,
//! the releases' [`releases`]'; this module checks the record as a whole.

mod malformed;
mod releases;
mod required;
mod resolution;
mod task;

use std::collections::HashSet;
use std::path::Path;

use atm_common::archive::open_in_closed_sprints;
use atm_common::ids::ProjectKey;
use atm_common::quote::quoted;
use atm_common::rules::ForeignDependency;
use atm_common::{
    ForeignReference, MalformedValue, ProjectId, ProjectRecord, RecordPlace, Result, StatusId,
    Task, TaskId, Vocabulary, WorkspaceId,
};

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

/// Problems in a project's record, read typed: (errors, warnings). `archived` are the archive's tasks: dependencies
/// on them are fine, and an ID in both files is an error. A dependency on another project's task (ADR-007 §7) is
/// looked up by `foreign`, and warned about when it can't be found. With `files`, also a warning for each file a
/// finished task lists that doesn't exist under `root` (often just history: files get renamed and deleted later). A
/// required field missing or empty is an error ([`required`]), and so is each of the values the store couldn't read
/// (`malformed`, [`malformed`]); the other checks are of what the values mean.
#[must_use]
pub fn check_data(
    (record, malformed): (&ProjectRecord, &[MalformedValue]),
    root: Option<&Path>,
    files: bool,
    archived: &[Task],
    foreign: &dyn Fn(&ForeignReference) -> Option<ForeignDependency>,
) -> (Vec<String>, Vec<String>) {
    let (mut errors, mut warnings) = (Vec::new(), Vec::new());
    malformed::check(malformed, malformed::of_the_settings, &mut errors);
    let vocab = Vocabulary::of_info(record.info()).unwrap_or_else(|e| {
        errors.push(e.to_string());
        Vocabulary::default()
    });
    let tasks = record.tasks();
    let mut ids: Vec<&TaskId> = tasks.iter().filter_map(Task::id).collect();
    ids.sort_unstable_by(|a, b| a.as_str().cmp(b.as_str()));
    for (at, id) in ids.iter().enumerate() {
        let count = ids.iter().filter(|other| *other == id).count();
        if count > 1 && (at == 0 || ids[at - 1] != *id) {
            errors.push(format!("{id}: the ID is used by {count} tasks"));
        }
    }
    let archived_ids: HashSet<&TaskId> = archived.iter().filter_map(Task::id).collect();
    let live_ids: HashSet<&TaskId> = ids.iter().copied().collect();
    let mut both: Vec<&&TaskId> = live_ids.intersection(&archived_ids).collect();
    both.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    for id in both {
        errors.push(format!(
            "{id}: in both tasks.json and the archive (atm db archive keeps the tasks.json copy)"
        ));
    }
    let known: HashSet<&TaskId> = live_ids.union(&archived_ids).copied().collect();
    for (at, task) in tasks.iter().enumerate() {
        let id = task.id();
        let place = RecordPlace::Task {
            id: id.cloned(),
            at: at + 1,
        };
        let record = malformed::record_name(&place);
        let fields = malformed::fields_at(malformed, &place);
        required::check_task(&record, task, &fields, &mut errors);
        if let Some(id) = id {
            task::check_task(
                &vocab,
                (id, task),
                &known,
                foreign,
                root,
                files,
                &mut errors,
                &mut warnings,
            );
        }
        malformed::check(malformed, |at| *at == place, &mut errors);
    }
    // The archived tasks, whole: no other check reads them
    for (at, task) in archived.iter().enumerate() {
        let place = RecordPlace::ArchivedTask {
            id: task.id().cloned(),
            at: at + 1,
        };
        let record = malformed::record_name(&place);
        let fields = malformed::fields_at(malformed, &place);
        required::check_task(&record, task, &fields, &mut errors);
        malformed::check(malformed, |at| *at == place, &mut errors);
    }
    for t in open_in_closed_sprints(&vocab, record) {
        let Some(id) = t.id.as_ref() else {
            continue;
        };
        warnings.push(format!(
            "{id}: {} in the closed sprint {}, where the loop won't take it: atm sprint move {id} --to backlog (or \
             --to active)",
            t.status.as_ref().map_or("None", StatusId::as_str),
            quoted(t.sprint.as_str())
        ));
    }
    releases::check_sprint_releases(&vocab, &mut errors);
    releases::check_merged_releases(&vocab, tasks, &mut warnings);
    let refs: Vec<&Task> = tasks.iter().collect();
    if let Some(cycle) = find_cycle(&refs) {
        let shown: Vec<&str> = cycle.iter().map(|id| id.as_str()).collect();
        errors.push(format!("dependency cycle: {}", shown.join(" -> ")));
    }
    (errors, warnings)
}

/// Two registered projects with one short name (ADR-007 §8): the warning `atm doctor` and `atm project status` give,
/// naming the others; none when no other registered project uses this project's key `key` (none: it has none).
#[must_use]
pub fn shared_key_warning(project: &Project, key: Option<&str>) -> Option<String> {
    let key = key?;
    let others = key_users(project, key);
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

/// The other projects the workspaces of `project`'s runtime list whose short name (`meta.key`, ADR-007 §2) is `key` in
/// any case: `(workspace, project's name)`, for `atm project key set`'s warning and doctor's. `project` itself is left
/// out by where its runtime found it (a folder's however it is spelled), as is a project that can't be read. `key` is
/// text: doctor also asks with the text a `meta.key` that is no key holds.
#[must_use]
pub fn key_users(project: &Project, key: &str) -> Vec<(WorkspaceId, String)> {
    let runtime = project.runtime();
    let asking = project.address().map(crate::foreign::same_place);
    let mut found = Vec::new();
    for workspace in runtime.listed_workspaces() {
        for entry in &workspace.entries {
            let Some(other) = entry
                .address()
                .ok()
                .filter(|a| Some(crate::foreign::same_place(a.clone())) != asking)
                .and_then(|address| runtime.open_project(&address).ok())
            else {
                continue;
            };
            if other
                .store()
                .record()
                .is_ok_and(|r| r.key().is_some_and(|k| k.is_named(key)))
            {
                let name = entry.name().or(entry.id().map(ProjectId::as_str));
                found.push((workspace.id.clone(), name.unwrap_or_default().to_owned()));
            }
        }
    }
    found
}

/// `atm doctor`: what is wrong with the task data as stored. With `files`, a finished task's files that don't exist
/// are warned about too (relative to the working copy).
///
/// # Errors
/// When there is no task data at all.
pub fn check_project(project: &Project, files: bool) -> Result<DoctorReport> {
    let raw = project.store().raw()?;
    // An object with a `tasks` list is a record
    let Some(record) = raw.record else {
        return Ok(DoctorReport {
            errors: vec![
                "tasks.json is not a task file (expected an object with a 'tasks' list)".into(),
            ],
            warnings: Vec::new(),
            count: None,
        });
    };
    let runtime = project.runtime();
    let (mut found, mut warnings) = check_data(
        (&record, &raw.malformed),
        project.store().working_copy(),
        files,
        &raw.archive,
        &|other| crate::foreign::status(runtime, other),
    );
    // The key as stored, whatever text it is: the doctor names a key that isn't one too
    let key = record.key().map(ProjectKey::as_str).or_else(|| {
        raw.malformed
            .iter()
            .find(|value| value.place == RecordPlace::Settings && value.field.name() == "key")
            .and_then(|value| value.field.held_text())
    });
    warnings.extend(shared_key_warning(project, key));
    // The configuration's keys this atm doesn't know: the project's, and the user's own (ADR-013 §5)
    if let Some(root) = project.root() {
        let file = atm_db::open::config_path(root);
        warnings.extend(crate::config::unknown_keys_warning(
            &file,
            &project.config().unknown_keys(),
        ));
        // The README telling agents to use atm's skills (ATM-972)
        warnings.extend(atm_db::readme::readme_warning(
            &root.join(atm_common::TASK_DIR),
        ));
    }
    // A sync interval atm can't use, the tasks' or the reviews': read as none, so sidedb's own schedule runs instead
    for key in [
        atm_common::project_config::STORE_SYNC_INTERVAL_KEY,
        atm_common::project_config::REVIEWS_SYNC_INTERVAL_KEY,
    ] {
        found.extend(atm_fs::sidedb::SyncInterval::problem(project.config(), key));
    }
    warnings.extend(crate::config::config_file_warnings(
        project.environment().as_ref(),
    ));
    // The rewrite hook review comments follow amends and rebases by (ADR-018 §4.6), in git
    if let Some(maintenance) = project.store_maintenance()
        && let Ok(Some(hook)) = maintenance.rewrite_hook()
    {
        warnings.extend(atm_db::rewrite_hook_warning(&hook));
    }
    // What the store finds wrong with what it keeps beyond the data read above (ADR-020: the inbox's file, one atm
    // can't read or still in the inbox's own shape, which `atm db migrate` rewrites). Only when the data above had
    // nothing wrong: otherwise what the store says includes the same problems, said again
    if found.is_empty() {
        let store = project.store();
        match store.list_tasks().and_then(|_| store.problems()) {
            Ok(problems) => found.extend(problems.file),
            Err(e) => found.push(e.to_string()),
        }
    }
    let local = project.local_record();
    let local_malformed = local.malformed();
    required::check_coordination(&local.read(), &local_malformed, &mut found);
    malformed::check(&local_malformed, |_| true, &mut found);
    malformed::check_workspace_entries(project, &mut found);
    let mut errors: Vec<String> = raw.archive_error.into_iter().collect();
    errors.extend(found);
    let (review_errors, review_warnings) = crate::reviews::check(project, &record);
    errors.extend(review_errors);
    warnings.extend(review_warnings);
    Ok(DoctorReport {
        errors,
        warnings,
        count: Some(
            record.tasks().len()
                + raw
                    .malformed
                    .iter()
                    .filter(|value| value.place == RecordPlace::TaskList)
                    .count(),
        ),
    })
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
