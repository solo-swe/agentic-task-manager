//! The `atm` binary: the process around atm's command line ([`cli`]), its thread, arguments, current folder and
//! output's settings. What it does with them is `cli`'s, unit-tested; this is the adapter the CLI suite runs.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]
// The doc comments on the commands, their arguments and options are their help text, shown as written: the lint's
// backticks would show too (`in_progress`, `ATM_AGENT`)
#![allow(clippy::doc_markdown)]

#[macro_use]
mod macros;
mod cli;
mod commands;
mod option_file;
mod output;
mod standard_input;
mod terminal_question;

use std::ffi::OsString;
use std::process::ExitCode;

/// atm's own stack: 8 MiB, what Linux and macOS give a main thread. Windows gives one 1 MiB, which a debug build's
/// commands outgrew in 0.41.0 (every command overflowed it, in CI's Windows suite); the same everywhere.
const STACK: usize = 8 * 1024 * 1024;

/// atm's runtime, loaded once where the process starts (ATM-987): its configuration as the process's environment has
/// it, on the machine's clock, processes and git, opening the task stores atm has (ATM-1181). A configuration that
/// can't be read is the error of the commands that need the runtime; the rest (help, `atm version`, `atm docs`) run
/// without it.
fn real_runtime() -> atm_common::Result<atm_lib::AtmRuntime> {
    let environment = std::sync::Arc::new(atm_common::SystemEnvironment);
    atm_lib::AtmRuntime::load_in(environment, &atm_common::ConfigValues::default()).map(|runtime| {
        let git = atm_lib::ProjectRuntime::git(&runtime);
        let stores = atm_lib::register_known_stores(atm_lib::StoreRegistry::default(), git);
        runtime.with_stores(stores)
    })
}

/// The command line run in its folder: `--dir`'s, gone into (relative paths count from there), else the current one.
fn command_line() -> u8 {
    let runtime = real_runtime();
    // `COMPLETE=<shell> atm …`: the shell asks for completions (`atm completion <shell>` prints the line that does)
    clap_complete::CompleteEnv::with_factory(|| cli::completing_command(&runtime)).complete();
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let (dir, args) = cli::leading_dir(&args);
    let refused = dir.filter(|dir| std::env::set_current_dir(dir).is_err());
    let (cwd, cli) = match cli::working_folder(args, refused.as_deref(), std::env::current_dir())
        .and_then(|cwd| Ok((cwd, cli::parse(args)?)))
    {
        Ok(read) => read,
        Err(code) => return code,
    };
    output::init(cli.color, cli.json);
    cli::run(cli, args, &mut commands::WorkingFolder::new(&cwd, runtime))
}

fn main() -> ExitCode {
    let _command = atm_common::timings::phase("the whole command");
    let work = std::thread::Builder::new()
        .name("atm".into())
        .stack_size(STACK);
    // A panic was told on stderr by the hook, as before; it fails the command
    match work.spawn(command_line).map(std::thread::JoinHandle::join) {
        Ok(Ok(code)) => ExitCode::from(code),
        _ => ExitCode::FAILURE,
    }
}
