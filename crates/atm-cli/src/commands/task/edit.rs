//! `atm task edit <id>` (the Python atm's `task_edit`): a task's definition, never its status; what changed, in words.

use atm_common::{
    ComponentId, Error, FieldChange, Label, PriorityId, ProjectPath, Result, TaskId, TaskReference,
    TypeId,
};
use atm_lib::edit::{TaskEdit, collaborator, edit_existing_task, review_mode, sprint_named};
use clap::Args;

use super::add::{known_id, suggestion_line};
use crate::commands::{Context, WorkingFolder, print_json};

/// `atm task edit`'s arguments and options.
#[derive(Debug, Args)]
#[allow(clippy::struct_excessive_bools)] // reason: each is one of the command's flags, as the Python atm has them
pub struct EditArgs {
    /// The task ID
    task_id: String,
    #[arg(long)]
    name: Option<String>,
    #[arg(long)]
    description: Option<String>,
    #[arg(long)]
    description_file: Option<String>,
    #[arg(long)]
    sprint: Option<String>,
    #[arg(long)]
    backlog: bool,
    #[arg(long = "type")]
    type_: Option<String>,
    #[arg(long)]
    priority: Option<String>,
    #[arg(long)]
    release: Option<String>,
    #[arg(long)]
    review: Option<String>,
    #[arg(long)]
    add_file: Vec<String>,
    #[arg(long)]
    remove_file: Vec<String>,
    #[arg(long)]
    add_dep: Vec<String>,
    #[arg(long)]
    remove_dep: Vec<String>,
    #[arg(long)]
    add_label: Vec<String>,
    #[arg(long)]
    remove_label: Vec<String>,
    #[arg(long)]
    add_component: Vec<String>,
    #[arg(long)]
    remove_component: Vec<String>,
    #[arg(long)]
    add_related: Vec<String>,
    #[arg(long)]
    remove_related: Vec<String>,
    #[arg(long)]
    add_requirement: Vec<String>,
    #[arg(long)]
    remove_requirement: Vec<String>,
    #[arg(long)]
    add_use_case: Vec<String>,
    #[arg(long)]
    remove_use_case: Vec<String>,
    /// auto: add the components its files are in (otherwise only suggested)
    #[arg(long = "components", value_parser = ["auto"])]
    components_auto: Option<String>,
    #[arg(long = "with")]
    with_user: Option<String>,
    #[arg(long)]
    agent: Option<String>,
}

#[cfg(test)]
mod tests;

/// The entries to add, each parsed: one that can't be one is refused.
fn adding<T>(given: &[String], parse: fn(&str) -> Result<T>) -> Result<Vec<T>> {
    given.iter().map(|g| parse(g)).collect()
}

/// The entries to take away that the task can hold: one that can't be one isn't there to take.
fn removing<T>(given: &[String], parse: fn(&str) -> Result<T>) -> Vec<T> {
    given.iter().filter_map(|g| parse(g).ok()).collect()
}

/// Run `atm task edit` in `folder`.
///
/// # Errors
/// Options that can't go together, a description file that can't be read, and what atm-lib refuses.
pub fn edit(args: EditArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let file = args.description_file.clone().filter(|f| !f.is_empty());
    if args.description.is_some() && file.is_some() {
        return Err(Error::Invalid(
            "--description and --description-file can't both be given".into(),
        ));
    }
    if args.sprint.is_some() && args.backlog {
        return Err(Error::Invalid(
            "--sprint and --backlog can't both be given".into(),
        ));
    }
    let description = match &file {
        Some(file) => Some(crate::option_file::read_option_file(
            folder.path(),
            "description-file",
            file,
        )?),
        None => args.description,
    };
    let added_files = !args.add_file.is_empty();
    let project = folder.project_as(args.agent.as_deref())?;
    let stored = project.working_task(&args.task_id)?;
    let vocab = project.store().vocabulary()?;
    let types = || -> Vec<String> { vocab.types.iter().map(|t| t.id.to_string()).collect() };
    let priorities =
        || -> Vec<String> { vocab.priorities.iter().map(|p| p.id.to_string()).collect() };
    // Tasks named by key, alias or UUID are stored by UUID (ADR-007 §5); a reference to take away that names no task
    // (a dangling one) is taken away as written
    // Another project's task too, by its key (ADR-007 §7)
    let loose = |refs: &[String]| -> Vec<TaskReference> {
        refs.iter()
            .filter_map(|r| {
                project
                    .resolve_task(r)
                    .map(TaskReference::Task)
                    .or_else(|_| TaskReference::parse(r))
                    .ok()
            })
            .collect()
    };
    let change = TaskEdit {
        name: args.name,
        description,
        sprint: match (args.sprint, args.backlog) {
            (Some(name), _) => FieldChange::Set(sprint_named(project, &name)?),
            (None, true) => FieldChange::Remove,
            (None, false) => FieldChange::Keep,
        },
        type_: args
            .type_
            .map(|t| known_id("type", &t, TypeId::parse, &types()))
            .transpose()?,
        priority: args
            .priority
            .map(|p| known_id("priority", &p, PriorityId::parse, &priorities()))
            .transpose()?,
        release: FieldChange::of_option(args.release.as_deref(), |r| {
            vocab.release_named(r).map(|release| release.id().clone())
        })?,
        review: FieldChange::of_option(args.review.as_deref(), review_mode)?,
        with_: FieldChange::of_option(args.with_user.as_deref(), collaborator)?,
        components_auto: args.components_auto.is_some(),
        add_files: adding(&args.add_file, ProjectPath::parse)?,
        remove_files: removing(&args.remove_file, ProjectPath::parse),
        add_dependencies: project.resolve_dependencies(&args.add_dep)?,
        remove_dependencies: loose(&args.remove_dep),
        add_labels: adding(&args.add_label, Label::parse)?,
        remove_labels: removing(&args.remove_label, Label::parse),
        add_components: adding(&args.add_component, ComponentId::parse)?,
        remove_components: removing(&args.remove_component, ComponentId::parse),
        add_related: project.resolve_dependencies(&args.add_related)?,
        remove_related: loose(&args.remove_related),
        add_requirements: args.add_requirement,
        remove_requirements: args.remove_requirement,
        add_use_cases: args.add_use_case,
        remove_use_cases: args.remove_use_case,
    };
    // After the description file is read and the task and its new references are found (audit C17)
    if ctx.dry(&format!("edit task {}", args.task_id)) {
        return Ok(());
    }
    let edited = edit_existing_task(project, &stored, &change)?;
    if ctx.json {
        print_json(&edited.task);
        return Ok(());
    }
    let id = edited.task.id().map_or("None", TaskId::as_str);
    if edited.changed.is_empty() {
        println!("{id}: nothing changed");
    } else {
        println!("{id}: changed {}", edited.changed.join(", "));
    }
    // New files may put the task in components it isn't in yet (SR-2.7): suggested, not set
    if added_files && let Some(line) = suggestion_line(&edited.vocab, &edited.task) {
        println!("{line}");
    }
    Ok(())
}
