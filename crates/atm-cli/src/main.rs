//! The `atm` binary: the process around atm's command line ([`cli`]), its thread, arguments, current folder and
//! output's settings. What it does with them is `cli`'s, unit-tested; this is the adapter the CLI suite runs.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]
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

const STACK: usize = 8 * 1024 * 1024;
const CHECKOUT: Option<&str> = atm_common::checkout_label(option_env!("ATM_BUILD"));

fn real_runtime() -> atm_common::Result<atm_lib::AtmRuntime> {
    let environment = std::sync::Arc::new(atm_common::SystemEnvironment);
    atm_lib::AtmRuntime::load_in(environment, &atm_common::ConfigValues::default()).map(|runtime| {
        let git = atm_lib::ProjectRuntime::git(&runtime);
        let stores = atm_lib::register_known_stores(atm_lib::StoreRegistry::default(), git);
        runtime.with_stores(stores)
    })
}

fn command_line() -> u8 {
    let runtime = real_runtime();
    let source = commands::completion::CompletionSource {
        runtime: runtime.clone(),
        folder: std::env::current_dir().ok(),
    };
    clap_complete::CompleteEnv::with_factory(|| cli::completing_command(&source)).complete();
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
    let mut folder = commands::WorkingFolder::new(&cwd, runtime);
    let code = cli::run(cli, args, &mut folder);
    let _t = atm_common::timings::phase("cli: the project put away");
    drop(folder);
    code
}

fn main() -> ExitCode {
    let _command = atm_common::timings::phase("the whole command");
    let work = std::thread::Builder::new()
        .name("atm".into())
        .stack_size(STACK);
    match work.spawn(command_line).map(std::thread::JoinHandle::join) {
        Ok(Ok(code)) => ExitCode::from(code),
        _ => ExitCode::FAILURE,
    }
}
