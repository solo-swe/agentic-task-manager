//! `atm component rename` (T-498): a component's ID, which the tasks that list it follow.

use atm_common::ids::valid_short_id;
use atm_common::py::repr_str;
use atm_common::{Result, Task, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use super::{component_at, invalid};
use crate::project::Project;

/// What a component's rename changed: its IDs, and how many tasks follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamedComponent {
    /// Its ID before.
    pub from: String,
    /// Its ID now.
    pub to: String,
    /// The tasks in tasks.json that list it.
    pub tasks: usize,
    /// The archived tasks that list it.
    pub archived: usize,
}

/// The tasks in `list` whose `components` hold `from` hold `to` in its place; how many.
fn rename_component_in(list: &mut [Task], from: &str, to: &str) -> usize {
    let mut n = 0;
    for task in list {
        let Some(components) = task.get_mut("components").and_then(Value::as_array_mut) else {
            continue;
        };
        if !components.iter().any(|c| c.as_str() == Some(from)) {
            continue;
        }
        // A task that listed both keeps one
        let mut renamed: Vec<Value> = Vec::new();
        for entry in components.drain(..) {
            let entry = if entry.as_str() == Some(from) {
                json!(to)
            } else {
                entry
            };
            if !renamed.contains(&entry) {
                renamed.push(entry);
            }
        }
        *components = renamed;
        n += 1;
    }
    n
}

/// `atm component rename` (T-498): a component's ID; the tasks that list it, in tasks.json and the archive, follow. Its
/// label, globs and review mode stay; a task's `updated_at` too, as the rename is the component's.
///
/// # Errors
/// An unknown component, a new ID that isn't one or is another component's.
pub fn rename_component(project: &mut Project, id: &str, new: &str) -> Result<RenamedComponent> {
    if !valid_short_id(new) {
        return Err(invalid(format!(
            "{}: a component ID is letters, digits, '.', '-' and '_' (at most 64)",
            repr_str(new)
        )));
    }
    project.change(|work: &mut ChangeData| {
        let at = component_at(&work.document, id)?;
        if new == id {
            return Err(invalid(format!(
                "the component is already {}",
                repr_str(id)
            )));
        }
        if component_at(&work.document, new).is_ok() {
            return Err(invalid(format!(
                "there is already a component {}",
                repr_str(new)
            )));
        }
        if let Some(component) = super::components_mut(&mut work.document)[at].as_object_mut() {
            component.insert("id".into(), json!(new));
        }
        let (tasks, archived) =
            crate::lookup::in_both(work, |list| rename_component_in(list, id, new))?;
        Vocabulary::of_document(&work.document)?;
        Ok(RenamedComponent {
            from: id.to_string(),
            to: new.to_string(),
            tasks,
            archived,
        })
    })
}

#[cfg(test)]
mod tests;
