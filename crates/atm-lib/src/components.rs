//! The project's components (the Python atm's `lib/components.py`; docs/sprints-and-releases-design.md §2, SR-2.7):
//! list them, define one ([`add_component`]), change one ([`edit`]), rename one ([`rename`]); moving a label onto a
//! component, or giving it to the tasks its globs match (T-324, [`moving`]), changes the archive's tasks too, in the
//! same store change. The rules (which files a component has, the IDs a task may name) are atm-common's
//! ([`atm_common::components`]).

mod edit;
mod moving;
mod rename;

pub use edit::{EditedComponent, edit_component};
pub use moving::ComponentMove;
pub use rename::{RenamedComponent, rename_component};

use atm_common::ids::valid_short_id;
use atm_common::py::repr_str;
use atm_common::vocabulary::REVIEW_MODES;
use atm_common::{Component, ComponentField, Error, Result, Vocabulary};
use atm_db::working::ChangeData;
use serde::Serialize;

use crate::project::Project;
use moving::move_and_assign;

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// The place of component `id` among the project's; refused, naming the components there, when there is none.
fn component_place(vocab: &Vocabulary, id: &str) -> Result<usize> {
    vocab
        .components
        .iter()
        .position(|c| c.id() == id)
        .ok_or_else(|| {
            let ids: Vec<&str> = vocab.components.iter().map(Component::id).collect();
            let listed = if ids.is_empty() {
                "none yet".to_string()
            } else {
                ids.join(", ")
            };
            invalid(format!(
                "no component {}; the components: {listed}",
                repr_str(id)
            ))
        })
}

/// A component as `atm component list` gives it: the component, and how many tasks have it, archived ones too.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedComponent {
    #[serde(flatten)]
    pub component: Component,
    pub tasks: usize,
}

/// `meta.components` in order, each with how many tasks have it, archived ones too.
///
/// # Errors
/// A task file that can't be read.
pub fn list_components(project: &Project) -> Result<Vec<ListedComponent>> {
    let store = project.store();
    let mut tasks = store.list_tasks()?;
    tasks.extend(store.list_archived()?);
    Ok(store
        .vocabulary()?
        .components
        .iter()
        .map(|c| ListedComponent {
            component: c.clone(),
            tasks: tasks
                .iter()
                .filter(|t| t.components().any(|own| own == c.id()))
                .count(),
        })
        .collect())
}

/// Globs are never empty, and a review mode (empty: none) is one atm knows.
fn check_options(globs: &[String], review: Option<&str>) -> Result<()> {
    if globs.iter().any(String::is_empty) {
        return Err(invalid("--path needs a glob, e.g. 'dashboard/**'"));
    }
    if let Some(review) = review.filter(|r| !r.is_empty() && !REVIEW_MODES.contains(r)) {
        return Err(invalid(format!(
            "--review {}: use one of {}",
            repr_str(review),
            REVIEW_MODES.join(", ")
        )));
    }
    Ok(())
}

/// `atm component add`: define a component; `from_label` moves that label onto it on every task (both files) and
/// drops it from `meta.labels`; `assign` gives it to every task whose files its globs match. One change.
///
/// # Errors
/// A malformed ID, glob or review mode, `--assign` without a glob, a component already there, a label no task has.
pub fn add_component(
    project: &mut Project,
    id: &str,
    label: Option<&str>,
    paths: &[String],
    review: Option<&str>,
    from_label: Option<&str>,
    assign: bool,
) -> Result<(Component, ComponentMove)> {
    if !valid_short_id(id) {
        return Err(invalid(format!(
            "{}: a component ID is letters, digits, '.', '-' and '_' (at most 64)",
            repr_str(id)
        )));
    }
    check_options(paths, review)?;
    if assign && paths.is_empty() {
        return Err(invalid(
            "--assign gives the component to the tasks its globs match: it needs --path",
        ));
    }
    project.change(|work: &mut ChangeData| {
        let vocab = Vocabulary::of_document(&work.document)?;
        if vocab.find_component(id).is_some() {
            return Err(invalid(format!(
                "there is already a component {} (atm component edit changes it)",
                repr_str(id)
            )));
        }
        // The name shown: the label given, else the label's own text (meta.labels), else none
        let shown = label
            .filter(|l| !l.is_empty())
            .map(String::from)
            .or_else(|| {
                from_label
                    .filter(|l| !l.is_empty())
                    .and_then(|l| work.document.label_text(l))
                    .map(String::from)
            });
        let mut component = Component::new(id, shown.as_deref(), paths);
        if let Some(review) = review.filter(|r| !r.is_empty()) {
            component.set(ComponentField::Review, review);
        }
        let mut components = vocab.components.clone();
        components.push(component.clone());
        work.document.set_components(&components);
        let moved = move_and_assign(work, &component, from_label, assign)?;
        Vocabulary::of_document(&work.document)?; // checks meta.components, as atm db init would
        Ok((component, moved))
    })
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
