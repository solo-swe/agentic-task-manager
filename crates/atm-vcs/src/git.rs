//! Running git: the one place this crate starts it (I24), behind [`GitCommands`], the git a working copy runs.

use std::path::Path;

use atm_common::{Error, Result};

use crate::GitVcs;

/// What a git command answered: its exit code (none when a signal ended it) and what it printed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct GitAnswer {
    pub(crate) code: Option<i32>,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

impl GitAnswer {
    /// Whether git succeeded.
    pub(crate) fn success(&self) -> bool {
        self.code == Some(0)
    }
}

/// The git a working copy runs: one command, in its folder, with the environment it runs in and what it reads on
/// stdin (paths for `--stdin`, never as arguments; a patch to apply); none when git can't be started or fed.
pub(crate) trait GitCommands: std::fmt::Debug + Send + Sync {
    fn run(
        &self,
        args: &[&str],
        cwd: &Path,
        env: &[(&str, &Path)],
        input: Option<&[u8]>,
    ) -> Option<GitAnswer>;
}

mod system;
pub(crate) use system::SystemGit;

impl GitVcs {
    /// Run git in the working copy; none when it can't be started.
    pub(crate) fn run(&self, args: &[&str]) -> Option<GitAnswer> {
        self.run_fed(args, None)
    }

    /// Run git in the working copy with `input` on its stdin when given; none when it can't be started or fed.
    pub(crate) fn run_fed(&self, args: &[&str], input: Option<&[u8]>) -> Option<GitAnswer> {
        self.git.run(args, &self.root, &[], input)
    }

    /// A question for git: its output, trimmed, or none when it fails.
    pub(crate) fn ask(&self, args: &[&str]) -> Option<String> {
        let answer = self.run(args)?;
        answer
            .success()
            .then(|| String::from_utf8_lossy(&answer.stdout).trim().to_string())
    }

    /// The object git answers with when asked (`ask`): none when it fails, or answers with no object's full ID.
    pub(crate) fn ask_object(&self, args: &[&str]) -> Option<atm_common::ObjectId> {
        self.ask(args)
            .and_then(|answer| atm_common::ObjectId::parse(&answer).ok())
    }

    /// A step that must work: git's output (trimmed, unless `keep` is true), or an error with git's own message.
    pub(crate) fn step(&self, args: &[&str], keep: bool) -> Result<String> {
        let answer = self
            .run(args)
            .ok_or_else(|| Error::failed("git isn't available"))?;
        let stdout = String::from_utf8_lossy(&answer.stdout).into_owned();
        if !answer.success() {
            let stderr = String::from_utf8_lossy(&answer.stderr).into_owned();
            let message = if stderr.trim().is_empty() {
                stdout
            } else {
                stderr
            };
            let command = args
                .iter()
                .find(|a| !a.starts_with('-'))
                .copied()
                .unwrap_or_default();
            return Err(Error::failed(format!(
                "git {command} failed: {}",
                message.trim()
            )));
        }
        Ok(if keep {
            stdout
        } else {
            stdout.trim().to_string()
        })
    }

    /// Run git with `env` set and `stdin` fed; its output (untrimmed), or git's message as the error.
    pub(crate) fn git_with(
        &self,
        args: &[&str],
        env: &[(&str, &Path)],
        stdin: Option<&[u8]>,
    ) -> Result<String> {
        let answer = self
            .git
            .run(args, &self.root, env, stdin)
            .ok_or_else(|| Error::failed(format!("git isn't available: git {}", args.join(" "))))?;
        if !answer.success() {
            let command = args
                .iter()
                .find(|a| !a.starts_with('-') && **a != "core.quotepath=off");
            return Err(Error::failed(format!(
                "git {} failed: {}",
                command.copied().unwrap_or_default(),
                String::from_utf8_lossy(&answer.stderr).trim()
            )));
        }
        Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
    }
}

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::git::test_support::{ScriptedGit, vcs};

    /// A step's error is git's message: what it printed on stderr, else on stdout (some commands report there), named
    /// by its command; and none when git can't be started
    #[test]
    fn a_failed_steps_error_is_gits_message_from_stderr_else_stdout() {
        let git = Arc::new(
            ScriptedGit::new()
                .fails(&["--no-pager", "merge", "b"], 1, "conflict\n")
                .answers_with(
                    &["apply", "p"],
                    super::GitAnswer {
                        code: Some(1),
                        stdout: b"patch failed\n".to_vec(),
                        stderr: b"  \n".to_vec(),
                    },
                )
                .answers(&["log"], " kept \n"),
        );
        let vcs = vcs(&git);
        assert_eq!(
            vcs.step(&["--no-pager", "merge", "b"], false)
                .unwrap_err()
                .to_string(),
            "git merge failed: conflict"
        );
        assert_eq!(
            vcs.step(&["apply", "p"], false).unwrap_err().to_string(),
            "git apply failed: patch failed"
        );
        assert_eq!(vcs.step(&["log"], true).unwrap(), " kept \n");
        assert_eq!(vcs.step(&["log"], false).unwrap(), "kept");
        assert_eq!(
            vcs.step(&["status"], false).unwrap_err().to_string(),
            "git isn't available"
        );
    }
}
