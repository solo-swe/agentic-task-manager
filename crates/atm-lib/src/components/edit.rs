//! `atm component edit`: a component's name, review mode and globs, and what it takes over.

use atm_common::{ComponentField, Result, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::Value;

use super::moving::{ComponentMove, move_and_assign};
use super::{check_options, component_place, invalid};
use crate::project::Project;

/// What `atm component edit` did: the component after it, the fields changed, and what moved.
#[derive(Debug, Clone)]
pub struct EditedComponent {
    /// The component after the edit.
    pub component: Value,
    /// The fields changed.
    pub changed: Vec<String>,
    /// What `--from-label` and `--assign` did.
    pub moved: ComponentMove,
}

/// `atm component edit`: `label` and `review` (empty: remove them), `add_paths`; `from_label` and `assign` as for add,
/// the globs added included. One change.
///
/// # Errors
/// An unknown component, a malformed glob or review mode, `--assign` on a component without globs, a label no task
/// has.
pub fn edit_component(
    project: &mut Project,
    id: &str,
    label: Option<&str>,
    add_paths: &[String],
    review: Option<&str>,
    from_label: Option<&str>,
    assign: bool,
) -> Result<EditedComponent> {
    check_options(add_paths, review)?;
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        let at = component_place(&vocab, id)?;
        let mut components = vocab.components.clone();
        let component = &mut components[at];
        let mut changed = Vec::new();
        for (field, value) in [
            (ComponentField::Label, label),
            (ComponentField::Review, review),
        ] {
            let Some(value) = value else { continue };
            let did = if value.is_empty() {
                component.unset(field)
            } else {
                component.set(field, value)
            };
            if did {
                changed.push(field.name().to_string());
            }
        }
        let mut added = false;
        for glob in add_paths {
            added |= component.add_path(glob);
        }
        if added {
            changed.push("paths".into());
        }
        if assign && component.paths().next().is_none() {
            return Err(invalid(format!(
                "--assign gives {id} to the tasks its globs match, and it has none: add --add-path"
            )));
        }
        let component = component.clone();
        work.document.set_components(&components);
        let moved = move_and_assign(work, &component, from_label, assign)?;
        Vocabulary::of_document(&work.document)?; // checks meta.components, as atm db init would
        Ok(EditedComponent {
            component: component.to_value(),
            changed,
            moved,
        })
    })
}

#[cfg(test)]
mod tests;
