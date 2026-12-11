//! The version control of a working copy whose git answers from a script (atm-fs's `ScriptedGit`), for the unit tests
//! of what this crate asks git and makes of its answers.

use std::path::Path;
use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::GitVcs;

/// The git that runs `script`.
pub(crate) fn scripted(script: &Arc<ScriptedGit>) -> Git {
    Git::of(Arc::clone(script) as Arc<dyn GitCommands>)
}

/// The version control of a working copy at `/repo`, running `git`.
pub(crate) fn vcs(git: &Arc<ScriptedGit>) -> GitVcs {
    GitVcs::with_git(Path::new("/repo"), scripted(git))
}
