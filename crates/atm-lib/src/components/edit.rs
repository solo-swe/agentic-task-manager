use atm_common::{Component, ComponentId, FieldChange, Label, Result, ReviewMode, Vocabulary};
use atm_db::working::ChangeData;

use super::moving::{ComponentMove, move_and_assign};
use super::{check_globs, component_place, invalid};
use crate::project::Project;

/// What a person changes on a component, beside its ID and its globs: each field kept, set or removed (`atm component
/// edit`'s options).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentEdit {
    /// What people call it.
    pub label: FieldChange<String>,
    /// How its tasks are reviewed.
    pub review: FieldChange<ReviewMode>,
}

impl ComponentEdit {
    fn apply(self, component: &mut Component) -> Vec<String> {
        let changes = [
            (
                "label",
                self.label.apply(|label| component.set_label(label)),
            ),
            (
                "review",
                self.review.apply(|review| component.set_review(review)),
            ),
        ];
        changes
            .into_iter()
            .filter(|(_, changed)| *changed)
            .map(|(name, _)| name.to_string())
            .collect()
    }
}

/// What `atm component edit` did: the component after it, the fields changed, and what moved.
#[derive(Debug, Clone)]
pub struct EditedComponent {
    /// The component after the edit.
    pub component: Component,
    /// The fields changed.
    pub changed: Vec<String>,
    /// What `--from-label` and `--assign` did.
    pub moved: ComponentMove,
}

/// `atm component edit`: its label and review mode (`edit`), `add_paths`; `from_label` and `assign` as for add, the
/// globs added included. One change.
///
/// # Errors
/// An unknown component, a malformed glob, `--assign` on a component without globs, a label no task has.
pub fn edit_component(
    project: &mut Project,
    id: &ComponentId,
    edit: &ComponentEdit,
    add_paths: &[String],
    from_label: Option<&Label>,
    assign: bool,
) -> Result<EditedComponent> {
    check_globs(add_paths)?;
    let holding: Vec<atm_db::HeldValue> = from_label
        .map(|label| atm_db::HeldValue::Label(label.clone()))
        .into_iter()
        .collect();
    let editing = |work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        let at = component_place(&vocab, id)?;
        let mut components = vocab.components.clone();
        let component = &mut components[at];
        let mut changed = edit.clone().apply(component);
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
        work.record.set_components(&components);
        let moved = move_and_assign(work, &component, from_label, assign)?;
        Vocabulary::of_record(&work.record)?;
        Ok(EditedComponent {
            component,
            changed,
            moved,
        })
    };
    if assign {
        crate::changes::change_every_task(project, editing)
    } else {
        crate::changes::change_holding(project, &holding, editing)
    }
}

#[cfg(test)]
mod tests;
