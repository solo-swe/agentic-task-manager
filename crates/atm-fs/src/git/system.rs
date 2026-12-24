use std::path::Path;
use std::process::{Command, Stdio};

use super::{GIT_TIME_LIMIT, GitAnswer, GitCommands};

/// The git program installed on the machine.
#[derive(Debug)]
pub struct SystemGit;

impl GitCommands for SystemGit {
    fn run(
        &self,
        args: &[&str],
        cwd: &Path,
        env: &[(&str, &Path)],
        input: Option<&[u8]>,
    ) -> Option<GitAnswer> {
        let mut command = Command::new("git");
        command
            .args(args)
            .current_dir(cwd)
            .envs(env.iter().copied())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(input.map_or_else(Stdio::null, |_| Stdio::piped()));
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let child = command.spawn().ok()?;
        super::child::answer(child, args, input, GIT_TIME_LIMIT)
    }
}
