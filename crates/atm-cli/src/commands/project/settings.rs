//! `atm project config|workflow|logo`: the project's settings.

use atm_common::project_info::{Branches, TrailerRule, Workflow, WorkflowType};
use atm_common::{Error, Result};
use atm_lib::Project;
use atm_lib::code::default_base;
use atm_lib::settings::{
    WorkflowChange, get_logo, get_workflow, set_logo, set_workflow, unset_logo,
};
use clap::Args;
use serde::Serialize;

use crate::commands::{Context, WorkingFolder, print_json};

/// A value that must be one of `choices` (or not given), refused otherwise (exit code 2).
fn choice(name: &str, value: Option<&str>, choices: &[&str]) -> Result<()> {
    match value {
        Some(v) if !choices.contains(&v) => Err(Error::Invalid(format!(
            "{name}: invalid choice '{v}' (choose from {})",
            choices.join(", ")
        ))),
        _ => Ok(()),
    }
}

/// With `--dry-run`, say what would be done; whether it was a dry run ([`Context::dry`]).
fn dry(ctx: Context, what: &str) -> bool {
    ctx.dry(what)
}

/// `atm project config`: where the task files are.
///
/// # Errors
/// A task folder that fails its checks.
pub fn config(ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let paths = crate::commands::db::maintenance(folder.project()?)?.task_paths()?;
    if ctx.json {
        print_json(&paths);
        return Ok(());
    }
    for line in paths.lines() {
        println!("{line}");
    }
    Ok(())
}

/// `atm project workflow`'s arguments and options.
#[derive(Debug, Args)]
pub struct WorkflowArgs {
    /// set: change the workflow
    pub(super) action: Option<String>,
    /// direct or pull-request
    pub(super) wf_type: Option<String>,
    /// The branch PRs target, or that direct pushes to
    #[arg(long)]
    pub(super) base: Option<String>,
    /// Run the project's verify before pushing (true|false)
    #[arg(long)]
    pub(super) verify: Option<String>,
    /// CI fix rounds before /atm-push stops
    #[arg(long)]
    pub(super) max_rounds: Option<i64>,
    /// Commit messages, e.g. "feat({id}): {name}"
    #[arg(long, value_name = "TEXT")]
    pub(super) commit_template: Option<String>,
    /// forbid Co-Authored-By lines, require the --trailer lines, or none (the agent's)
    #[arg(long)]
    pub(super) trailers: Option<String>,
    /// A required trailer line
    #[arg(long, value_name = "LINE")]
    pub(super) trailer: Vec<String>,
    /// Several people work on one shared branch: the loops pull before a task and push its start (true|false)
    #[arg(long)]
    pub(super) shared: Option<String>,
    /// Where tasks' commits land: shared (one branch, the default) or task (a branch per task, atm/<KEY>, merged on
    /// approval; refused where the tasks are kept with the work, in .agentic-task-manager/)
    #[arg(long)]
    pub(super) branches: Option<String>,
}

fn describe_workflow(workflow: Option<&Workflow>, project: &Project) -> String {
    let Some(w) = workflow else {
        return "No workflow set: /atm-push asks for one, or run `atm project workflow set direct|pull-request`.".into();
    };
    let base = w.base().map_or_else(
        || format!("{} (the remote's default branch)", default_base(project)),
        ToString::to_string,
    );
    let trailers = match w.trailers() {
        Some(TrailerRule::Forbid) => "none (Co-Authored-By lines are removed)".to_string(),
        Some(TrailerRule::Require(rule)) => format!("required: {}", rule.lines().join("; ")),
        None => "as the agent writes them".to_string(),
    };
    let verify = if w.verify() == Some(true) {
        "yes"
    } else {
        "no"
    };
    [
        format!(
            "workflow: {}",
            w.kind().map(WorkflowType::as_str).unwrap_or_default()
        ),
        format!("  base: {base}"),
        format!("  verify before pushing: {verify}"),
        format!(
            "  CI fix rounds: {}",
            w.max_rounds().map(|r| r.to_string()).unwrap_or_default()
        ),
        format!(
            "  commit message: {}",
            w.commit_template().unwrap_or_default()
        ),
        format!("  trailers: {trailers}"),
        format!(
            "  shared branch: {}",
            if w.shared() == Some(true) {
                "yes"
            } else {
                "no"
            }
        ),
        format!(
            "  branches: {}",
            match w.branches_or_default() {
                Branches::Shared => "shared (each task's commits on one branch)",
                Branches::Task => "task (a branch per task, atm/<KEY>, merged on approval)",
            }
        ),
    ]
    .join("\n")
}

/// `atm project workflow [set TYPE]`: print the project's workflow, or set it.
///
/// # Errors
/// A bad choice, an unknown type, a workflow atm can't follow, task data that can't be read.
pub fn workflow(args: WorkflowArgs, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    choice("action", args.action.as_deref(), &["set"])?;
    choice("--verify", args.verify.as_deref(), &["true", "false"])?;
    choice("--shared", args.shared.as_deref(), &["true", "false"])?;
    choice(
        "--branches",
        args.branches.as_deref(),
        &Branches::ALL.map(Branches::as_str),
    )?;
    choice(
        "--trailers",
        args.trailers.as_deref(),
        &["forbid", "require", "none"],
    )?;
    let project = folder.project()?;
    let current = if args.action.is_none() {
        get_workflow(project)?
    } else {
        if dry(
            ctx,
            &format!(
                "set the workflow to {}",
                args.wf_type.as_deref().unwrap_or("None")
            ),
        ) {
            return Ok(());
        }
        let change = WorkflowChange {
            // Refused as doctor refuses one in the file, which is what it would be
            base: args
                .base
                .as_deref()
                .map(|base| {
                    atm_common::BranchName::parse(base)
                        .map_err(|_| atm_common::project_info::base_refusal())
                })
                .transpose()?,
            verify: args.verify.as_deref().map(|v| v == "true"),
            max_rounds: args.max_rounds,
            commit_template: args.commit_template,
            trailers: args.trailers,
            trailer: args.trailer,
            shared: args.shared.as_deref().map(|s| s == "true"),
            branches: args.branches.as_deref().and_then(Branches::parse),
        };
        Some(set_workflow(project, args.wf_type.as_deref(), &change)?)
    };
    if ctx.json {
        match &current {
            Some(workflow) => print_json(workflow),
            None => print_json(&NoWorkflow { r#type: None }),
        }
    } else {
        println!("{}", describe_workflow(current.as_ref(), project));
    }
    Ok(())
}

/// `atm project workflow --json` when the project names none.
#[derive(Serialize)]
struct NoWorkflow {
    r#type: Option<&'static str>,
}

/// `atm project logo --json`: the logo the dashboard shows and where it is from (none: no logo), and `meta.logo`.
#[derive(Serialize)]
struct LogoShown<'a, P, S, C> {
    logo: Option<&'a P>,
    source: Option<&'a S>,
    set: &'a C,
}

/// `atm project logo set|unset --json`: the logo now (none: unset).
#[derive(Serialize)]
struct LogoSet<P> {
    logo: Option<P>,
}

/// `atm project logo [set PATH | unset]`: print, set or unset the project's logo (`meta.logo`).
///
/// # Errors
/// A bad choice or argument, an image the dashboard can't be given, task data that can't be read.
pub fn logo(
    action: Option<&str>,
    path: Option<&str>,
    ctx: Context,
    folder: &mut WorkingFolder,
) -> Result<()> {
    choice("action", action, &["set", "unset"])?;
    if let Some(action) = action
        && dry(ctx, &format!("{action} the logo"))
    {
        return Ok(());
    }
    let cwd = folder.path();
    let project = folder.project()?;
    match action {
        None => {
            if let Some(path) = path {
                return Err(Error::Invalid(format!(
                    "unexpected argument '{path}' (atm project logo set PATH)"
                )));
            }
            let (found, chosen) = get_logo(project)?;
            if ctx.json {
                print_json(&LogoShown {
                    logo: found.as_ref().map(|l| &l.path),
                    source: found.as_ref().map(|l| &l.source),
                    set: &chosen,
                });
            } else if let Some(found) = found {
                let hint = if found.source == "found" {
                    " (found; set one with `atm project logo set <path>`)"
                } else {
                    ""
                };
                println!("{}{hint}", found.path);
            } else if let Some(chosen) = chosen.filter(|c| !c.is_empty()) {
                println!(
                    "meta.logo is {chosen}, which isn't a usable logo (missing, too large, or outside the project)."
                );
            } else {
                println!(
                    "No logo. Set one with `atm project logo set <path>` (SVG, PNG, WebP or ICO, inside the project)."
                );
            }
        }
        Some("unset") => {
            let removed = unset_logo(project)?;
            if ctx.json {
                print_json(&LogoSet::<&str> { logo: None });
            } else {
                println!(
                    "{}",
                    if removed {
                        "Logo unset."
                    } else {
                        "No logo was set."
                    }
                );
            }
        }
        Some(_) => {
            let Some(path) = path else {
                return Err(Error::Invalid("atm project logo set needs a path".into()));
            };
            // The path is relative to where atm runs, like every path atm takes; atm-lib keeps it relative to the
            // project
            let relative = set_logo(project, path, cwd)?;
            if ctx.json {
                print_json(&LogoSet {
                    logo: Some(&relative),
                });
            } else {
                println!("Logo set: {relative}");
            }
        }
    }
    Ok(())
}
