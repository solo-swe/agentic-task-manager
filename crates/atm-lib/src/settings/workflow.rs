//! The project's workflow (docs/v4/skills-and-workflows.md §1): direct or pull-request, its base, verify, CI rounds,
//! commit template and trailer rule.

use atm_common::vocabulary::{WORKFLOW_TYPES, workflow_of};
use atm_common::{Error, Result};
use atm_db::working::ChangeData;
use serde_json::{Map, Value, json};

use super::{meta_mut, meta_of};
use crate::project::Project;

/// `atm project workflow`: the project's workflow with its defaults, or none when none is set.
///
/// # Errors
/// A task file that can't be read, a workflow atm can't follow.
pub fn get_workflow(project: &Project) -> Result<Option<Map<String, Value>>> {
    workflow_of(&meta_of(project.store().document()?))
}

/// What `atm project workflow set` changes besides the type; what isn't given stays as it is.
#[derive(Debug, Clone, Default)]
pub struct WorkflowChange {
    /// The branch PRs target, or that direct pushes go to.
    pub base: Option<String>,
    /// Run the project's verify before pushing.
    pub verify: Option<bool>,
    /// CI fix rounds before `/atm-push` stops.
    pub max_rounds: Option<i64>,
    /// The commit message's template.
    pub commit_template: Option<String>,
    /// `forbid`, `require` (with `trailer`) or `none` (removes the rule).
    pub trailers: Option<String>,
    /// The trailer lines `require` asks for.
    pub trailer: Vec<String>,
}

/// `atm project workflow set`: its type, and what is given of the rest. Returns the workflow with its defaults.
///
/// # Errors
/// An unknown type, `--trailers require` without lines, a workflow atm can't follow.
pub fn set_workflow(
    project: &mut Project,
    workflow_type: Option<&str>,
    change: &WorkflowChange,
) -> Result<Map<String, Value>> {
    let Some(workflow_type) = workflow_type.filter(|t| WORKFLOW_TYPES.contains(t)) else {
        return Err(Error::Invalid(format!(
            "atm project workflow set needs a type: {}",
            WORKFLOW_TYPES.join(" or ")
        )));
    };
    let mut changes = Map::new();
    changes.insert("type".into(), json!(workflow_type));
    if let Some(base) = &change.base {
        changes.insert("base".into(), json!(base));
    }
    if let Some(verify) = change.verify {
        changes.insert("verify".into(), json!(verify));
    }
    if let Some(rounds) = change.max_rounds {
        changes.insert("max_rounds".into(), json!(rounds));
    }
    if let Some(template) = &change.commit_template {
        changes.insert("commit_template".into(), json!(template));
    }
    match change.trailers.as_deref() {
        Some("forbid") => {
            changes.insert("trailers".into(), json!("forbid"));
        }
        Some("require") => {
            if change.trailer.is_empty() {
                return Err(Error::Invalid(
                    "--trailers require needs at least one --trailer LINE".into(),
                ));
            }
            changes.insert("trailers".into(), json!({"require": change.trailer}));
        }
        _ => {}
    }
    let remove_trailers = change.trailers.as_deref() == Some("none");
    project.change(|work: &mut ChangeData| {
        let meta = meta_mut(&mut work.document);
        let mut workflow = meta
            .get("workflow")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        for (key, value) in &changes {
            workflow.insert(key.clone(), value.clone());
        }
        if remove_trailers {
            workflow.shift_remove("trailers");
        }
        meta.insert("workflow".into(), Value::Object(workflow));
        // Checked before anything is written
        Ok(workflow_of(meta)?.unwrap_or_default())
    })
}

#[cfg(test)]
mod tests;
