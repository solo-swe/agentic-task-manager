//! The remote: the base branch, the origin's address, a file as the remote has it; and who the working copy commits as.

use atm_common::{BranchName, Person};

use crate::GitVcs;

impl GitVcs {
    /// The remote's default branch (`origin/HEAD`), else `main`.
    #[must_use]
    pub fn default_base(&self) -> BranchName {
        self.ask(&["symbolic-ref", "--short", "refs/remotes/origin/HEAD"])
            .and_then(|r| {
                r.split_once('/')
                    .and_then(|(_, branch)| BranchName::parse(branch).ok())
            })
            .unwrap_or_else(BranchName::main)
    }

    /// A file as it is on `origin/<branch>` (the remote-tracking branch, as last fetched), if git has it there: for
    /// task keys becoming final (ADR-007 §3), read from git, never from what an agent says. Only on a branch atm's
    /// narrower rule takes ([`atm_common::ids::valid_branch`]), as git is run with it.
    #[must_use]
    pub fn file_on_remote_branch(&self, branch: &BranchName, relative: &str) -> Option<String> {
        if !atm_common::ids::valid_branch(branch.as_str()) || relative.starts_with('-') {
            return None;
        }
        let output = self.run(&["show", &format!("origin/{branch}:{relative}")])?;
        output
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// Fetch the origin's `branch` into its remote-tracking branch ([`crate::Rev::remote_branch`]), and nothing else:
    /// no tags, no merge, the working copy untouched (ATM-1159: a watch looking upstream). git never asks for a
    /// password here: a remote that wants one fails the fetch.
    ///
    /// # Errors
    /// A branch atm's rule refuses, git missing, or git's own failure (no origin, no network, refused).
    pub fn fetch_branch(&self, branch: &BranchName) -> atm_common::Result<()> {
        if !atm_common::ids::valid_branch(branch.as_str()) {
            return Err(atm_common::Error::Invalid(format!(
                "{branch}: not a branch atm fetches"
            )));
        }
        let refspec = format!("+refs/heads/{branch}:refs/remotes/origin/{branch}");
        let args = ["fetch", "--quiet", "--no-tags", "origin", &refspec];
        let answer = self
            .git
            .run(
                &args,
                &self.root,
                &[("GIT_TERMINAL_PROMPT", std::path::Path::new("0"))],
                None,
            )
            .ok_or_else(|| atm_common::Error::failed("git isn't available"))?;
        if answer.success() {
            Ok(())
        } else {
            Err(crate::git::failure(&args, &answer))
        }
    }

    /// The origin remote's address, as git has it.
    #[must_use]
    pub fn remote_url(&self) -> Option<String> {
        self.ask(&["remote", "get-url", "origin"])
    }

    /// The person the working copy commits as (`user.name`, with `user.email` when set): none without a name, and none
    /// outside a repository, where git would answer with the machine's own settings and there is no working copy to
    /// commit from (ATM-900).
    #[must_use]
    pub fn user(&self) -> Option<Person> {
        if !self.in_repository() {
            return None;
        }
        let name = self.ask(&["config", "user.name"])?;
        Person::of(&name, self.ask(&["config", "user.email"]).as_deref())
    }
}

#[cfg(test)]
mod tests;
