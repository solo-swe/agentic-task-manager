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
        component_id: String,
        #[arg(long)]
        label: Option<String>,
        #[arg(long, value_name = "GLOB")]
        path: Vec<String>,
        #[arg(long)]
        review: Option<String>,
        #[arg(long, value_name = "LABEL")]
        from_label: Option<String>,
        #[arg(long)]
        assign: bool,
    },
    /// Edit a component.
    Edit {
        component_id: String,
        #[arg(long)]
        label: Option<String>,
        #[arg(long, value_name = "GLOB")]
        add_path: Vec<String>,
        #[arg(long)]
        review: Option<String>,
        #[arg(long, value_name = "LABEL")]
        from_label: Option<String>,
        #[arg(long)]
        assign: bool,
    },
    /// Rename a component's ID: the tasks listing it, archived ones too, follow.
    Rename { component_id: String, new: String },
}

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

fn review_option(review: &str) -> Result<ReviewMode> {
    ReviewMode::parse(review).ok_or_else(|| {
        Error::Invalid(format!(
            "--review {}: use one of {}",
            quoted(review),
            ReviewMode::names()
        ))
    })
}

fn label_to_move(label: Option<&str>) -> Result<Option<Label>> {
    label
        .filter(|l| !l.is_empty())
        .map(|l| Label::parse(l).map_err(|_| no_task_with_label(l)))
        .transpose()
}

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
#[allow(clippy::too_many_lines, reason = "one arm per command")]
pub fn run(command: ComponentCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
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

#[derive(Serialize)]
struct ComponentAddition<'a, C, M> {
    component: C,
    from_label: &'a M,
    by_files: &'a M,
}

#[derive(Serialize)]
struct ComponentChange<'a, C, F, M> {
    component: C,
    changed: &'a F,
    from_label: &'a M,
    by_files: &'a M,
}

#[derive(Serialize)]
struct ComponentRename<'a, I, N> {
    from: &'a I,
    to: &'a I,
    tasks: N,
    archived: N,
}

#[cfg(test)]
mod tests;
