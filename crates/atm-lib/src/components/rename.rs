//! `atm component rename` (T-498): a component's ID, which the tasks that list it follow.

use atm_common::ids::valid_short_id;
use atm_common::py::repr_str;
use atm_common::{Result, Task, Vocabulary};
use atm_db::working::ChangeData;

use super::{component_place, invalid};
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
        // A task that listed both keeps one
        if task.rename_in(atm_common::task::ListField::Components, from, to) {
            n += 1;
        }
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
        let vocab = Vocabulary::of_document(&work.document)?;
        let at = component_place(&vocab, id)?;
        if new == id {
            return Err(invalid(format!(
                "the component is already {}",
                repr_str(id)
            )));
        }
        if vocab.find_component(new).is_some() {
            return Err(invalid(format!(
                "there is already a component {}",
                repr_str(new)
            )));
        }
        let mut components = vocab.components.clone();
        components[at].rename(new);
        work.document.set_components(&components);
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
