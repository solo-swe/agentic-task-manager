use std::path::Path;
use std::process::{Command, Stdio};

use atm_common::{CommandLine, Error, PathText, Result};

/// `line` started in `folder`, detached, its output and errors appended to `log` (none: dropped): its pid
pub fn detached(line: &CommandLine, folder: &Path, log: Option<&Path>) -> Result<u32> {
    let failed = |e: &dyn std::fmt::Display| {
        Error::failed(format!("can't start {}: {e}", line.program.shown()))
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
            .map_err(|e| Error::failed(format!("{}: {e}", log.shown())))
    };
    let mut command = Command::new(&line.program);
    command
        .args(&line.arguments)
        .envs(
            line.environment
                .iter()
                .map(|variable| (&variable.name, &variable.value)),
        )
        .current_dir(folder)
        .stdin(Stdio::null());
    command.stdout(output(log)?).stderr(output(log)?);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    #[cfg(windows)]
    {
        std::os::windows::process::CommandExt::creation_flags(
            &mut command,
            0x0000_0008 | 0x0000_0200,
        );
    }
    #[cfg(windows)]
    let inherited = super::windows::stop_inheriting();
    let child = command.spawn();
    #[cfg(windows)]
    super::windows::restore(&inherited);
    child.map(|c| c.id()).map_err(|e| failed(&e))
}
