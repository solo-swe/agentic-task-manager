//! The project's workflow (docs/v4/skills-and-workflows.md §1): direct or pull-request, its base, verify, CI rounds,
//! commit template, trailer rule, whether its branch is shared (ATM-900), and whether tasks get branches of their own
//! (ADR-018 §5.1).

use atm_common::project_info::{Branches, TrailerRule, Workflow, WorkflowType};
use atm_common::{BranchName, Error, Result};
use atm_db::TaskBranchSupport;
use atm_db::working::ChangeData;

use crate::project::Project;

/// `atm project workflow`: the project's workflow with its defaults, or none when none is set.
///
/// # Errors
/// A task file that can't be read, a workflow atm can't follow.
pub fn get_workflow(project: &Project) -> Result<Option<Workflow>> {
    project.store().record()?.info().workflow()
}

/// What `atm project workflow set` changes besides the type; what isn't given stays as it is.
#[derive(Debug, Clone, Default)]
pub struct WorkflowChange {
    /// The branch PRs target, or that direct pushes go to.
    pub base: Option<BranchName>,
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
    /// Several people on one shared branch (ATM-900).
    pub shared: Option<bool>,
    /// Where tasks' commits land (ADR-018 §5.1).
    pub branches: Option<Branches>,
}

/// `atm project workflow set`: its type, and what is given of the rest. Returns the workflow with its defaults.
///
/// # Errors
/// An unknown type, `--trailers require` without lines, a workflow atm can't follow.
pub fn set_workflow(
    project: &mut Project,
    workflow_type: Option<&str>,
    change: &WorkflowChange,
) -> Result<Workflow> {
    let Some(kind) = workflow_type.and_then(WorkflowType::parse) else {
        return Err(Error::Invalid(format!(
            "atm project workflow set needs a type: {}",
            WorkflowType::ALL.map(WorkflowType::as_str).join(" or ")
        )));
    };
    // `--trailers`: a rule, none to remove it, or the rule as it is
    let trailers = match change.trailers.as_deref() {
        Some("forbid") => Some(Some(TrailerRule::Forbid)),
        Some("require") => {
            if change.trailer.is_empty() {
                return Err(Error::Invalid(
                    "--trailers require needs at least one --trailer LINE".into(),
                ));
            }
            Some(Some(TrailerRule::require(change.trailer.clone())))
        }
        Some("none") => Some(None),
        _ => None,
    };
    let max_rounds = change
        .max_rounds
        .map(|rounds| {
            u64::try_from(rounds).map_err(|_| {
                Error::failed("meta.workflow.max_rounds must be a positive whole number")
            })
        })
        .transpose()?;
    // A branch per task only where the store can keep it (ATM-1132)
    if change.branches == Some(Branches::Task)
        && let TaskBranchSupport::SharedOnly(why) = project.store().task_branches()
    {
        return Err(Error::Invalid(format!(
            "--branches task can't be set: {why}"
        )));
    }
    project.change(|work: &mut ChangeData| {
        let mut workflow = work.record.own_workflow().cloned().unwrap_or_default();
        workflow.set_kind(kind);
        if let Some(base) = &change.base {
            workflow.set_base(base);
        }
        if let Some(verify) = change.verify {
            workflow.set_verify(verify);
        }
        if let Some(rounds) = max_rounds {
            workflow.set_max_rounds(rounds);
        }
        if let Some(template) = &change.commit_template {
            workflow.set_commit_template(template);
        }
        if let Some(rule) = trailers.clone() {
            workflow.set_trailers(rule);
        }
        if let Some(shared) = change.shared {
            workflow.set_shared(shared);
        }
        if let Some(branches) = change.branches {
            workflow.set_branches(branches);
        }
        work.record.set_workflow(workflow);
        // Checked before anything is written
        Ok(work.record.info().workflow()?.unwrap_or_default())
    })
}

#[cfg(test)]
mod tests;
