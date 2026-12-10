//! `atm task add` and `atm task note` (the Python atm's `task_add` and `task_note`): what they read beyond atm-lib (the
//! file `--json-file` names, a description file) and what they print (the components a new task's files suggest).

use std::path::Path;

use atm_common::components::suggest_components;
use atm_common::{ComponentId, Error, ReleaseId, Result, SprintId, Task, Vocabulary};
use atm_lib::changes::add_task_note;
use atm_lib::edit::{ComponentChoice, NewTask, TaskReference, add_new_tasks};
use clap::Args;
use serde::Deserialize;
use serde_json::{Map, Value, json};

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
    let files: Vec<&str> = task.files().collect();
    let has = |c: &str| task.components().any(|own| own == c);
    let missing: Vec<String> = suggest_components(vocab, &files)
        .into_iter()
        .filter(|c| !has(c))
        .collect();
    if missing.is_empty() {
        return None;
    }
    let id = task.id().unwrap_or("None");
    let adds: Vec<String> = missing
        .iter()
        .map(|c| format!("--add-component {c}"))
        .collect();
    Some(format!(
        "  {id}: its files suggest the component{} {} (atm task edit {id} {})",
        if missing.len() > 1 { "s" } else { "" },
        missing.join(", "),
        adds.join(" ")
    ))
}

/// One of a file's entries: a JSON object.
#[derive(Deserialize)]
#[serde(transparent)]
struct Entry(Map<String, Value>);

/// What a file of new tasks holds: a list of task objects, or `{"tasks": [...]}`.
#[derive(Deserialize)]
#[serde(untagged)]
enum EntryFile {
    List(Vec<Entry>),
    Tasks { tasks: Vec<Entry> },
}

/// The tasks of an `atm task add --json-file`: a list of task objects, or `{"tasks": [...]}`, each read as a new task
/// (a field of the wrong type refused, saying which).
fn read_entries(path: &str, cwd: &Path) -> Result<Vec<NewTask>> {
    let text = crate::option_file::read_option_file(cwd, "json-file", path)?;
    let file: EntryFile = serde_json::from_str(&text).map_err(|_| {
        Error::Invalid(format!(
            "{path}: expected a JSON list of tasks (or {{\"tasks\": [...]}})"
        ))
    })?;
    let (EntryFile::List(entries) | EntryFile::Tasks { tasks: entries }) = file;
    entries
        .into_iter()
        .map(|Entry(fields)| {
            serde_json::from_value(Value::Object(fields)).map_err(|e| Error::Invalid(e.to_string()))
        })
        .collect()
}

/// The one task the options describe.
///
/// # Errors
/// A sprint, release or component that isn't an ID of one (exit code 2).
fn entry(args: AddArgs, description: Option<String>) -> Result<NewTask> {
    let named = |items: Vec<String>| items.into_iter().map(TaskReference::Text).collect();
    let given = |o: Option<String>| o.filter(|v| !v.is_empty());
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
        task_type: args.type_,
        priority: args.priority,
        description,
        labels: args.label,
        requirements: args.requirement,
        use_cases: Vec::new(),
        files: args.file,
        dependencies: named(args.dep),
        related: named(args.related),
        sprint: given(args.sprint)
            .map(|s| SprintId::parse(&s))
            .transpose()?,
        release: given(args.release)
            .map(|r| ReleaseId::parse(&r))
            .transpose()?,
        components,
        review: args.review,
        with: args.with_user,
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
            Some(file) if !file.is_empty() => println!("[dry-run] would add tasks from {file}"),
            _ => println!(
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
        vec![entry(args, description)?]
    };
    let added = add_new_tasks(folder.project_as(agent.as_deref())?, &entries)?;
    if ctx.json {
        print_json(&added.tasks);
        return Ok(());
    }
    for task in &added.tasks {
        folder.say(&format!(
            "Added {} {}",
            task.id().unwrap_or("None"),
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
        let last = task.notes().last().map_or(Value::Null, |n| json!(n));
        print_json(&last);
    } else {
        folder.say(&format!(
            "{}: note added ({} in all)",
            task.id().unwrap_or("None"),
            task.notes().count()
        ));
    }
    Ok(())
}
