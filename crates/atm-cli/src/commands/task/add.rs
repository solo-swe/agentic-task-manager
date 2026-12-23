//! `atm task add` and `atm task note`: what they read beyond atm-lib (the
//! file `--json-file` names, a description file) and what they print (the components a new task's files suggest).

use std::collections::BTreeMap;
use std::path::Path;

use atm_common::components::suggest_components;
use atm_common::quote::quoted;
use atm_common::{
    ComponentId, Error, Label, PriorityId, ProjectPath, ReleaseId, Result, SprintId, Task, TaskId,
    TypeId, Vocabulary,
};
use atm_lib::changes::add_task_note;
use atm_lib::edit::{
    BatchReference, ComponentChoice, NewTask, add_new_tasks, collaborator, review_mode,
};
use clap::Args;
use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::commands::{Context, WorkingFolder, print_json};

/// `atm task add`'s options.
#[derive(Debug, Args)]
pub struct AddArgs {
    /// A short name (about 60 characters)
    #[arg(long)]
    name: Option<String>,
    /// The task type
    #[arg(long = "type")]
    type_: Option<String>,
    /// The sprint it goes into
    #[arg(long)]
    sprint: Option<String>,
    /// The release it ships in
    #[arg(long)]
    release: Option<String>,
    /// The priority
    #[arg(long)]
    priority: Option<String>,
    /// A label (repeatable)
    #[arg(long)]
    label: Vec<String>,
    /// What exactly to do
    #[arg(long)]
    description: Option<String>,
    /// Read the description from a file
    #[arg(long)]
    description_file: Option<String>,
    /// A task it depends on (repeatable)
    #[arg(long)]
    dep: Vec<String>,
    /// A file it creates or changes (repeatable)
    #[arg(long)]
    file: Vec<String>,
    /// A requirement (repeatable)
    #[arg(long)]
    requirement: Vec<String>,
    /// A component (repeatable)
    #[arg(long)]
    component: Vec<String>,
    /// auto: the components its files are in (otherwise only suggested)
    #[arg(long = "components", value_parser = ["auto"])]
    components_auto: Option<String>,
    /// How it is reviewed
    #[arg(long)]
    review: Option<String>,
    /// A related task (repeatable)
    #[arg(long)]
    related: Vec<String>,
    /// user: done together with the user
    #[arg(long = "with")]
    with_user: Option<String>,
    /// Add many from a JSON file
    #[arg(long)]
    json_file: Option<String>,
    /// Who adds them
    #[arg(long)]
    agent: Option<String>,
}

/// `atm task add` / `task edit --add-file` (SR-2.7): the components the task's files suggest that it doesn't have yet,
/// as a line with the command that sets them; none when there are none (or the project has no components).
pub fn suggestion_line(vocab: &Vocabulary, task: &Task) -> Option<String> {
    let has = |c: &ComponentId| task.components().any(|own| own == c);
    let missing: Vec<ComponentId> = suggest_components(vocab, &task.files())
        .into_iter()
        .filter(|c| !has(c))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let id = task.id().map_or("None", TaskId::as_str);
    let adds: Vec<String> = missing
        .iter()
        .map(|c| format!("--add-component {c}"))
        .collect();
    Some(format!(
        "  {id}: its files suggest the component{} {} (atm task edit {id} {})",
        if missing.len() > 1 { "s" } else { "" },
        crate::commands::joined(&missing, ", "),
        adds.join(" ")
    ))
}

/// What a file of new tasks holds, as its shape is checked: a list of task objects, or `{"tasks": [...]}`, each
/// entry's fields not yet read.
#[derive(Deserialize)]
#[serde(untagged)]
#[expect(dead_code, reason = "only which shape it is is read")]
#[expect(
    clippy::zero_sized_map_values,
    reason = "an entry's fields are only checked to be an object's"
)]
enum EntryFile {
    List(Vec<BTreeMap<String, IgnoredAny>>),
    Tasks {
        tasks: Vec<BTreeMap<String, IgnoredAny>>,
    },
}

/// A file of new tasks as `{"tasks": [...]}`, its entries read.
#[derive(Deserialize)]
struct TaskList {
    tasks: Vec<NewTask>,
}

/// The tasks of an `atm task add --json-file`: a list of task objects, or `{"tasks": [...]}`, each read as a new task
/// (a field of the wrong type refused, saying which and where in the file).
fn read_entries(path: &str, cwd: &Path) -> Result<Vec<NewTask>> {
    let text = crate::option_file::read_option_file(cwd, "json-file", path)?;
    let shape: EntryFile = serde_json::from_str(&text).map_err(|_| {
        Error::Invalid(format!(
            "{path}: expected a JSON list of tasks (or {{\"tasks\": [...]}})"
        ))
    })?;
    let entries = match shape {
        EntryFile::List(_) => serde_json::from_str::<Vec<NewTask>>(&text),
        EntryFile::Tasks { .. } => serde_json::from_str::<TaskList>(&text).map(|l| l.tasks),
    };
    entries.map_err(|e| Error::Invalid(format!("{path}: {e}")))
}

/// The type or priority `given` names among the project's `known` ones: one that can't be an ID is none of them, said
/// with those there are, as an unknown one is.
pub(super) fn known_id<T>(
    what: &str,
    given: &str,
    parse: fn(&str) -> Result<T>,
    known: &[String],
) -> Result<T> {
    parse(given).map_err(|_| {
        Error::Invalid(format!(
            "unknown {what} {}; use one of {}",
            quoted(given),
            known.join(", ")
        ))
    })
}

/// The one task the options describe, with the project's vocabularies to name a type or priority that isn't one.
///
/// # Errors
/// A sprint, release or component that isn't an ID of one, a type or priority that isn't one, a label, a file, a
/// review mode or a collaborator that can't be one (exit code 2).
fn entry(args: AddArgs, description: Option<String>, vocab: &Vocabulary) -> Result<NewTask> {
    let named = |items: Vec<String>| items.into_iter().map(BatchReference::Text).collect();
    let given = |o: Option<String>| o.filter(|v| !v.is_empty());
    let types = || -> Vec<String> { vocab.types.iter().map(|t| t.id.to_string()).collect() };
    let priorities =
        || -> Vec<String> { vocab.priorities.iter().map(|p| p.id.to_string()).collect() };
    let components = if args.components_auto.is_some() {
        ComponentChoice::Auto
    } else {
        ComponentChoice::Listed(
            args.component
                .iter()
                .map(|c| ComponentId::parse(c))
                .collect::<Result<Vec<_>>>()?,
        )
    };
    Ok(NewTask {
        placeholder: None,
        name: args.name,
        task_type: given(args.type_)
            .map(|t| known_id("type", &t, TypeId::parse, &types()))
            .transpose()?,
        priority: args
            .priority
            .map(|p| known_id("priority", &p, PriorityId::parse, &priorities()))
            .transpose()?,
        description,
        labels: args
            .label
            .iter()
            .map(|l| Label::parse(l))
            .collect::<Result<_>>()?,
        requirements: args.requirement,
        use_cases: Vec::new(),
        files: args
            .file
            .iter()
            .map(|f| ProjectPath::parse(f))
            .collect::<Result<_>>()?,
        dependencies: named(args.dep),
        related: named(args.related),
        sprint: given(args.sprint)
            .map(|s| SprintId::parse(&s))
            .transpose()?,
        release: given(args.release)
            .map(|r| ReleaseId::parse(&r))
            .transpose()?,
        components,
        review: given(args.review).map(|r| review_mode(&r)).transpose()?,
        with: given(args.with_user)
            .map(|w| collaborator(&w))
            .transpose()?,
    })
}

/// Run `atm task add` in `folder`.
///
/// # Errors
/// Both `--description` and `--description-file`, a file that can't be read, and what atm-lib refuses.
pub fn add(args: AddArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let given = |o: &Option<String>| o.as_deref().is_some_and(|v| !v.is_empty());
    if given(&args.description) && given(&args.description_file) {
        return Err(Error::Invalid(
            "--description and --description-file can't both be given".into(),
        ));
    }
    if ctx.dry_run {
        match &args.json_file {
            Some(file) if !file.is_empty() => say!(folder, "[dry-run] would add tasks from {file}"),
            _ => say!(
                folder,
                "[dry-run] would add task {}",
                args.name.as_deref().unwrap_or("None")
            ),
        }
        return Ok(());
    }
    let cwd = folder.path();
    let agent = args.agent.clone();
    let entries = if let Some(file) = args.json_file.as_deref().filter(|f| !f.is_empty()) {
        read_entries(file, cwd)?
    } else {
        let description = match args.description_file.as_deref().filter(|f| !f.is_empty()) {
            Some(file) => Some(crate::option_file::read_option_file(
                cwd,
                "description-file",
                file,
            )?),
            None => args.description.clone(),
        };
        let vocab = folder.project_as(agent.as_deref())?.store().vocabulary()?;
        vec![entry(args, description, vocab)?]
    };
    let added = add_new_tasks(folder.project_as(agent.as_deref())?, &entries)?;
    if ctx.json {
        print_json(&added.tasks);
        return Ok(());
    }
    for task in &added.tasks {
        folder.say(&format!(
            "Added {} {}",
            task.id().map_or("None", TaskId::as_str),
            task.name().unwrap_or("None")
        ));
        if let Some(line) = suggestion_line(&added.vocab, task) {
            folder.say(&line);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// `atm task note`'s arguments.
#[derive(Debug, Args)]
pub struct NoteArgs {
    /// The task ID
    task_id: String,
    /// The note text
    text: String,
    /// Who writes it
    #[arg(long)]
    agent: Option<String>,
}

/// Run `atm task note` in `folder`.
///
/// # Errors
/// An unknown task, a note too long, a store error.
pub fn note(args: &NoteArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let project = folder.project_as(args.agent.as_deref())?;
    let stored = project.working_task(&args.task_id)?;
    if ctx.dry(&format!("add a note to {}", args.task_id)) {
        return Ok(());
    }
    let task = add_task_note(project, &stored, &args.text)?;
    if ctx.json {
        print_json(&task.notes().last());
    } else {
        folder.say(&format!(
            "{}: note added ({} in all)",
            task.id().map_or("None", TaskId::as_str),
            task.notes().count()
        ));
    }
    Ok(())
}
