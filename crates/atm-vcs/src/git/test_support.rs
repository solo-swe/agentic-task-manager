//! The version control of a working copy whose git answers from a script (atm-fs's `ScriptedGit`), for the unit tests
//! of what this crate asks git and makes of its answers.

use std::path::PathBuf;
use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::GitVcs;

/// The git that runs `script`.
pub(crate) fn scripted(script: &Arc<ScriptedGit>) -> Git {
    Git::of(Arc::clone(script) as Arc<dyn GitCommands>)
}

/// A working copy's folder that is absolute on every platform (`/repo` isn't on Windows, where a name made absolute
/// falls outside it) and that nothing makes: its files are what the script says.
pub(crate) fn nowhere() -> PathBuf {
    std::env::temp_dir().join("atm-vcs-no-such-working-copy")
}

/// The version control of a working copy [`nowhere`], running `git`.
pub(crate) fn vcs(git: &Arc<ScriptedGit>) -> GitVcs {
    GitVcs::with_git(&nowhere(), scripted(git))
}
