//! `atm component`: the project's components: list, add, edit, rename.

use atm_common::quote::quoted;
use atm_common::{ComponentId, Error, FieldChange, Label, Result, ReviewMode};
use atm_lib::Project;
use atm_lib::components::{
    ComponentDetails, ComponentEdit, ComponentMove, add_component, edit_component, list_components,
    rename_component,
};
use atm_lib::edit::no_task_with_label;
use clap::Subcommand;
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// The component commands.
#[derive(Debug, Subcommand)]
pub enum ComponentCommand {
    /// List components with their task counts.
    List,
    /// Add a component.
    Add {
        /// The component's ID (letters, digits, '.', '-', '_')
        component_id: String,
        /// Add, edit: the name shown
        #[arg(long)]
        label: Option<String>,
        /// Add: a glob over its files, e.g. 'dashboard/**' (repeatable)
        #[arg(long, value_name = "GLOB")]
        path: Vec<String>,
        /// Add, edit: how its tasks are reviewed
        #[arg(long)]
        review: Option<String>,
        /// Add, edit: every task with this label gets the component instead
        #[arg(long, value_name = "LABEL")]
        from_label: Option<String>,
        /// Add, edit: also give it to every task whose files its globs match
        #[arg(long)]
        assign: bool,
    },
    /// Edit a component.
    Edit {
        /// The component's ID (letters, digits, '.', '-', '_')
        component_id: String,
        /// The name shown (empty removes it)
        #[arg(long)]
        label: Option<String>,
        /// Add a glob over its files (repeatable)
        #[arg(long, value_name = "GLOB")]
        add_path: Vec<String>,
        /// How its tasks are reviewed (blocker, async, batch, none; empty removes it)
        #[arg(long)]
        review: Option<String>,
        /// Every task with this label gets the component instead
        #[arg(long, value_name = "LABEL")]
        from_label: Option<String>,
        /// Also give it to every task whose files its globs match
        #[arg(long)]
        assign: bool,
    },
    /// Rename a component's ID: the tasks listing it, archived ones too, follow.
    Rename {
        /// The component's ID
        component_id: String,
        /// Its new ID (letters, digits, '.', '-', '_')
        new: String,
    },
}

/// What `--from-label` and `--assign` did, e.g. "6 tasks from the label atm-cli, 2 more by their files".
fn moved_text(label: Option<&str>, moved: &ComponentMove, assign: bool) -> String {
    let label = label.filter(|l| !l.is_empty());
    let mut parts = Vec::new();
    if let Some(label) = label {
        let n = moved.from_label.len();
        parts.push(format!(
            "{n} task{} from the label {label}",
            if n == 1 { "" } else { "s" }
        ));
    }
    if assign {
        let more = if label.is_some() { "more " } else { "" };
        parts.push(format!("{} {more}by their files", moved.by_files.len()));
    }
    parts.join(", ")
}

/// The component `id` names, to find among the project's: one that can't be a component's ID is none of them, said
/// with the components there are.
fn component_to_find(project: &Project, id: &str) -> Result<ComponentId> {
    ComponentId::parse(id).or_else(|_| {
        let vocab = project.store().vocabulary()?;
        let ids: Vec<&str> = vocab.components.iter().map(|c| c.id().as_str()).collect();
        let listed = if ids.is_empty() {
            "none yet".to_string()
        } else {
            ids.join(", ")
        };
        Err(Error::Invalid(format!(
            "no component {}; the components: {listed}",
            quoted(id)
        )))
    })
}

/// `--review`'s mode.
fn review_option(review: &str) -> Result<ReviewMode> {
    ReviewMode::parse(review).ok_or_else(|| {
        Error::Invalid(format!(
            "--review {}: use one of {}",
            quoted(review),
            ReviewMode::names()
        ))
    })
}

/// `--from-label`'s label: one that can't be a label is on no task.
fn label_to_move(label: Option<&str>) -> Result<Option<Label>> {
    label
        .filter(|l| !l.is_empty())
        .map(|l| Label::parse(l).map_err(|_| no_task_with_label(l)))
        .transpose()
}

/// `--flag value` for each option given (`None` left out), in order, then `--assign`.
fn dry_line(what: &str, id: &str, options: &[(&str, Vec<&str>)], assign: bool) -> String {
    let mut parts = vec![id.to_string()];
    for (flag, values) in options {
        parts.extend(values.iter().map(|v| format!("--{flag} {v}")));
    }
    if assign {
        parts.push("--assign".into());
    }
    format!("[dry-run] would {what} component {}", parts.join(" "))
}

/// Run a component command in `folder`.
///
/// # Errors
/// What atm-lib refuses, and a task file that can't be read.
#[allow(clippy::too_many_lines)] // reason: one arm per command
pub fn run(command: ComponentCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    /// An option given with a value (an empty one counts as not given).
    fn some(v: Option<&String>) -> Option<&str> {
        v.map(String::as_str).filter(|s| !s.is_empty())
    }
    match command {
        ComponentCommand::List => {
            let project = folder.project()?;
            let listed = list_components(project)?;
            if ctx.json {
                print_json(&listed);
            } else if listed.is_empty() {
                say!(
                    project,
                    "No components yet: atm component add <id> --path GLOB."
                );
            } else {
                for listed in &listed {
                    let c = listed.component.component();
                    let mut details = Vec::new();
                    if let Some(label) = c.label().filter(|l| !l.is_empty()) {
                        details.push(format!("“{label}”"));
                    }
                    let paths: Vec<&str> = c.paths().collect();
                    details.push(if paths.is_empty() {
                        "no paths".into()
                    } else {
                        paths.join(", ")
                    });
                    if let Some(review) = c.review() {
                        details.push(format!("review {review}"));
                    }
                    let n = listed.tasks;
                    say!(
                        project,
                        "{} · {}: {n} task{}",
                        c.id(),
                        details.join(" · "),
                        if n == 1 { "" } else { "s" }
                    );
                }
            }
        }
        ComponentCommand::Add {
            component_id,
            label,
            path,
            review,
            from_label,
            assign,
        } => {
            if ctx.dry_run {
                let options = [
                    ("label", some(label.as_ref()).into_iter().collect()),
                    ("path", path.iter().map(String::as_str).collect()),
                    ("review", some(review.as_ref()).into_iter().collect()),
                    (
                        "from-label",
                        some(from_label.as_ref()).into_iter().collect(),
                    ),
                ];
                say!(
                    folder,
                    "{}",
                    dry_line("add", &component_id, &options, assign)
                );
                return Ok(());
            }
            let project = folder.project()?;
            let new_id = ComponentId::parse(&component_id)?;
            let review = some(review.as_ref()).map(review_option).transpose()?;
            let moving = label_to_move(from_label.as_deref())?;
            let (component, moved) = add_component(
                project,
                &new_id,
                label.as_deref(),
                &path,
                review,
                moving.as_ref(),
                assign,
            )?;
            if ctx.json {
                print_json(&ComponentAddition {
                    component: ComponentDetails::of(component),
                    from_label: &moved.from_label,
                    by_files: &moved.by_files,
                });
                return Ok(());
            }
            let text = moved_text(from_label.as_deref(), &moved, assign);
            if text.is_empty() {
                say!(project, "Added the component {component_id}.");
            } else {
                say!(project, "Added the component {component_id}: {text}.");
            }
        }
        ComponentCommand::Edit {
            component_id,
            label,
            add_path,
            review,
            from_label,
            assign,
        } => {
            if ctx.dry_run {
                let options = [
                    ("label", label.as_deref().into_iter().collect()),
                    ("add-path", add_path.iter().map(String::as_str).collect()),
                    ("review", review.as_deref().into_iter().collect()),
                    (
                        "from-label",
                        some(from_label.as_ref()).into_iter().collect(),
                    ),
                ];
                say!(
                    folder,
                    "{}",
                    dry_line("edit", &component_id, &options, assign)
                );
                return Ok(());
            }
            let project = folder.project()?;
            let edit = ComponentEdit {
                label: FieldChange::of_text(label),
                review: FieldChange::of_option(review.as_deref(), review_option)?,
            };
            let id = component_to_find(project, &component_id)?;
            let moving = label_to_move(from_label.as_deref())?;
            let edited = edit_component(project, &id, &edit, &add_path, moving.as_ref(), assign)?;
            if ctx.json {
                print_json(&ComponentChange {
                    component: ComponentDetails::of(edited.component),
                    changed: &edited.changed,
                    from_label: &edited.moved.from_label,
                    by_files: &edited.moved.by_files,
                });
                return Ok(());
            }
            let mut parts = Vec::new();
            if !edited.changed.is_empty() {
                parts.push(format!("changed {}", edited.changed.join(", ")));
            }
            let moved = moved_text(from_label.as_deref(), &edited.moved, assign);
            if !moved.is_empty() {
                parts.push(moved);
            }
            let text = if parts.is_empty() {
                "nothing changed".to_string()
            } else {
                parts.join(", ")
            };
            say!(project, "{component_id}: {text}");
        }
        ComponentCommand::Rename { component_id, new } => {
            if ctx.dry_run {
                say!(
                    folder,
                    "[dry-run] would rename component {component_id} to {new}"
                );
                return Ok(());
            }
            let new = ComponentId::parse(&new)?;
            let project = folder.project()?;
            let id = component_to_find(project, &component_id)?;
            let renamed = rename_component(project, &id, &new)?;
            if ctx.json {
                print_json(&ComponentRename {
                    from: &renamed.from,
                    to: &renamed.to,
                    tasks: renamed.tasks,
                    archived: renamed.archived,
                });
                return Ok(());
            }
            let n = renamed.tasks + renamed.archived;
            let archived = if renamed.archived > 0 {
                format!(" ({} archived)", renamed.archived)
            } else {
                String::new()
            };
            say!(
                project,
                "Renamed the component {} to {}: {n} task{}{archived} follow it.",
                renamed.from,
                renamed.to,
                if n == 1 { "" } else { "s" }
            );
        }
    }
    Ok(())
}

/// `atm component add --json`: the component, and the tasks it took from a label and by their files.
#[derive(Serialize)]
struct ComponentAddition<'a, C, M> {
    component: C,
    from_label: &'a M,
    by_files: &'a M,
}

/// `atm component edit --json`: the component, what changed, and the tasks it took.
#[derive(Serialize)]
struct ComponentChange<'a, C, F, M> {
    component: C,
    changed: &'a F,
    from_label: &'a M,
    by_files: &'a M,
}

/// `atm component rename --json`: its ID before and now, and how many tasks follow it.
#[derive(Serialize)]
struct ComponentRename<'a, I, N> {
    from: &'a I,
    to: &'a I,
    tasks: N,
    archived: N,
}

#[cfg(test)]
mod tests;
