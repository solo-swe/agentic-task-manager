//! The fields atm couldn't read in the records it keeps (ATM-936): a field of the wrong type, read as absent and kept
//! as the file has it, or a list's element left out. This is the one place `atm db doctor` names one (CR-298): each
//! names its record, the field and what it holds. A warning where atm works on without it; an error where it can't: a
//! setting the vocabulary can't use (atm refuses the project, [`atm_common::Vocabulary::of_info`]) and a task's
//! required field.

use atm_common::inbox::Inbox;
use atm_common::py::repr_str;
use atm_common::{
    CoordinationRecord, MalformedField, MalformedSetting, ProjectInfo, ProjectRecord,
    SettingsPlace, Task, Vocabulary,
};

use crate::project::Project;

/// What doctor says of `field`, one of `record`'s.
fn said(record: &str, field: &MalformedField) -> String {
    format!(
        "{record}: {} holds {}, which atm can't read and leaves as it is",
        repr_str(field.name()),
        field.held()
    )
}

/// What doctor says of each of `fields`, named as `record`'s, into `into`.
fn report<'f>(
    record: &str,
    fields: impl IntoIterator<Item = &'f MalformedField>,
    into: &mut Vec<String>,
) {
    into.extend(fields.into_iter().map(|field| said(record, field)));
}

/// How doctor names a record of the settings.
fn settings_record(place: &SettingsPlace) -> String {
    match place {
        SettingsPlace::Settings => "meta".into(),
        SettingsPlace::Workflow => "meta.workflow".into(),
        SettingsPlace::Term {
            list, id: Some(id), ..
        } => format!("the entry {} of meta.{}", repr_str(id), list.meta_key()),
        SettingsPlace::Term { list, at, id: None } => {
            format!("entry #{at} of meta.{}", list.meta_key())
        }
        SettingsPlace::Sprint(id) => format!("the sprint {}", repr_str(id.as_str())),
        SettingsPlace::Release(id) => format!("the release {}", repr_str(id.as_str())),
        SettingsPlace::Component(id) => format!("the component {}", repr_str(id.as_str())),
    }
}

/// The settings' fields the vocabulary can't use (`unusable`, from its lenient read): errors, as atm refuses the
/// project for each.
pub(super) fn check_unusable_settings(unusable: &[MalformedSetting], errors: &mut Vec<String>) {
    for setting in unusable {
        errors.push(said(&settings_record(&setting.place), &setting.field));
    }
}

/// The other fields atm can't read in the settings (`info`) and in the sprints, releases and components the
/// vocabulary (`vocab`) read: warnings. Those the vocabulary can't use (`unusable`) are its errors.
pub(super) fn check_settings(
    info: &ProjectInfo,
    vocab: &Vocabulary,
    unusable: &[MalformedSetting],
    warnings: &mut Vec<String>,
) {
    let mut report_of = |place: &SettingsPlace, fields: Vec<MalformedField>| {
        let record = settings_record(place);
        for field in fields {
            let named = unusable
                .iter()
                .any(|setting| setting.place == *place && setting.field == field);
            if !named {
                warnings.push(said(&record, &field));
            }
        }
    };
    report_of(&SettingsPlace::Settings, info.malformed_fields());
    for sprint in &vocab.sprints {
        report_of(
            &SettingsPlace::Sprint(sprint.id().clone()),
            sprint.malformed_fields(),
        );
    }
    for release in &vocab.releases {
        report_of(
            &SettingsPlace::Release(release.id().clone()),
            release.malformed_fields(),
        );
    }
    for component in &vocab.components {
        report_of(
            &SettingsPlace::Component(component.id().clone()),
            component.malformed_fields(),
        );
    }
}

/// What the task list holds that is no task: warnings (each is kept where it is).
pub(super) fn check_task_list(record: &ProjectRecord, warnings: &mut Vec<String>) {
    let entries = record.malformed_task_entries();
    report(
        "the task file",
        entries.iter().map(|(_, field)| field),
        warnings,
    );
}

/// A working task's fields, named as `record`'s: an error for one of its `required` fields, a warning for the rest.
pub(super) fn check_task(
    record: &str,
    task: &Task,
    required: &[&str],
    errors: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    for field in task.malformed_fields() {
        let into = if required.contains(&field.name()) {
            &mut *errors
        } else {
            &mut *warnings
        };
        into.push(said(record, &field));
    }
}

/// The archived tasks, whole: no other check reads them.
pub(super) fn check_archive(archived: &[Task], warnings: &mut Vec<String>) {
    for (at, task) in archived.iter().enumerate() {
        let record = match task.id() {
            Some(id) => format!("{id} in the archive"),
            None => format!("task #{} in the archive", at + 1),
        };
        report(&record, &task.malformed_fields(), warnings);
    }
}

/// The inbox, its items and their replies.
pub(super) fn check_inbox(inbox: &Inbox, warnings: &mut Vec<String>) {
    report("the inbox", &inbox.malformed_fields(), warnings);
    for item in inbox.items() {
        let record = format!("the inbox's {}", item.id());
        report(&record, &item.malformed_fields(), warnings);
        for (at, field) in item.malformed_reply_fields() {
            report(&format!("{record}, reply {at}"), [&field], warnings);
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
            [&field],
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
                report(&record, &entry.malformed_fields(), warnings);
            }
        }
    }
}

#[cfg(test)]
mod tests;
