//! The fields atm couldn't read in the records it keeps (ATM-936): a field of the wrong type, read as absent and kept
//! as the file has it, or a list's element left out. Each is a warning naming its record, the field and what it holds;
//! atm works on without it. A field one of doctor's checks names already (a task's, read from the raw document, or a
//! setting the vocabulary checks) isn't named twice.

use atm_common::inbox::Inbox;
use atm_common::py::repr_str;
use atm_common::{CoordinationRecord, MalformedField, ProjectInfo, Task, Vocabulary};
use serde::Deserialize;
use serde_json::{Map, Value};

use crate::project::Project;

/// A task's fields the raw checks name when they aren't what they should be (`task`, `resolution`).
const TASK_FIELDS_CHECKED: [&str; 16] = [
    "id",
    "name",
    "type",
    "status",
    "priority",
    "dependencies",
    "files",
    "labels",
    "requirements",
    "use_cases",
    "sprint",
    "release",
    "sprint_history",
    "resolution",
    "duplicate_of",
    "related",
];

/// The settings the vocabulary's check names when they aren't what they should be.
const SETTINGS_CHECKED: [&str; 10] = [
    "statuses",
    "types",
    "priorities",
    "default_priority",
    "workflow",
    "sprints",
    "releases",
    "components",
    "sprint_names",
    "review",
];

/// A warning for each of `fields`, named as `record`'s, but those in `checked`.
fn report(record: &str, fields: &[MalformedField], checked: &[&str], warnings: &mut Vec<String>) {
    for field in fields.iter().filter(|f| !checked.contains(&f.name())) {
        warnings.push(format!(
            "{record}: {} holds {}, which atm can't read and leaves as it is",
            repr_str(field.name()),
            field.held()
        ));
    }
}

/// The settings (`meta`, as the task file has it) but those the vocabulary checks.
pub(super) fn check_settings(meta: Option<&Value>, warnings: &mut Vec<String>) {
    let Some(info) = meta
        .filter(|meta| meta.is_object())
        .and_then(|meta| <ProjectInfo as Deserialize>::deserialize(meta).ok())
    else {
        return;
    };
    report(
        "meta",
        &info.malformed_fields(),
        &SETTINGS_CHECKED,
        warnings,
    );
}

/// The sprints, releases and components the vocabulary read. A sprint's release is checked against the releases
/// ([`super::releases`]).
pub(super) fn check_plans(vocab: &Vocabulary, warnings: &mut Vec<String>) {
    for sprint in &vocab.sprints {
        let record = format!("the sprint {}", repr_str(sprint.id().as_str()));
        report(&record, &sprint.malformed_fields(), &["release"], warnings);
    }
    for release in &vocab.releases {
        let record = format!("the release {}", repr_str(release.id().as_str()));
        report(&record, &release.malformed_fields(), &[], warnings);
    }
    for component in &vocab.components {
        let record = format!("the component {}", repr_str(component.id().as_str()));
        report(&record, &component.malformed_fields(), &[], warnings);
    }
}

/// A working task (`task`, its ID `task_id`) but the fields its raw checks name. Any object reads as a task.
pub(super) fn check_task(task_id: &str, task: &Map<String, Value>, warnings: &mut Vec<String>) {
    let fields = serde_json::from_value::<Task>(Value::Object(task.clone()))
        .map(|typed| typed.malformed_fields())
        .unwrap_or_default();
    report(task_id, &fields, &TASK_FIELDS_CHECKED, warnings);
}

/// The archived tasks, whole: no other check reads them.
pub(super) fn check_archive(archived: &[Task], warnings: &mut Vec<String>) {
    for (at, task) in archived.iter().enumerate() {
        let record = match task.id() {
            Some(id) => format!("{id} in the archive"),
            None => format!("task #{} in the archive", at + 1),
        };
        report(&record, &task.malformed_fields(), &[], warnings);
    }
}

/// The inbox, its items and their replies.
pub(super) fn check_inbox(inbox: &Inbox, warnings: &mut Vec<String>) {
    report("the inbox", &inbox.malformed_fields(), &[], warnings);
    for item in inbox.items() {
        let record = format!("the inbox's {}", item.id());
        report(&record, &item.malformed_fields(), &[], warnings);
        for (at, field) in item.malformed_reply_fields() {
            report(&format!("{record}, reply {at}"), &[field], &[], warnings);
        }
    }
}

/// The coordination record's entries: the claims, completions, waits and decisions.
pub(super) fn check_coordination(record: &CoordinationRecord, warnings: &mut Vec<String>) {
    for (section, task, field) in record.malformed_fields() {
        let entry = match section {
            "claims" => "claim on",
            "completed" => "completion of",
            "waiting" => "wait of",
            _ => "decision on",
        };
        report(
            &format!("the coordination record's {entry} {task}"),
            &[field],
            &[],
            warnings,
        );
    }
}

/// The entries that list `project` in the workspaces its runtime has.
pub(super) fn check_workspace_entries(project: &Project, warnings: &mut Vec<String>) {
    let Some(here) = project.address().map(crate::foreign::same_place) else {
        return;
    };
    for workspace in project.runtime().listed_workspaces() {
        for entry in &workspace.entries {
            if entry.address().ok().map(crate::foreign::same_place) == Some(here.clone()) {
                let record = format!("the workspace {}'s entry of this project", workspace.id);
                report(&record, &entry.malformed_fields(), &[], warnings);
            }
        }
    }
}

#[cfg(test)]
mod tests;
