//! A git that answers from a script, for the unit tests of what atm asks git and makes of its answers (its
//! `scripted-git` feature, in a dev-dependency only): each command's answer by its arguments, and every command asked
//! recorded with its folder, environment and input.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::{GitAnswer, GitCommands};

/// A command git was asked: its arguments, the folder it ran in, the environment's names, and what it read on stdin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedCommand {
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<String>,
    pub input: Option<Vec<u8>>,
}

/// git answering each scripted command (by its arguments, or their start for a command named by the time, the first
/// that matches); a command not scripted fails as git not starting would, so a test sees what it didn't expect.
#[derive(Debug, Default)]
pub struct ScriptedGit {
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
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, `args` answered with `stdout`, succeeding.
    #[must_use]
    pub fn answers(self, args: &[&str], stdout: &str) -> Self {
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
    pub fn fails(self, args: &[&str], code: i32, stderr: &str) -> Self {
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
    pub fn answers_with(mut self, args: &[&str], answer: GitAnswer) -> Self {
        self.script.push((
            args.iter().map(|a| (*a).to_string()).collect(),
            Match::Whole,
            answer,
        ));
        self
    }

    /// The same, any command starting with `args` answered with `stdout`, succeeding.
    #[must_use]
    pub fn answers_starting(mut self, args: &[&str], stdout: &str) -> Self {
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
    ///
    /// # Panics
    /// When a test panicked while git was being asked.
    #[must_use]
    pub fn asked(&self) -> Vec<AskedCommand> {
        self.asked.lock().expect("not poisoned").clone()
    }

    /// The arguments of every command asked, in order.
    #[must_use]
    pub fn asked_args(&self) -> Vec<Vec<String>> {
        self.asked().into_iter().map(|c| c.args).collect()
    }
}

impl GitCommands for ScriptedGit {
    fn run(
        &self,
        args: &[&str],
        cwd: &Path,
        env: &[(&str, &Path)],
        input: Option<&[u8]>,
    ) -> Option<GitAnswer> {
        let args: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
        self.asked.lock().expect("not poisoned").push(AskedCommand {
            args: args.clone(),
            cwd: cwd.to_path_buf(),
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
