mod edit;
mod moving;
mod rename;

pub use edit::{ComponentEdit, EditedComponent, edit_component};
pub use moving::ComponentMove;
pub use rename::{RenamedComponent, rename_component};

use atm_common::quote::quoted;
use atm_common::{Component, ComponentId, Error, Label, Result, ReviewMode, Vocabulary};
use atm_db::working::ChangeData;
use atm_db::{Field, FieldValue, Query, TaskPlace};
use serde::Serialize;

use crate::project::Project;
use moving::move_and_assign;

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

fn component_place(vocab: &Vocabulary, id: &ComponentId) -> Result<usize> {
    vocab
        .components
        .iter()
        .position(|c| c.id() == id)
        .ok_or_else(|| {
            let ids: Vec<&str> = vocab.components.iter().map(|c| c.id().as_str()).collect();
            let listed = if ids.is_empty() {
                "none yet".to_string()
            } else {
                ids.join(", ")
            };
            invalid(format!(
                "no component {}; the components: {listed}",
                quoted(id.as_str())
            ))
        })
}

/// A component as atm serves and prints it: its entry as the task file has it, then its paths when the file leaves
/// them out (it has none).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComponentDetails {
    #[serde(flatten)]
    component: Component,
    #[serde(skip_serializing_if = "Option::is_none")]
    paths: Option<Vec<String>>,
}

impl ComponentDetails {
    /// What atm serves of `component`.
    #[must_use]
    pub fn of(component: Component) -> Self {
        let paths =
            (!component.stores_paths()).then(|| component.paths().map(String::from).collect());
        Self { component, paths }
    }

    /// The component served.
    #[must_use]
    pub fn component(&self) -> &Component {
        &self.component
    }
}

/// A component as `atm component list` gives it: the component, and how many tasks have it, archived ones too.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedComponent {
    #[serde(flatten)]
    pub component: ComponentDetails,
    pub tasks: usize,
}

/// `meta.components` in order, each with how many tasks have it, archived ones too.
///
/// # Errors
/// A task file that can't be read.
pub fn list_components(project: &Project) -> Result<Vec<ListedComponent>> {
    let data = project.data();
    data.vocabulary()?
        .components
        .iter()
        .map(|c| {
            let holding = Query::new()
                .in_places(&[TaskPlace::Working, TaskPlace::Archive])
                .eq(
                    Field::named("components"),
                    FieldValue::Text(c.id().as_str().to_owned()),
                );
            Ok(ListedComponent {
                component: ComponentDetails::of(c.clone()),
                tasks: data.tasks(&holding)?.len(),
            })
        })
        .collect()
}

fn check_globs(globs: &[String]) -> Result<()> {
    if globs.iter().any(String::is_empty) {
        return Err(invalid("--path needs a glob, e.g. 'dashboard/**'"));
    }
    Ok(())
}

/// `atm component add`: define a component; `from_label` moves that label onto it on every task (both files) and
/// drops it from `meta.labels`; `assign` gives it to every task whose files its globs match. One change.
///
/// # Errors
/// A malformed glob, `--assign` without a glob, a component already there, a label no task has.
pub fn add_component(
    project: &mut Project,
    new_id: &ComponentId,
    label: Option<&str>,
    paths: &[String],
    review: Option<ReviewMode>,
    from_label: Option<&Label>,
    assign: bool,
) -> Result<(Component, ComponentMove)> {
    check_globs(paths)?;
    if assign && paths.is_empty() {
        return Err(invalid(
            "--assign gives the component to the tasks its globs match: it needs --path",
        ));
    }
    let holding: Vec<atm_db::HeldValue> = from_label
        .map(|label| atm_db::HeldValue::Label(label.clone()))
        .into_iter()
        .collect();
    let adding = |work: &mut ChangeData| {
        let vocab = Vocabulary::of_record(&work.record)?;
        if vocab.find_component(new_id).is_some() {
            return Err(invalid(format!(
                "there is already a component {} (atm component edit changes it)",
                quoted(new_id.as_str())
            )));
        }
        let shown = label
            .filter(|l| !l.is_empty())
            .map(String::from)
            .or_else(|| {
                from_label
                    .and_then(|l| work.record.label_text(l))
                    .map(String::from)
            });
        let mut component = Component::new(new_id.clone(), shown.as_deref(), paths);
        if review.is_some() {
            component.set_review(review);
        }
        let mut components = vocab.components.clone();
        components.push(component.clone());
        work.record.set_components(&components);
        let moved = move_and_assign(work, &component, from_label, assign)?;
        Vocabulary::of_record(&work.record)?;
        Ok((component, moved))
    };
    if assign {
        crate::changes::change_every_task(project, adding)
    } else {
        crate::changes::change_holding(project, &holding, adding)
    }
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
