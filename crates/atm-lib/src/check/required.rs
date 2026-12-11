//! The fields a record can't do without (CR-298): one missing or empty (an empty text) is an error. One that holds a
//! value atm can't read is named by the typed report ([`super::malformed`]), so it isn't named again here. The other
//! records' required fields are checked where they are read: the vocabularies' entries, sprints, releases and
//! components need their IDs ([`atm_common::Vocabulary::of_info_lenient`]), an inbox item its ID and state
//! ([`atm_common::inbox::Inbox::read`]) and a workspace's entry its address.

use atm_common::inbox::Inbox;
use atm_common::{CoordinationRecord, ItemId, MalformedField, StatusId, Task, TaskId, TypeId};

use super::malformed::coordination_entry;

/// What a task can't do without, each a non-empty text: its ID (what everything names it by), its name (what people
/// read), its type and its status (what the rules act on). Each with how doctor names it.
const TASK_FIELDS: [(&str, &str); 4] = [
    ("id", "an \"id\""),
    ("name", "a 'name'"),
    ("type", "a 'type'"),
    ("status", "a 'status'"),
];

/// Whether `value`, the field `name` of a record whose fields atm couldn't read are `malformed`, is one doctor names as
/// missing: none or empty (an empty text read as none, as a typed field reads it), and not one that holds a value
/// atm couldn't read.
fn lacks(value: Option<&str>, name: &str, malformed: &[MalformedField]) -> bool {
    value.is_none_or(str::is_empty)
        && !malformed
            .iter()
            .any(|field| field.name() == name && field.held_text() != Some(""))
}

/// A task's required fields, the task named `record`: a working task's or an archived one's.
pub(super) fn check_task(record: &str, task: &Task, errors: &mut Vec<String>) {
    let malformed = task.malformed_fields();
    let given = [
        task.id().map(TaskId::as_str),
        task.name(),
        task.task_type().map(TypeId::as_str),
        task.status().map(StatusId::as_str),
    ];
    for ((name, named), value) in TASK_FIELDS.into_iter().zip(given) {
        if lacks(value, name, &malformed) {
            errors.push(format!("{record}: needs {named} (a non-empty string)"));
        }
    }
}

/// Each inbox item's text: what was noted, which the item is. Its ID and state are the inbox's to refuse.
pub(super) fn check_inbox(inbox: &Inbox, errors: &mut Vec<String>) {
    for item in inbox.items() {
        if lacks(Some(item.text()), "text", &item.malformed_fields()) {
            errors.push(format!(
                "the inbox's {}: needs a 'text' (a non-empty string)",
                ItemId::numbered(item.number())
            ));
        }
    }
}

/// Each decision's command: without one it decides nothing, and stays where it is. A claim, a completion and a wait
/// are kept under their task and need nothing else (a claim without a lease has run out).
pub(super) fn check_coordination(record: &CoordinationRecord, errors: &mut Vec<String>) {
    for (task, decision) in record.resolutions() {
        if lacks(decision.command(), "command", &decision.malformed_fields()) {
            errors.push(format!(
                "{}: needs a 'command' (a non-empty string)",
                coordination_entry("resolved", task.as_str())
            ));
        }
    }
}

#[cfg(test)]
mod tests;
