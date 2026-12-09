//! `atm component edit`: a component's name, review mode and globs, and what it takes over.

use atm_common::{Result, Vocabulary};
use atm_db::working::ChangeData;
use serde_json::{Value, json};

use super::moving::{ComponentMove, move_and_assign};
use super::{check_options, component_at, invalid};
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
        let at = component_at(&work.document, id)?;
        let mut component = super::components_mut(&mut work.document)[at]
            .as_object()
            .cloned()
            .unwrap_or_default();
        let mut changed = Vec::new();
        for (key, value) in [("label", label), ("review", review)] {
            match value {
                Some("") if component.contains_key(key) => {
                    component.shift_remove(key);
                    changed.push(key.to_string());
                }
                Some(value)
                    if !value.is_empty()
                        && component.get(key).and_then(Value::as_str) != Some(value) =>
                {
                    component.insert(key.into(), json!(value));
                    changed.push(key.to_string());
                }
                _ => {}
            }
        }
        let mut paths: Vec<Value> = component
            .get("paths")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let before = paths.len();
        for glob in add_paths {
            if !paths.iter().any(|p| p == glob.as_str()) {
                paths.push(json!(glob));
            }
        }
        if paths.len() > before {
            component.insert("paths".into(), Value::Array(paths.clone()));
            changed.push("paths".into());
        }
        if assign && paths.is_empty() {
            return Err(invalid(format!(
                "--assign gives {id} to the tasks its globs match, and it has none: add --add-path"
            )));
        }
        super::components_mut(&mut work.document)[at] = Value::Object(component.clone());
        let moved = move_and_assign(work, &component, from_label, assign)?;
        Vocabulary::of_document(&work.document)?; // checks meta.components, as atm db init would
        Ok(EditedComponent {
            component: Value::Object(component),
            changed,
            moved,
        })
    })
}

#[cfg(test)]
mod tests;
