//! A git that answers from a script, for the unit tests of what this crate asks git and makes of its answers: each
//! command's answer by its arguments, and every command asked recorded with its environment and input.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::{GitAnswer, GitCommands};
use crate::GitVcs;

/// A command git was asked: its arguments, the environment's names, and what it read on stdin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AskedCommand {
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<String>,
    pub(crate) input: Option<Vec<u8>>,
}

/// git answering each scripted command (by its arguments, or their start for a command named by the time, the first
/// that matches); a command not scripted fails as git not starting would, so a test sees what it didn't expect.
#[derive(Debug, Default)]
pub(crate) struct ScriptedGit {
    script: Vec<(Vec<String>, Match, GitAnswer)>,
    asked: Mutex<Vec<AskedCommand>>,
}

/// How a scripted command is matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Match {
    /// By all its arguments.
    Whole,
    /// By its first arguments.
    Start,
}

impl ScriptedGit {
    /// git with nothing scripted.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// The same, `args` answered with `stdout`, succeeding.
    #[must_use]
    pub(crate) fn answers(self, args: &[&str], stdout: &str) -> Self {
        self.answers_with(
            args,
            GitAnswer {
                code: Some(0),
                stdout: stdout.as_bytes().to_vec(),
                stderr: Vec::new(),
            },
        )
    }

    /// The same, `args` failing with exit code `code` and `stderr`.
    #[must_use]
    pub(crate) fn fails(self, args: &[&str], code: i32, stderr: &str) -> Self {
        self.answers_with(
            args,
            GitAnswer {
                code: Some(code),
                stdout: Vec::new(),
                stderr: stderr.as_bytes().to_vec(),
            },
        )
    }

    /// The same, `args` answered with `answer`.
    #[must_use]
    pub(crate) fn answers_with(mut self, args: &[&str], answer: GitAnswer) -> Self {
        self.script.push((
            args.iter().map(|a| (*a).to_string()).collect(),
            Match::Whole,
            answer,
        ));
        self
    }

    /// The same, any command starting with `args` answered with `stdout`, succeeding.
    #[must_use]
    pub(crate) fn answers_starting(mut self, args: &[&str], stdout: &str) -> Self {
        self.script.push((
            args.iter().map(|a| (*a).to_string()).collect(),
            Match::Start,
            GitAnswer {
                code: Some(0),
                stdout: stdout.as_bytes().to_vec(),
                stderr: Vec::new(),
            },
        ));
        self
    }

    /// Every command asked, in order.
    pub(crate) fn asked(&self) -> Vec<AskedCommand> {
        self.asked.lock().expect("not poisoned").clone()
    }

    /// The arguments of every command asked, in order.
    pub(crate) fn asked_args(&self) -> Vec<Vec<String>> {
        self.asked().into_iter().map(|c| c.args).collect()
    }
}

impl GitCommands for ScriptedGit {
    fn run(
        &self,
        args: &[&str],
        _cwd: &Path,
        env: &[(&str, &Path)],
        input: Option<&[u8]>,
    ) -> Option<GitAnswer> {
        let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        self.asked.lock().expect("not poisoned").push(AskedCommand {
            args: args.clone(),
            env: env.iter().map(|(name, _)| (*name).to_string()).collect(),
            input: input.map(<[u8]>::to_vec),
        });
        self.script
            .iter()
            .find(|(scripted, by, _)| match by {
                Match::Whole => *scripted == args,
                Match::Start => args.starts_with(scripted),
            })
            .map(|(_, _, answer)| answer.clone())
    }
}

/// The version control of a working copy at `/repo`, running `git`.
pub(crate) fn vcs(git: &Arc<ScriptedGit>) -> GitVcs {
    GitVcs::with_git(
        &PathBuf::from("/repo"),
        Arc::clone(git) as Arc<dyn GitCommands>,
    )
}
