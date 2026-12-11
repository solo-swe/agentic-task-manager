//! The remote: the base branch, the origin's address, a file as the remote has it.

use atm_common::BranchName;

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

    /// The origin remote's address, as git has it.
    #[must_use]
    pub fn remote_url(&self) -> Option<String> {
        self.ask(&["remote", "get-url", "origin"])
    }
}

#[cfg(test)]
mod tests;
