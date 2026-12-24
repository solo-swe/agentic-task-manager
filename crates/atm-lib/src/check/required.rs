use atm_common::{
    CoordinationRecord, MalformedField, MalformedValue, RecordPlace, StatusId, Task, TaskId, TypeId,
};

use super::malformed::{coordination_entry, fields_at};

const TASK_FIELDS: [(&str, &str); 4] = [
    ("id", "an \"id\""),
    ("name", "a 'name'"),
    ("type", "a 'type'"),
    ("status", "a 'status'"),
];

fn lacks(value: Option<&str>, name: &str, malformed: &[MalformedField]) -> bool {
    value.is_none_or(str::is_empty)
        && !malformed
            .iter()
            .any(|field| field.name() == name && field.held_text() != Some(""))
}

pub(super) fn check_task(
    record: &str,
    task: &Task,
    malformed: &[MalformedField],
    errors: &mut Vec<String>,
) {
    let given = [
        task.id().map(TaskId::as_str),
        task.name(),
        task.task_type().map(TypeId::as_str),
        task.status().map(StatusId::as_str),
    ];
    for ((name, named), value) in TASK_FIELDS.into_iter().zip(given) {
        if lacks(value, name, malformed) {
            errors.push(format!("{record}: needs {named} (a non-empty string)"));
        }
    }
}

pub(super) fn check_coordination(
    record: &CoordinationRecord,
    malformed: &[MalformedValue],
    errors: &mut Vec<String>,
) {
    for (task, decision) in record.resolutions() {
        let place = RecordPlace::Coordination {
            section: "resolved",
            task: task.to_string(),
        };
        if lacks(decision.command(), "command", &fields_at(malformed, &place)) {
            errors.push(format!(
                "{}: needs a 'command' (a non-empty string)",
                coordination_entry("resolved", task.as_str())
            ));
        }
    }
}

#[cfg(test)]
mod tests;
