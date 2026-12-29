use atm_common::quote::quoted;
use atm_common::{MalformedField, MalformedValue, RecordPlace};

use crate::project::Project;

fn said(record: &str, field: &MalformedField) -> String {
    format!(
        "{record}: {} holds {}, which atm can't read and leaves as it is",
        quoted(field.name()),
        field.held()
    )
}

fn named(value: &MalformedValue) -> bool {
    value.place == RecordPlace::TaskList || value.field.held_text() != Some("")
}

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

pub(super) fn fields_at(values: &[MalformedValue], place: &RecordPlace) -> Vec<MalformedField> {
    values
        .iter()
        .filter(|value| value.place == *place)
        .map(|value| value.field.clone())
        .collect()
}

pub(super) fn of_the_settings(place: &RecordPlace) -> bool {
    !matches!(
        place,
        RecordPlace::Task { .. }
            | RecordPlace::ArchivedTask { .. }
            | RecordPlace::Coordination { .. }
    )
}

pub(super) fn coordination_entry(section: &str, task: &str) -> String {
    let entry = match section {
        "claims" => "claim on",
        "completed" => "completion of",
        "waiting" => "wait of",
        _ => "decision on",
    };
    format!("the coordination record's {entry} {task}")
}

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
