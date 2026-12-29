use atm_common::quote::quoted;
use atm_common::{ComponentId, Result, Task, Vocabulary};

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

fn rename_component_in(list: &mut [Task], from: &ComponentId, to: &ComponentId) -> usize {
    let mut n = 0;
    for task in list {
        if task.rename_component(from, to) {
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
    id: &ComponentId,
    new: &ComponentId,
) -> Result<RenamedComponent> {
    let settings = project.data().vocabulary()?;
    let stored = component_place(&settings, id)
        .map_or_else(|_| id.clone(), |at| settings.components[at].id().clone());
    let holding = atm_db::HeldValue::Component(stored);
    project.decide_with_archive(
        |project| project.tasks_holding_in_both(&holding),
        |record, archived| {
            let vocab = Vocabulary::of_record(record)?;
            let at = component_place(&vocab, id)?;
            if new == id {
                return Err(invalid(format!(
                    "the component is already {}",
                    quoted(id.as_str())
                )));
            }
            if vocab.find_component(new).is_some() {
                return Err(invalid(format!(
                    "there is already a component {}",
                    quoted(new.as_str())
                )));
            }
            let mut components = vocab.components.clone();
            let from = components[at].id().clone();
            components[at].rename(new.clone());
            record.set_components(&components);
            let tasks = rename_component_in(record.tasks_mut(), &from, new);
            let archived = rename_component_in(archived, &from, new);
            Vocabulary::of_record(record)?;
            Ok(RenamedComponent {
                from,
                to: new.clone(),
                tasks,
                archived,
            })
        },
    )
}

#[cfg(test)]
mod tests;
