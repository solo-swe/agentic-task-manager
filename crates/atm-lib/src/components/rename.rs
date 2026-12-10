//! `atm component rename` (T-498): a component's ID, which the tasks that list it follow.

use atm_common::py::repr_str;
use atm_common::{ComponentId, Result, Task, Vocabulary};
use atm_db::working::ChangeData;

use super::{component_place, invalid};
use crate::project::Project;

/// What a component's rename changed: its IDs, and how many tasks follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenamedComponent {
    /// Its ID before.
    pub from: ComponentId,
    /// Its ID now.
    pub to: ComponentId,
    /// The tasks in tasks.json that list it.
    pub tasks: usize,
    /// The archived tasks that list it.
    pub archived: usize,
}

/// The tasks in `list` whose `components` hold `from` hold `to` in its place; how many.
fn rename_component_in(list: &mut [Task], from: &ComponentId, to: &ComponentId) -> usize {
    let mut n = 0;
    for task in list {
        // A task that listed both keeps one
        if task.rename_in(
            atm_common::task::ListField::Components,
            from.as_str(),
            to.as_str(),
        ) {
            n += 1;
        }
    }
    n
}

/// `atm component rename` (T-498): a component's ID; the tasks that list it, in tasks.json and the archive, follow. Its
/// label, globs and review mode stay; a task's `updated_at` too, as the rename is the component's.
///
/// # Errors
/// An unknown component, a new ID that is another component's.
pub fn rename_component(
    project: &mut Project,
    id: &str,
    new: &ComponentId,
) -> Result<RenamedComponent> {
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let at = component_place(&vocab, id)?;
        if new == id {
            return Err(invalid(format!(
                "the component is already {}",
                repr_str(id)
            )));
        }
        if vocab.find_component(new.as_str()).is_some() {
            return Err(invalid(format!(
                "there is already a component {}",
                repr_str(new.as_str())
            )));
        }
        let mut components = vocab.components.clone();
        let from = components[at].id().clone();
        components[at].rename(new.clone());
        work.record.set_components(&components);
        let (tasks, archived) =
            crate::lookup::in_both(work, |list| rename_component_in(list, &from, new))?;
        Vocabulary::of_record(&work.record)?;
        Ok(RenamedComponent {
            from,
            to: new.clone(),
            tasks,
            archived,
        })
    })
}

#[cfg(test)]
mod tests;
