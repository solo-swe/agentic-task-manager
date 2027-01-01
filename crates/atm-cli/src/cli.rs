use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use atm_common::Error;
use atm_common::json_text::to_json;
use atm_common::timings::phase;
use clap::error::ErrorKind;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};

use crate::commands::{
    self, Context,
    agents::AgentsCommand,
    claim::{ClaimCommand, WatchArgs},
    code::CodeCommand,
    component::ComponentCommand,
    db::DbCommand,
    inbox::InboxCommand,
    label::LabelCommand,
    loop_::LoopCommand,
    machine::MachineCommand,
    project::ProjectCommand,
    release::ReleaseCommand,
    review::ReviewCommand,
    sprint::SprintCommand,
    task::TaskGroup,
    vcs::VcsCommand,
    workspace::WorkspaceCommand,
};
use crate::output;

/// atm, the Agentic Task Manager's command line: its commands, by group. `atm <command> --help` describes one.
///
/// Every command takes --json (-j) and --dry-run (-n), anywhere on the line. atm --dir PATH <command> runs as if
/// started in PATH.
#[derive(Debug, Parser)]
#[command(
    name = "atm",
    disable_version_flag = true,
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Print result as JSON
    #[arg(short = 'j', long = "json", global = true)]
    pub json: bool,

    #[arg(short = 'n', long = "dry-run", global = true)]
    dry_run: bool,

    /// When to style the output: auto (on a terminal, without NO_COLOR), always or never
    #[arg(
        long = "color",
        global = true,
        value_enum,
        default_value_t,
        value_name = "WHEN",
        hide_possible_values = true,
        hide_default_value = true
    )]
    pub color: output::ColorMode,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
#[allow(
    clippy::large_enum_variant,
    reason = "the command line is parsed once per process, so its size doesn't matter"
)]
enum Command {
    Task(TaskGroup),
    #[command(subcommand)]
    Loop(LoopCommand),
    #[command(subcommand)]
    Claim(ClaimCommand),
    #[command(subcommand)]
    Review(ReviewCommand),
    #[command(subcommand)]
    Vcs(VcsCommand),
    #[command(subcommand)]
    Code(CodeCommand),
    #[command(subcommand)]
    Release(ReleaseCommand),
    #[command(subcommand)]
    Component(ComponentCommand),
    #[command(subcommand)]
    Label(LabelCommand),
    #[command(subcommand)]
    Inbox(InboxCommand),
    Status,
    #[command(subcommand)]
    Project(ProjectCommand),
    #[command(subcommand)]
    Sprint(SprintCommand),
    #[command(subcommand)]
    Workspace(WorkspaceCommand),
    #[command(subcommand)]
    Machine(MachineCommand),
    #[command(subcommand)]
    Db(DbCommand),
    Sync,
    Doctor {
        #[arg(long)]
        files: bool,
    },
    Service {
        #[arg(default_value = "start", value_parser = ["start", "stop", "status", "install", "uninstall"])]
        action: String,
        #[arg(long)]
        open: bool,
        #[arg(long)]
        all: bool,
        #[arg(long, default_value_t = atm_common::dashboard::DEFAULT_PORT)]
        port: u16,
        #[arg(long)]
        dir: Option<String>,
        #[arg(long)]
        refresh: bool,
    },
    #[command(name = "_serve", hide = true)]
    Serve {
        home: PathBuf,
        port: u16,
    },
    Completion {
        #[arg(value_enum)]
        shell: commands::completion::Shell,
    },
    #[command(subcommand)]
    Agents(AgentsCommand),
    Help,
    Docs {
        topic: Option<String>,
    },
    Version,
    #[command(name = "_lock-test", hide = true)]
    LockTest {
        #[arg(default_value_t = 0.0)]
        seconds: f64,
    },
    #[command(name = "_claim-watch", hide = true)]
    ClaimWatch(WatchArgs),
}

impl Command {
    fn agent_is_a_filter(&self) -> bool {
        matches!(self, Command::Task(group) if group.is_list())
    }

    fn renews_claims(&self) -> bool {
        self.refreshes_server() && !matches!(self, Command::Claim(ClaimCommand::Heartbeat { .. }))
    }

    fn reminds_to_watch(&self) -> bool {
        self.renews_claims() && !matches!(self, Command::Review(ReviewCommand::Listen(_)))
    }

    fn refreshes_server(&self) -> bool {
        !matches!(
            self,
            Command::Docs { .. }
                | Command::Version
                | Command::Help
                | Command::Completion { .. }
                | Command::LockTest { .. }
                | Command::ClaimWatch(_)
                | Command::Service { .. }
                | Command::Serve { .. }
                | Command::Db(DbCommand::MergeDriver { .. })
        )
    }
}

fn renew_own_claims(folder: &mut commands::WorkingFolder) {
    if let Ok(project) = folder.project_as(None) {
        let _ = atm_lib::claims::renew_due_claims(project);
    }
}

#[derive(serde::Serialize)]
struct ErrorAnswer<'a> {
    error: &'a str,
    code: u8,
}

fn report(message: &str, code: u8, as_json: bool) {
    if as_json {
        output::err(
            &(to_json(&ErrorAnswer {
                error: message,
                code,
            }) + "\n"),
        );
    } else {
        eprintln!("atm: {message}");
    }
}

/// `atm --dir PATH <command> …` (or `--dir=PATH`, T-351): the folder to run in, and the rest. Only before the
/// command: `atm service --dir PATH` keeps its own meaning.
pub fn leading_dir(args: &[OsString]) -> (Option<OsString>, &[OsString]) {
    match args.first() {
        Some(first) if first == "--dir" => (
            Some(args.get(1).cloned().unwrap_or_default()),
            args.get(2..).unwrap_or(&[]),
        ),
        Some(first) if first.to_string_lossy().starts_with("--dir=") => (
            Some(OsString::from(&first.to_string_lossy()["--dir=".len()..])),
            &args[1..],
        ),
        _ => (None, args),
    }
}

fn wants_json(args: &[OsString]) -> bool {
    args.iter()
        .take_while(|a| *a != "--")
        .any(|a| a == "--json" || a == "-j")
}

fn parse_error(e: &clap::Error, as_json: bool) -> u8 {
    match e.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => {
            let _ = e.print();
            return 0;
        }
        ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
            print!("{}", e.render());
            return 0;
        }
        _ => {}
    }
    let rendered = e.render().to_string();
    let text = rendered.strip_prefix("error: ").unwrap_or(&rendered);
    if as_json {
        let first = text.split("\n\n").next().unwrap_or_default();
        let message: Vec<&str> = first
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        report(&message.join(" "), 2, true);
    } else {
        eprint!("atm: {text}");
    }
    2
}

/// The command tree, as clap parses it: the derived tree, with no `help` subcommand in any group (`atm help` is atm's
/// own).
pub fn cli_command() -> clap::Command {
    commands::completion::settle(Cli::command(), "", None)
}

/// The command tree as shell completion reads it: [`cli_command`]'s, with atm's values completed from `source` (task
/// IDs, sprints, statuses, …).
pub fn completing_command(source: &commands::completion::CompletionSource) -> clap::Command {
    commands::completion::settle(Cli::command(), "", Some(source))
}

/// The folder atm runs in: the current one, `--dir`'s when it gave one (`refused_dir` when it isn't a folder atm could
/// go into), on Windows in its real, long form (no 8.3 short names), as the project's root is (atm-common's
/// `pathtext::real`). Else the exit code, the refusal reported.
///
/// # Errors
/// 2 for `--dir` refused, 1 when the current folder can't be read.
pub fn working_folder(
    args: &[OsString],
    refused_dir: Option<&OsStr>,
    current: std::io::Result<PathBuf>,
) -> Result<PathBuf, u8> {
    let as_json = wants_json(args);
    if let Some(target) = refused_dir {
        let message = format!(
            "--dir: no folder '{}'",
            atm_common::PathText::shown(Path::new(target))
        );
        report(&message, 2, as_json);
        return Err(2);
    }
    current
        .map(|cwd| atm_common::pathtext::real(&cwd))
        .map_err(|e| {
            report(&format!("can't read the current folder: {e}"), 1, as_json);
            1
        })
}

/// The command line `args` as clap reads it, else the exit code, what clap found wrong reported ([`parse_error`]).
///
/// # Errors
/// 0 for help asked for, 2 for a line atm can't read.
pub fn parse(args: &[OsString]) -> Result<Cli, u8> {
    cli_command()
        .try_get_matches_from(std::iter::once(OsString::from("atm")).chain(args.iter().cloned()))
        .and_then(|matches| Cli::from_arg_matches(&matches))
        .map_err(|e| parse_error(&e, wants_json(args)))
}

/// Run `cli`, read from `args`, in `folder`: its exit code. Around the command, never in its way: an outdated dashboard
/// server brought along, an agent's session refused when it acts as a person, the caller's due claims renewed, an
/// agent reminded to watch its reviews. The project's data goes to its remote through `atm service` and `atm sync`,
/// never at a command's end: an agent runs many commands in a row.
pub fn run(cli: Cli, args: &[OsString], folder: &mut commands::WorkingFolder) -> u8 {
    let as_json = wants_json(args);
    let ctx = Context {
        json: cli.json,
        dry_run: cli.dry_run,
    };
    if cli.command.refreshes_server()
        && let Ok(runtime) = folder.runtime()
    {
        let _ = commands::maintenance::DashboardService::of(runtime).refresh();
    }
    let other = as_someone_else(args) && !cli.command.agent_is_a_filter();
    let named = agent_arg(args).filter(|_| !cli.command.agent_is_a_filter());
    if let Ok(runtime) = folder.runtime()
        && let Err(error) = atm_lib::actor::check_named(runtime, named.as_deref(), folder.path())
    {
        report(&error.to_string(), error.code(), as_json);
        return error.code();
    }
    if cli.command.renews_claims() && !other {
        let _t = phase("cli: own claims renewed");
        renew_own_claims(folder);
    }
    let reminds = cli.command.reminds_to_watch() && !other;
    let running = phase("cli: the command");
    let mut switch_said = false;
    let code = match dispatch(cli.command, ctx, folder) {
        Ok(code) => code,
        Err(error) => {
            let message = match switch_without_data(folder) {
                Some(line) => {
                    switch_said = true;
                    line
                }
                None => folder.labeled(&error.to_string()),
            };
            report(&message, error.code(), as_json);
            error.code()
        }
    };
    drop(running);
    if reminds {
        let _t = phase("cli: reminded to watch reviews");
        remind_to_watch(folder, switch_said);
    }
    code
}

fn switch_without_data(folder: &mut commands::WorkingFolder) -> Option<String> {
    let project = folder.project().ok()?;
    let switch = project.store_switch()?;
    (!project.store().exists()).then(|| switch.line().to_owned())
}

fn remind_to_watch(folder: &mut commands::WorkingFolder, switch_said: bool) {
    let found = folder
        .actor(None)
        .and_then(|me| folder.project().map(|project| (me, project)));
    let Ok((me, project)) = found else {
        return;
    };
    for line in atm_lib::review_listen::reminder(project, &me) {
        esay!(project, "atm: {line}");
    }
    if let Some(line) = atm_lib::review_listen::unread_line(project, &me) {
        esay!(project, "atm: {line}");
    }
    if let Some(switch) = project
        .store_switch()
        .filter(|_| me.is_agent() && !switch_said)
    {
        esay!(project, "atm: {}", switch.line());
    }
    if let Some(line) = project.clock_ahead_line() {
        esay!(project, "atm: {line}");
    }
}

fn as_someone_else(args: &[OsString]) -> bool {
    agent_arg(args).is_some()
}

fn agent_arg(args: &[OsString]) -> Option<String> {
    let args: Vec<String> = args
        .iter()
        .take_while(|a| *a != "--")
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    args.iter().enumerate().find_map(|(i, a)| {
        if a == "--agent" {
            Some(args.get(i + 1).cloned().unwrap_or_default())
        } else {
            a.strip_prefix("--agent=").map(String::from)
        }
    })
}

fn dispatch(
    command: Command,
    ctx: Context,
    folder: &mut commands::WorkingFolder,
) -> Result<u8, Error> {
    match command {
        Command::Task(group) => group.run(ctx, folder).map(|()| 0),
        Command::Status => commands::project::glance(ctx, folder).map(|()| 0),
        Command::Project(command) => commands::project::run(command, ctx, folder).map(|()| 0),
        Command::Sprint(command) => commands::sprint::run(command, ctx, folder).map(|()| 0),
        Command::Workspace(command) => commands::workspace::run(command, ctx, folder).map(|()| 0),
        Command::Machine(command) => {
            commands::machine::run(command, ctx, folder, &mut crate::terminal_question::ask)
                .map(|()| 0)
        }
        Command::Release(command) => commands::release::run(command, ctx, folder).map(|()| 0),
        Command::Component(command) => commands::component::run(command, ctx, folder).map(|()| 0),
        Command::Label(command) => commands::label::run(command, ctx, folder).map(|()| 0),
        Command::Inbox(command) => commands::inbox::run(command, ctx, folder).map(|()| 0),
        Command::Loop(command) => commands::loop_::run(command, ctx, folder),
        Command::Claim(command) => commands::claim::run(command, ctx, folder).map(|()| 0),
        Command::Review(command) => commands::review::run(command, ctx, folder),
        Command::Vcs(command) => commands::vcs::run(command, ctx, folder).map(|()| 0),
        Command::Code(command) => commands::code::run(command, ctx, folder).map(|()| 0),
        Command::Db(command) => commands::db::run(command, ctx, folder),
        Command::Sync => commands::db::sync(ctx, folder).map(|()| 0),
        Command::Doctor { files } => commands::maintenance::doctor(files, ctx, folder),
        Command::Service {
            action,
            open,
            all,
            port,
            dir,
            refresh,
        } => {
            let args = commands::maintenance::ServiceArgs {
                action,
                open,
                all,
                port,
                dir,
                refresh,
            };
            commands::maintenance::service(&args, ctx, folder).map(|()| 0)
        }
        Command::Serve { home, port } => Ok(commands::maintenance::serve(&home, port, folder)),
        Command::Agents(command) => commands::agents::run(command, ctx, folder),
        Command::Help => {
            print!("{}", cli_command().render_long_help());
            Ok(0)
        }
        Command::Completion { shell } => {
            println!("{}", shell.activation());
            Ok(0)
        }
        Command::Docs { topic } => commands::meta::docs(topic.as_deref(), ctx).map(|()| 0),
        Command::Version => {
            commands::meta::version(ctx);
            Ok(0)
        }
        Command::LockTest { seconds } => folder
            .project()
            .and_then(|p| commands::db::maintenance(p))
            .and_then(|m| m.hold_lock_for_test(seconds))
            .map(|()| 0),
        Command::ClaimWatch(args) => {
            commands::claim::watch(&args, folder);
            Ok(0)
        }
    }
}

#[cfg(test)]
mod tests;
