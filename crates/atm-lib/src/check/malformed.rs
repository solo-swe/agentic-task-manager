//! The values atm couldn't read in the records it keeps (ATM-936, ATM-1191): a field of the wrong type, read as absent
//! and kept as the store has it, or a list's element left out. The store finds them ([`atm_db::StoredData`]'s and the
//! local record's `malformed`); this is the one place `atm db doctor` names one (CR-298): each names its record, the
//! field and what it holds, and each is an error, in every record (atm's own reading reads it as absent). An optional
//! field that holds an empty text has no value, which is fine, so it isn't named (but in the task list, where it is
//! no task); a required field missing or empty is [`super::required`]'s.

use atm_common::quote::quoted;
use atm_common::{MalformedField, MalformedValue, RecordPlace};

use crate::project::Project;

/// What doctor says of `field`, one of `record`'s.
fn said(record: &str, field: &MalformedField) -> String {
    format!(
        "{record}: {} holds {}, which atm can't read and leaves as it is",
        quoted(field.name()),
        field.held()
    )
}

/// Whether doctor names `value`: an empty text in an optional field is none (CR-298), but what the task list holds is
/// no task whatever it is.
fn named(value: &MalformedValue) -> bool {
    value.place == RecordPlace::TaskList || value.field.held_text() != Some("")
}

/// How doctor names the record at `place`.
pub(super) fn record_name(place: &RecordPlace) -> String {
    match place {
        RecordPlace::Settings => "meta".into(),
        RecordPlace::Workflow => "meta.workflow".into(),
        RecordPlace::Term {
            list, id: Some(id), ..
        } => format!("the entry {} of meta.{}", quoted(id), list.meta_key()),
        RecordPlace::Term { list, at, id: None } => {
            format!("entry #{at} of meta.{}", list.meta_key())
        }
        RecordPlace::Sprint(id) => format!("the sprint {}", quoted(id.as_str())),
        RecordPlace::Release(id) => format!("the release {}", quoted(id.as_str())),
        RecordPlace::Component(id) => format!("the component {}", quoted(id.as_str())),
        RecordPlace::TaskList => "the task file".into(),
        RecordPlace::Task { id: Some(id), .. } => id.to_string(),
        RecordPlace::Task { id: None, at } => format!("task #{at}"),
        RecordPlace::ArchivedTask { id: Some(id), .. } => format!("{id} in the archive"),
        RecordPlace::ArchivedTask { id: None, at } => format!("task #{at} in the archive"),
        RecordPlace::Coordination { section, task } => coordination_entry(section, task),
    }
}

/// What doctor says of each of `values` at a place `at` takes, into `errors`.
pub(super) fn check(
    values: &[MalformedValue],
    at: impl Fn(&RecordPlace) -> bool,
    errors: &mut Vec<String>,
) {
    errors.extend(
        values
            .iter()
            .filter(|value| at(&value.place) && named(value))
            .map(|value| said(&record_name(&value.place), &value.field)),
    );
}

/// The fields of `values` at `place`.
pub(super) fn fields_at(values: &[MalformedValue], place: &RecordPlace) -> Vec<MalformedField> {
    values
        .iter()
        .filter(|value| value.place == *place)
        .map(|value| value.field.clone())
        .collect()
}

/// Whether `place` is one of the settings' records (the settings, the workflow, a vocabulary's entry, a sprint, a
/// release, a component) or the task list.
pub(super) fn of_the_settings(place: &RecordPlace) -> bool {
    !matches!(
        place,
        RecordPlace::Task { .. }
            | RecordPlace::ArchivedTask { .. }
            | RecordPlace::Coordination { .. }
    )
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

/// The entries that list `project` in the workspaces its runtime has.
pub(super) fn check_workspace_entries(project: &Project, errors: &mut Vec<String>) {
    let Some(here) = project.address().map(crate::foreign::same_place) else {
        return;
    };
    for workspace in project.runtime().listed_workspaces() {
        for entry in &workspace.entries {
            if entry.address().ok().map(crate::foreign::same_place) == Some(here.clone()) {
                let record = format!("the workspace {}'s entry of this project", workspace.id);
                errors.extend(entry.malformed().into_iter().map(|(name, held)| {
                    format!(
                        "{record}: {} holds {}, which atm can't read and leaves as it is",
                        quoted(name),
                        quoted(&held)
                    )
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests;
