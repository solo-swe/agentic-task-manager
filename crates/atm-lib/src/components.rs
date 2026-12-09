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
use atm_common::py::{py_str, repr_str};
use atm_common::vocabulary::REVIEW_MODES;
use atm_common::{Error, ProjectRecord, Result, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use crate::project::Project;
use moving::{label_text, move_and_assign};

fn invalid(message: impl Into<String>) -> Error {
    Error::Invalid(message.into())
}

/// `meta.components`, made a list first when it isn't one.
fn components_mut(document: &mut ProjectRecord) -> &mut Vec<Value> {
    let meta = document.meta_mut();
    if !meta.get("components").is_some_and(Value::is_array) {
        meta.insert("components".into(), json!([]));
    }
    meta.get_mut("components")
        .and_then(Value::as_array_mut)
        .expect("made a list just above")
}

/// The place of component `id` in `meta.components`; refused, naming the components there, when there is none.
fn component_at(document: &ProjectRecord, id: &str) -> Result<usize> {
    let components = document
        .setting("components")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    components
        .iter()
        .position(|c| c.get("id").and_then(Value::as_str) == Some(id))
        .ok_or_else(|| {
            let ids: Vec<String> = components
                .iter()
                .map(|c| c.get("id").map(py_str).unwrap_or_default())
                .collect();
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

/// `meta.components` in order, each with how many tasks have it, archived ones too.
///
/// # Errors
/// A task file that can't be read.
pub fn list_components(project: &Project) -> Result<Vec<Value>> {
    let store = project.store();
    let mut tasks = store.list_tasks()?;
    tasks.extend(store.list_archived()?);
    Ok(store
        .vocabulary()?
        .components
        .iter()
        .map(|c| {
            let id = c.get("id").cloned().unwrap_or(Value::Null);
            let count = tasks
                .iter()
                .filter(|t| {
                    t.get("components")
                        .and_then(Value::as_array)
                        .is_some_and(|list| list.contains(&id))
                })
                .count();
            let mut out = c.clone();
            out.insert("tasks".into(), json!(count));
            Value::Object(out)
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
) -> Result<(Value, ComponentMove)> {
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
        if component_at(&work.document, id).is_ok() {
            return Err(invalid(format!(
                "there is already a component {} (atm component edit changes it)",
                repr_str(id)
            )));
        }
        let mut component = Map::new();
        component.insert("id".into(), json!(id));
        // The name shown: the label given, else the label's own text (meta.labels), else none
        let shown = label
            .filter(|l| !l.is_empty())
            .map(String::from)
            .or_else(|| {
                from_label
                    .filter(|l| !l.is_empty())
                    .and_then(|l| label_text(work.document.stored_meta()?, l))
            });
        if let Some(shown) = shown {
            component.insert("label".into(), json!(shown));
        }
        component.insert("paths".into(), json!(paths));
        if let Some(review) = review.filter(|r| !r.is_empty()) {
            component.insert("review".into(), json!(review));
        }
        components_mut(&mut work.document).push(Value::Object(component.clone()));
        let moved = move_and_assign(work, &component, from_label, assign)?;
        Vocabulary::of_document(&work.document)?; // checks meta.components, as atm db init would
        Ok((Value::Object(component), moved))
    })
}

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
