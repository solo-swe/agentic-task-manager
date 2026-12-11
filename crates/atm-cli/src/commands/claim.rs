//! `atm claim`: claims' lifecycle: list, heartbeat (with `--auto`, the
//! plugin's hook), and hold (T-437), whose watcher is this binary started detached (`atm _claim-watch`).

use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use atm_common::{Actor, Error, Instant, Result, TaskId};
use atm_lib::Project;
use atm_lib::actor::{agent_identity, session_identity};
use atm_lib::claims::{expire_claims, renew_due_claims, renew_lease};

use crate::process::process_started;
use clap::{Args, Subcommand};
use serde::Serialize;

use super::{Context, WorkingFolder, print_json};

/// `atm claim hold`: how long a watcher may hold a claim, by default and at most, in minutes.
const HOLD_MAX_MINUTES: f64 = 240.0;
const HOLD_LIMIT_MINUTES: f64 = 720.0;

/// The claim commands.
#[derive(Debug, Subcommand)]
pub enum ClaimCommand {
    /// List live claims, shared by all worktrees of this clone.
    List,
    /// Extend your claim's lease.
    Heartbeat {
        /// The task ID
        task_id: Option<String>,
        /// Renew your claims if their last renewal is ten minutes old; silent (for a harness's hook)
        #[arg(long)]
        auto: bool,
        /// Who you are
        #[arg(long)]
        agent: Option<String>,
    },
    /// Keep your claim alive while the shell that runs this lives: `atm claim hold T-1 && npm test`. atm runs nothing:
    /// a watcher renews the claim until that shell ends, the claim is released or finished, or --max is up.
    Hold(HoldArgs),
}

/// `atm claim hold`'s options.
#[derive(Debug, Args)]
pub struct HoldArgs {
    /// The task ID
    task_id: String,
    /// Stop after this long at most (up to 720)
    #[arg(long = "max", value_name = "MINUTES", default_value_t = HOLD_MAX_MINUTES)]
    max_minutes: f64,
    /// Renew this often (default: three times per lease, at least once a minute)
    #[arg(long, value_name = "SECONDS")]
    every: Option<f64>,
    /// Who you are
    #[arg(long)]
    agent: Option<String>,
}

/// `atm _claim-watch`: what `claim hold` leaves behind, as its arguments.
#[derive(Debug, Args)]
pub struct WatchArgs {
    /// The task ID
    task_id: String,
    /// The shell to follow
    #[arg(long)]
    shell: u32,
    /// When that shell started (2026-10-24T18:00:00Z)
    #[arg(long)]
    started: Instant,
    /// When to stop at the latest (seconds since 1970)
    #[arg(long)]
    until: f64,
    /// Renew this often, in seconds
    #[arg(long)]
    every: f64,
    /// Whose claim it is
    #[arg(long)]
    agent: String,
}

/// Run a claim command in `folder`.
///
/// # Errors
/// What atm-lib refuses (no live claim, someone else's), bad options.
pub fn run(command: ClaimCommand, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    match command {
        ClaimCommand::List => list(ctx, folder),
        ClaimCommand::Heartbeat {
            task_id,
            auto,
            agent,
        } => {
            // A key, an earlier prefix, an alias or a UUID (ADR-007 §5)
            let task_id = match task_id.filter(|t| !t.is_empty()) {
                Some(t) => Some(folder.resolved_one(&t)?),
                None => None,
            };
            heartbeat(task_id.as_ref(), auto, agent.as_deref(), ctx, folder)
        }
        ClaimCommand::Hold(mut args) => {
            let task_id = folder.resolved_one(&args.task_id)?;
            args.task_id = task_id.to_string();
            hold(&args, &task_id, ctx, folder)
        }
    }
}

/// `3s`, `5m`, `2h 10m`.
pub(crate) fn format_duration(span: std::time::Duration) -> String {
    let seconds = span.as_secs();
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m", seconds / 60)
    } else {
        format!("{}h {}m", seconds / 3600, seconds % 3600 / 60)
    }
}

fn list(ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    let project = folder.project()?;
    let current = project.now();
    let live = expire_claims(project)?.claims;
    if ctx.json {
        print_json(&live);
        return Ok(());
    }
    if live.is_empty() {
        println!("No live claims.");
        return Ok(());
    }
    for c in &live {
        // A lease already up (or with no end) has nothing left
        let left = c
            .lease_expires_at()
            .and_then(|until| until.duration_since(current))
            .unwrap_or_default();
        let branch = c.branch().map_or("-", atm_common::BranchName::as_str);
        println!(
            "{}  {}  {branch}  {} left  ({})",
            c.task()
                .map_or_else(|| "None".to_string(), ToString::to_string),
            c.agent()
                .map_or_else(|| "None".to_string(), ToString::to_string),
            format_duration(left),
            c.worktree()
                .map_or_else(|| "None".to_string(), ToString::to_string)
        );
    }
    Ok(())
}

/// The tool call a harness's hook follows, as its JSON on stdin tells it (`{session_id, cwd, …}`): the folder the call
/// ran in and the harness's session, each when it names one. Anything else on stdin (nothing, a terminal, text that
/// isn't a JSON object) tells neither.
#[derive(Debug, Default, PartialEq, Eq)]
struct HookCall {
    folder: Option<PathBuf>,
    session: Option<String>,
}

impl HookCall {
    /// The call this hook's stdin tells of
    fn on_stdin() -> Self {
        let mut stdin = std::io::stdin();
        let mut text = String::new();
        if stdin.is_terminal() || stdin.read_to_string(&mut text).is_err() {
            return Self::default();
        }
        Self::read(&text)
    }

    /// The call `text` tells of
    fn read(text: &str) -> Self {
        let input = atm_lib::agent_hooks::HookInput::parse(text);
        Self {
            folder: input.cwd.filter(|cwd| !cwd.is_empty()).map(PathBuf::from),
            session: input.session_id.filter(|session| !session.is_empty()),
        }
    }
}

/// `heartbeat --auto`, for a harness's hook after every tool call (CLI-6.2; the plugin's, before 0.33.0): renew this agent's live claims once
/// their last renewal is ten minutes old. It never prints and never fails, so a tool call is never disturbed.
fn auto_heartbeat(agent: Option<&str>, cwd: &Path) {
    let call = HookCall::on_stdin();
    let folder = call.folder.as_deref().filter(|p| p.is_dir()).unwrap_or(cwd);
    let env_agent = std::env::var("ATM_AGENT").is_ok_and(|a| !a.is_empty());
    let actor = match call.session {
        // The same identity atm commands get in that folder: a subagent in a linked worktree renews its own claims
        Some(session) if agent.is_none_or(str::is_empty) && !env_agent => {
            session_identity(&session, folder)
        }
        _ => agent_identity(agent, cwd),
    };
    renew_due_claims_of(&actor, &mut WorkingFolder::new(folder));
}

/// Renew `actor`'s claims due for it in `folder`'s project, which joins the default workspace if it hasn't. A folder
/// without a task file has no claims to renew: it is left alone, as every error here is.
fn renew_due_claims_of(actor: &Actor, folder: &mut WorkingFolder) {
    if let Ok(project) = folder.project_as(Some(&actor.to_string()))
        && project.store().list_tasks().is_ok()
    {
        project.join_default_workspace_if_needed();
        let _ = renew_due_claims(project);
    }
}

fn heartbeat(
    task_id: Option<&TaskId>,
    auto: bool,
    agent: Option<&str>,
    ctx: Context,
    folder: &mut WorkingFolder,
) -> Result<()> {
    if ctx.dry_run {
        if auto {
            println!("[dry-run] would renew claims due for it");
        } else {
            println!(
                "[dry-run] would extend the lease on {}",
                task_id.map_or_else(|| "None".to_owned(), ToString::to_string)
            );
        }
        return Ok(());
    }
    if auto {
        auto_heartbeat(agent, folder.path());
        return Ok(());
    }
    let Some(task_id) = task_id else {
        return Err(Error::Invalid(
            "atm claim heartbeat needs a task ID (or --auto)".into(),
        ));
    };
    let claim = renew_lease(folder.project_as(agent)?, task_id, true)?.claim;
    if ctx.json {
        print_json(&claim);
    } else {
        folder.say(&format!(
            "{task_id}: lease extended to {}",
            shown(claim.lease_expires_at())
        ));
    }
    Ok(())
}

/// A time as a line shows it: `None` when there is none.
fn shown(at: Option<Instant>) -> String {
    at.map_or_else(|| "None".to_owned(), |at| at.to_string())
}

/// Start the watcher: this binary again, as `atm _claim-watch`, detached (`detach::spawn_detached`; stdin, stdout and
/// stderr on the null device, so the caller's pipes close when atm exits). Returns its pid.
fn detach(args: &[String], cwd: &Path) -> Result<u32> {
    let own_binary = std::env::current_exe()
        .map_err(|e| Error::failed(format!("can't find atm's own binary: {e}")))?;
    let mut command = std::process::Command::new(own_binary);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let child = crate::commands::detach::spawn_detached(&mut command)
        .map_err(|e| Error::failed(format!("can't start the claim's watcher: {e}")))?;
    Ok(child.id())
}

fn hold(args: &HoldArgs, task_id: &TaskId, ctx: Context, folder: &mut WorkingFolder) -> Result<()> {
    if !(args.max_minutes > 0.0 && args.max_minutes <= HOLD_LIMIT_MINUTES) {
        return Err(Error::Invalid(format!(
            "--max must be more than 0 and at most {HOLD_LIMIT_MINUTES:.1} minutes"
        )));
    }
    if args.every.is_some_and(|e| e <= 0.0) {
        return Err(Error::Invalid("--every must be more than 0 seconds".into()));
    }
    if ctx.dry_run {
        println!(
            "[dry-run] would hold the claim on {} while this shell runs",
            args.task_id
        );
        return Ok(());
    }
    let actor = folder.actor(args.agent.as_deref());
    // Renewed now, refused before anything else when it isn't the actor's
    let renewed = renew_lease(folder.project_as(args.agent.as_deref())?, task_id, true)?;
    let interval = args
        .every
        .unwrap_or((renewed.minutes * 60.0 / 3.0).max(60.0));
    // The shell that ran atm: atm's parent (the launchers exec)
    let shell = crate::process::shell_pid();
    let now = Instant::real_now();
    let max = std::time::Duration::from_secs_f64(args.max_minutes * 60.0);
    // The watcher's --until, in seconds since 1970 with their fraction: its arguments are numbers
    #[allow(clippy::cast_precision_loss)] // reason: seconds since 1970 fit an f64 exactly
    let deadline = now.unix_seconds() as f64 + max.as_secs_f64();
    // Without the shell's start time the watcher can't tell it from a later process given its pid, and quits at once:
    // refused, not said to hold (ATM-679, audit C12). The lease renewed above stays, as any command's would
    let started = process_started(shell).ok_or_else(|| {
        Error::failed(format!(
            "can't read when this shell (pid {shell}) started, so the claim on {} can't be held while it runs: renew it with `atm claim heartbeat {}` during long commands instead",
            args.task_id, args.task_id
        ))
    })?;
    let watcher = detach(
        &[
            "_claim-watch".into(),
            args.task_id.clone(),
            "--shell".into(),
            shell.to_string(),
            "--started".into(),
            started.to_string(),
            "--until".into(),
            deadline.to_string(),
            "--every".into(),
            interval.to_string(),
            "--agent".into(),
            actor.to_string(),
        ],
        folder.path(),
    )?;
    let until = now + max;
    let held = HeldClaim {
        task: &args.task_id,
        claim: &renewed.claim,
        watcher: &watcher,
        watching: &shell,
        until,
    };
    if ctx.json {
        print_json(&held);
    } else {
        folder.say(&format!(
            "{}: holding the claim while this shell runs (pid {shell}), until {until} at most; lease now to {}",
            args.task_id,
            shown(renewed.claim.lease_expires_at())
        ));
    }
    Ok(())
}

/// `atm _claim-watch`: renew the claim every `--every` seconds while the shell lives (the same pid, started at the same
/// time), until `--until`; stop when a renewal is refused (the claim was released, finished or taken over).
///
/// The project is opened once (ATM-823): opening it runs git, several processes a renewal on Windows, where a loaded
/// machine took longer than an interval for them. A renewal that fails for another reason (the store locked or being
/// written by someone else, git slow to answer) is tried again at the next interval rather than ending the watch: the
/// shell's end and `--until` still end it. It waits on the runtime's clock (ATM-953).
pub fn watch(args: &WatchArgs, folder: &WorkingFolder) {
    // atm hold starts the watch with the task's stored ID: one that can't be one has no claim to hold
    let Ok(task_id) = TaskId::parse(&args.task_id) else {
        return;
    };
    let Ok(runtime) = folder.runtime() else {
        return;
    };
    let clock = runtime.clock();
    // `--until` is the wall clock's, as `claim hold` set it, whatever time the runtime's clock says (`ATM_NOW`); from
    // then on, counted down by each pause on the runtime's clock
    #[allow(clippy::cast_precision_loss)] // reason: seconds since 1970 fit an f64 exactly
    let wall = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(Instant::real_now().unix_seconds() as f64, |d| {
            d.as_secs_f64()
        });
    let mut left = args.until - wall;
    let mut project: Option<Project> = None;
    loop {
        if left <= 0.0 {
            return;
        }
        let span = args.every.min(left);
        clock.pause(std::time::Duration::from_secs_f64(span));
        left -= span;
        if left <= 0.0 || process_started(args.shell) != Some(args.started) {
            return;
        }
        if project.is_none() {
            project = folder
                .open(folder.path(), false)
                .ok()
                .map(|p| p.with_actor(Some(args.agent.as_str().into())));
        }
        let Some(open) = project.as_mut() else {
            continue; // not opened this time: tried again at the next interval
        };
        if !watch_goes_on(&renew_lease(open, &task_id, false)) {
            return; // released, finished or taken over: the claim lapses as usual
        }
    }
}

/// Whether a renewal's outcome lets the watch go on: renewed, or failed for a reason that may pass (the store, git);
/// not when it was refused (`Conflict`: no live claim, or another agent holds it).
fn watch_goes_on<T>(renewed: &Result<T>) -> bool {
    !matches!(renewed, Err(Error::Conflict(_)))
}

/// `atm claim hold --json`: the task, its claim renewed, the watcher holding it, the shell it watches, and until when
/// at most.
#[derive(Serialize)]
struct HeldClaim<'a, T, C, W, S> {
    task: &'a T,
    claim: &'a C,
    watcher: &'a W,
    watching: &'a S,
    until: atm_common::Instant,
}

#[cfg(test)]
mod tests;
