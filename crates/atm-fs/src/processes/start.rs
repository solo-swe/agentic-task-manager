//! Starting a process that outlives atm (the claim's watcher, the dashboard server), detached from whatever ran atm,
//! so that its caller sees atm's output end when atm exits (T-480). On Unix: a process group of its own. On Windows:
//! no console and a process group of its own, and none of atm's standard handles inherited ([`super::windows`]).
//! Windows passes a child every inheritable handle of its parent, the caller's pipes among them, and a caller reading
//! atm's output would wait for the background process to end too.

use std::path::Path;
use std::process::{Command, Stdio};

use atm_common::{CommandLine, Error, Result};

/// `line` started in `folder`, detached, its output and errors appended to `log` (none: dropped): its pid
pub fn detached(line: &CommandLine, folder: &Path, log: Option<&Path>) -> Result<u32> {
    let failed = |e: &dyn std::fmt::Display| {
        Error::failed(format!("can't start {}: {e}", line.program.display()))
    };
    let output = |log: Option<&Path>| -> Result<Stdio> {
        let Some(log) = log else {
            return Ok(Stdio::null());
        };
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(log);
        file.map(Stdio::from)
            .map_err(|e| Error::failed(format!("{}: {e}", log.display())))
    };
    let mut command = Command::new(&line.program);
    command
        .args(&line.arguments)
        .current_dir(folder)
        .stdin(Stdio::null());
    command.stdout(output(log)?).stderr(output(log)?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        // DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP: no console of the caller's, and its Ctrl+C doesn't reach it
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            0x0000_0008 | 0x0000_0200,
        );
        let inherited = super::windows::stop_inheriting();
        let child = command.spawn();
        super::windows::restore(&inherited);
        return child.map(|c| c.id()).map_err(|e| failed(&e));
    }
    #[cfg(not(windows))]
    command.spawn().map(|c| c.id()).map_err(|e| failed(&e))
}
