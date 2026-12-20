//! The rewrite hook (ADR-018 §4.6): git's `post-rewrite`, installed by `atm db init` and `atm vcs hooks install
//! rewrite`, runs `atm vcs rewritten <amend|rebase>` with the commit pairs git gives it, so review comments follow an
//! amend or a rebase. It only records: whatever it does, git has finished rewriting.
//!
//! It goes in the folder git runs hooks from (`core.hooksPath`, else the clone's hooks folder). A hook already there
//! is kept, renamed [`PREVIOUS_HOOK`], and run first with the same input. Where the hooks folder is committed (a
//! project's `.githooks/`), the hook is written there for the project to commit or not, and runs the `atm` on the
//! `PATH`: a path to one machine's atm would be wrong on every other.

use std::path::{Path, PathBuf};

use atm_common::{Error, PathText, Result};

use super::paths::Paths;
use super::setup::{in_git, is_tracked};

/// The hook git runs after a commit is amended or a branch rebased.
pub const HOOK: &str = "post-rewrite";
/// Where a hook that was there before atm's is kept, run first by atm's.
pub const PREVIOUS_HOOK: &str = "post-rewrite.before-atm";
/// The line that marks a hook as atm's.
const MARKER: &str = "# atm-rewrite-hook";

/// The hooks folder and what atm's hook is in it now.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RewriteHook {
    #[serde(serialize_with = "path_text")]
    pub folder: PathBuf,
    /// The folder is in the repository (`core.hooksPath` naming a tracked folder): the hook is the project's to commit.
    pub committed: bool,
    pub state: HookState,
}

/// The folder as text, as atm shows paths, whatever its bytes.
fn path_text<S: serde::Serializer>(path: &Path, to: S) -> std::result::Result<S::Ok, S::Error> {
    to.serialize_str(&path.shown())
}

/// What is in the hooks folder's `post-rewrite`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HookState {
    /// No hook: atm's goes in.
    Missing,
    /// atm's, as this atm writes it.
    Current,
    /// atm's, written by another atm (another path, an older text): rewritten.
    Outdated,
    /// Another hook: kept as [`PREVIOUS_HOOK`], run first by atm's.
    Other,
    /// Another hook, with one kept as [`PREVIOUS_HOOK`] already: atm leaves both alone.
    OtherWithPrevious,
}

/// The command the hook runs atm by: this atm, quoted for the shell, in the clone's own hooks folder; the `atm` on the
/// `PATH` in a committed one.
fn atm_command(committed: bool) -> String {
    if committed {
        return "atm".to_owned();
    }
    let exe = std::env::current_exe().map_or_else(|_| "atm".into(), |p| p.shown());
    format!("'{}'", exe.replace('\'', "'\\''"))
}

/// atm's hook's text: the input saved, the previous hook run with it, then atm, whose failure is nobody's.
#[must_use]
pub fn hook_text(committed: bool) -> String {
    let atm = atm_command(committed);
    let guard = if committed {
        "command -v atm >/dev/null 2>&1 || exit 0\n"
    } else {
        ""
    };
    format!(
        "#!/bin/sh\n\
         {MARKER}: installed by atm (atm vcs hooks install rewrite). After an amend or a rebase it records which\n\
         # commits became which, so review comments follow them. It changes nothing in the repository.\n\
         input=$(cat)\n\
         hooks=$(dirname \"$0\")\n\
         if [ -x \"$hooks/{PREVIOUS_HOOK}\" ]; then\n\
         \x20   printf '%s\\n' \"$input\" | \"$hooks/{PREVIOUS_HOOK}\" \"$@\"\n\
         fi\n\
         {guard}\
         printf '%s\\n' \"$input\" | {atm} vcs rewritten \"$1\" >/dev/null || true\n"
    )
}

/// Where git runs the project's hooks from, and what atm's hook is there now; none outside git.
#[must_use]
pub fn rewrite_hook(paths: &Paths) -> Option<RewriteHook> {
    if !in_git(paths) {
        return None;
    }
    let answer = paths
        .git
        .ask(&["rev-parse", "--git-path", "hooks"], &paths.root)?;
    let folder = paths.root.join(answer.trim());
    let committed = folder.starts_with(&paths.root)
        && !folder.starts_with(paths.root.join(".git"))
        && is_tracked(paths, &folder);
    let state = match std::fs::read_to_string(folder.join(HOOK)) {
        Err(_) if !folder.join(HOOK).exists() => HookState::Missing,
        Ok(text) if text.lines().any(|l| l.starts_with(MARKER)) => {
            if text == hook_text(committed) {
                HookState::Current
            } else {
                HookState::Outdated
            }
        }
        _ if folder.join(PREVIOUS_HOOK).exists() => HookState::OtherWithPrevious,
        _ => HookState::Other,
    };
    Some(RewriteHook {
        folder,
        committed,
        state,
    })
}

/// `atm doctor`'s warning when atm's rewrite hook isn't the one git runs: what is wrong, and what installs it; none
/// when it is current.
#[must_use]
pub fn rewrite_hook_warning(hook: &RewriteHook) -> Option<String> {
    let path = hook.folder.join(HOOK).shown();
    let why = match hook.state {
        HookState::Current => return None,
        HookState::Missing => format!("the rewrite hook ({path}) isn't installed"),
        HookState::Outdated => format!("the rewrite hook ({path}) was written by another atm"),
        HookState::Other | HookState::OtherWithPrevious => {
            format!("{path} is another hook, not atm's rewrite hook")
        }
    };
    let install = if hook.state == HookState::OtherWithPrevious {
        format!("once {PREVIOUS_HOOK} is gone, `atm vcs hooks install rewrite` installs it")
    } else {
        "`atm vcs hooks install rewrite` installs it".to_owned()
    };
    Some(format!(
        "{why}: review comments won't follow amends and rebases; {install}"
    ))
}

/// Install atm's rewrite hook where git runs the project's hooks from, keeping a hook there before it. What it found;
/// none outside git.
///
/// # Errors
/// The hooks folder or the hook can't be written.
pub fn install_rewrite_hook(paths: &Paths) -> Result<Option<RewriteHook>> {
    let Some(hook) = rewrite_hook(paths) else {
        return Ok(None);
    };
    let path = hook.folder.join(HOOK);
    match hook.state {
        HookState::Current | HookState::OtherWithPrevious => return Ok(Some(hook)),
        HookState::Other => {
            std::fs::rename(&path, hook.folder.join(PREVIOUS_HOOK))
                .map_err(|e| Error::failed(format!("{}: {e}", path.shown())))?;
        }
        HookState::Missing | HookState::Outdated => {}
    }
    std::fs::create_dir_all(&hook.folder)
        .map_err(|e| Error::failed(format!("{}: {e}", hook.folder.shown())))?;
    write_executable(&path, &hook_text(hook.committed))?;
    Ok(Some(hook))
}

fn write_executable(path: &Path, text: &str) -> Result<()> {
    let failed = |e: std::io::Error| Error::failed(format!("{}: {e}", path.shown()));
    std::fs::write(path, text).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
