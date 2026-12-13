//! The fields atm couldn't read in the records it keeps (ATM-936): a field of the wrong type, read as absent and kept
//! as the file has it, or a list's element left out. This is the one place `atm db doctor` names one (CR-298): each
//! names its record, the field and what it holds, and each is an error, in every record, whether atm works on without
//! it or not (atm's own reading still reads it as absent). An optional field that holds an empty text has no value,
//! which is fine, so it isn't named; a required field missing or empty is [`super::required`]'s.

use atm_common::inbox::Inbox;
use atm_common::quote::quoted;
use atm_common::{
    CoordinationRecord, ItemId, MalformedField, MalformedSetting, ProjectInfo, ProjectRecord,
    SettingsPlace, Task, Vocabulary,
};

use crate::project::Project;

/// What doctor says of `field`, one of `record`'s.
fn said(record: &str, field: &MalformedField) -> String {
    format!(
        "{record}: {} holds {}, which atm can't read and leaves as it is",
        quoted(field.name()),
        field.held()
    )
}

/// Whether `field` holds a value: an empty text in an optional field is none (CR-298).
fn holds_a_value(field: &MalformedField) -> bool {
    field.held_text() != Some("")
}

/// What doctor says of each of a record's `fields` that holds a value, the record named `record`, into `errors`.
fn report<'f>(
    record: &str,
    fields: impl IntoIterator<Item = &'f MalformedField>,
    errors: &mut Vec<String>,
) {
    errors.extend(
        fields
            .into_iter()
            .filter(|field| holds_a_value(field))
            .map(|field| said(record, field)),
    );
}

/// How doctor names a record of the settings.
fn settings_record(place: &SettingsPlace) -> String {
    match place {
        SettingsPlace::Settings => "meta".into(),
        SettingsPlace::Workflow => "meta.workflow".into(),
        SettingsPlace::Term {
            list, id: Some(id), ..
        } => format!("the entry {} of meta.{}", quoted(id), list.meta_key()),
        SettingsPlace::Term { list, at, id: None } => {
            format!("entry #{at} of meta.{}", list.meta_key())
        }
        SettingsPlace::Sprint(id) => format!("the sprint {}", quoted(id.as_str())),
        SettingsPlace::Release(id) => format!("the release {}", quoted(id.as_str())),
        SettingsPlace::Component(id) => format!("the component {}", quoted(id.as_str())),
    }
}

/// The settings' fields the vocabulary can't use (`unusable`, from its lenient read), an empty text too: atm refuses
/// the project for each.
pub(super) fn check_unusable_settings(unusable: &[MalformedSetting], errors: &mut Vec<String>) {
    for setting in unusable {
        errors.push(said(&settings_record(&setting.place), &setting.field));
    }
}

/// The other fields atm can't read in the settings (`info`) and in the sprints, releases and components the
/// vocabulary (`vocab`) read. Those the vocabulary can't use (`unusable`) are [`check_unusable_settings`]'s, so each is
/// named once.
pub(super) fn check_settings(
    info: &ProjectInfo,
    vocab: &Vocabulary,
    unusable: &[MalformedSetting],
    errors: &mut Vec<String>,
) {
    let mut report_of = |place: &SettingsPlace, fields: Vec<MalformedField>| {
        let others: Vec<MalformedField> = fields
            .into_iter()
            .filter(|field| {
                !unusable
                    .iter()
                    .any(|setting| setting.place == *place && setting.field == *field)
            })
            .collect();
        report(&settings_record(place), &others, errors);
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

/// What the task list holds that is no task, an empty text too (each is kept where it is).
pub(super) fn check_task_list(record: &ProjectRecord, errors: &mut Vec<String>) {
    for (_, field) in record.malformed_task_entries() {
        errors.push(said("the task file", &field));
    }
}

/// A task's fields, the task named `record`: a working task's or an archived one's.
pub(super) fn check_task(record: &str, task: &Task, errors: &mut Vec<String>) {
    report(record, &task.malformed_fields(), errors);
}

/// The inbox, its items and their replies.
pub(super) fn check_inbox(inbox: &Inbox, errors: &mut Vec<String>) {
    report("the inbox", &inbox.malformed_fields(), errors);
    for item in inbox.items() {
        let record = format!("the inbox's {}", ItemId::numbered(item.number()));
        report(&record, &item.malformed_fields(), errors);
        for (at, field) in item.malformed_reply_fields() {
            report(&format!("{record}, reply {at}"), [&field], errors);
        }
    }
}

/// How doctor names the coordination record's entry in `section` (as the file names it) on `task`.
pub(super) fn coordination_entry(section: &str, task: &str) -> String {
    let entry = match section {
        "claims" => "claim on",
        "completed" => "completion of",
        "waiting" => "wait of",
        _ => "decision on",
    };
    format!("the coordination record's {entry} {task}")
}

/// The coordination record's entries: the claims, completions, waits and decisions.
pub(super) fn check_coordination(record: &CoordinationRecord, errors: &mut Vec<String>) {
    for (section, task, field) in record.malformed_fields() {
        report(&coordination_entry(section, task), [&field], errors);
    }
}

/// The entries that list `project` in the workspaces its runtime has.
pub(super) fn check_workspace_entries(project: &Project, errors: &mut Vec<String>) {
    let Some(here) = project.address().map(crate::foreign::same_place) else {
        return;
    };
    for workspace in project.runtime().listed_workspaces() {
        for entry in &workspace.entries {
            if entry.address().ok().map(crate::foreign::same_place) == Some(here.clone()) {
                let record = format!("the workspace {}'s entry of this project", workspace.id);
                report(&record, &entry.malformed_fields(), errors);
            }
        }
    }
}

#[cfg(test)]
mod tests;
