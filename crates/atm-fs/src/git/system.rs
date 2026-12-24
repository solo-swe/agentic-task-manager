//! The git installed on the machine: the adapter that starts it (on the coverage allowlist, ATM-947), run by the
//! integration tests on throwaway repositories. What atm asks it and makes of its answers is unit-tested on
//! `ScriptedGit`.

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
        // CREATE_NO_WINDOW: git is a console program, and Windows opens a window for one started by a program with no
        // console of its own (the dashboard's server, the app) unless told not to (ATM-990)
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let child = command.spawn().ok()?;
        super::child::answer(child, args, input, GIT_TIME_LIMIT)
    }
}
