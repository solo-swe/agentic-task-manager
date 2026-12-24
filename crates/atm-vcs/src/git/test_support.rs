use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;
use atm_fs::git::{Git, GitCommands};

use crate::GitVcs;

pub(crate) fn scripted(script: &Arc<ScriptedGit>) -> Git {
    Git::of(Arc::clone(script) as Arc<dyn GitCommands>)
}

pub(crate) fn vcs(git: &Arc<ScriptedGit>) -> GitVcs {
    GitVcs::with_git(&atm_common::test_path::absolute("repo"), scripted(git))
}
