use std::path::Path;

use atm_common::{Error, Result};
pub(crate) use atm_fs::git::GitAnswer;

use crate::GitVcs;

pub(crate) fn failure(args: &[&str], answer: &GitAnswer) -> Error {
    let stderr = String::from_utf8_lossy(&answer.stderr);
    let message = if stderr.trim().is_empty() {
        String::from_utf8_lossy(&answer.stdout)
    } else {
        stderr
    };
    Error::failed(format!(
        "git {} failed: {}",
        subcommand(args),
        message.trim()
    ))
}

fn subcommand<'a>(args: &[&'a str]) -> &'a str {
    let mut given = args.iter().copied();
    while let Some(arg) = given.next() {
        if arg == "-c" || arg == "-C" {
            given.next();
        } else if !arg.starts_with('-') {
            return arg;
        }
    }
    ""
}

impl GitVcs {
    pub(crate) fn run(&self, args: &[&str]) -> Option<GitAnswer> {
        self.run_fed(args, None)
    }

    pub(crate) fn run_fed(&self, args: &[&str], input: Option<&[u8]>) -> Option<GitAnswer> {
        self.git.run(args, &self.root, &[], input)
    }

    pub(crate) fn ask(&self, args: &[&str]) -> Option<String> {
        let answer = self.run(args)?;
        answer
            .success()
            .then(|| String::from_utf8_lossy(&answer.stdout).trim().to_string())
    }

    pub(crate) fn ask_object(&self, args: &[&str]) -> Option<atm_common::ObjectId> {
        self.ask(args)
            .and_then(|answer| atm_common::ObjectId::parse(&answer).ok())
    }

    pub(crate) fn step(&self, args: &[&str], keep: bool) -> Result<String> {
        let answer = self
            .run(args)
            .ok_or_else(|| Error::failed("git isn't available"))?;
        if !answer.success() {
            return Err(failure(args, &answer));
        }
        let stdout = String::from_utf8_lossy(&answer.stdout).into_owned();
        Ok(if keep {
            stdout
        } else {
            stdout.trim().to_string()
        })
    }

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
            return Err(Error::failed(format!(
                "git {} failed: {}",
                subcommand(args),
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

    use crate::git::test_support::vcs;
    use atm_fs::git::scripted::ScriptedGit;

    #[test]
    fn a_failed_command_should_be_named_by_its_subcommand_past_its_options_and_their_values() {
        for (args, named) in [
            (&["-c", "core.quotepath=off", "blame", "x"][..], "blame"),
            (&["-C", "lib", "--no-pager", "log"][..], "log"),
            (&["--no-pager", "merge", "b"][..], "merge"),
            (&["-c", "a=b"][..], ""),
        ] {
            assert_eq!(super::subcommand(args), named, "{args:?}");
        }
    }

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
