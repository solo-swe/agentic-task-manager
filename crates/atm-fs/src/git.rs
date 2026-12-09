//! Running git, for the questions the store asks of a working copy (where its top level is): the Python atm's
//! `host/git.py` `git()`. Only atm-db and atm-vcs run git (docs/porting-to-rust.md §2).

use std::path::Path;
use std::process::{Command, Stdio};

use atm_common::py::strip;

/// Run git in `cwd`: its output, stripped, or None when git fails or isn't installed (a question, not a step).
#[must_use]
pub fn git(args: &[&str], cwd: &Path) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| strip(&String::from_utf8_lossy(&output.stdout)).to_string())
}

/// How long a working copy's place in git is remembered ([`where_in_git`]): long enough for one command, which asks
/// several times, short enough that the server (one long process) sees a folder become a repository soon after.
const REMEMBER: std::time::Duration = std::time::Duration::from_secs(5);

/// What git says of `cwd`'s place in it, remembered for a few seconds: `git rev-parse` with one query
/// (`--show-toplevel`, `--git-common-dir`), None outside git. One command asks the same several times, and each git
/// process is slow to start where processes are (Windows: a status change ran it seven times, ATM-482).
#[must_use]
pub fn where_in_git(query: &'static str, cwd: &Path) -> Option<String> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    type Answers = HashMap<(&'static str, std::path::PathBuf), (Instant, Option<String>)>;
    static ANSWERS: OnceLock<Mutex<Answers>> = OnceLock::new();
    let answers = ANSWERS.get_or_init(|| Mutex::new(HashMap::new()));
    let key = (query, cwd.to_path_buf());
    if let Ok(remembered) = answers.lock()
        && let Some((asked, answer)) = remembered.get(&key)
        && asked.elapsed() < REMEMBER
    {
        return answer.clone();
    }
    let answer = git(&["rev-parse", query], cwd);
    if let Ok(mut answers) = answers.lock() {
        answers.insert(key, (Instant::now(), answer.clone()));
    }
    answer
}

/// The branch checked out per a git folder's `HEAD`; a detached `HEAD` gives its short SHA, no file None.
#[must_use]
pub fn head_branch(git_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let head = strip(text.split('\n').next().unwrap_or_default());
    if let Some(reference) = head.strip_prefix("ref: ") {
        return Some(
            reference
                .strip_prefix("refs/heads/")
                .unwrap_or(reference)
                .to_string(),
        );
    }
    let short: String = head.chars().take(7).collect();
    (!short.is_empty()).then_some(short)
}

/// What "the branch" means everywhere in atm (a claim's, a project card's): the branch the working copy at
/// `worktree` has checked out, read from its `HEAD` without running git; a detached one gives its short SHA; None
/// outside git. A linked worktree's `.git` is a file naming its git folder.
#[must_use]
pub fn checked_out_branch(worktree: &Path) -> Option<String> {
    let dot_git = worktree.join(".git");
    if dot_git.is_file() {
        let text = std::fs::read_to_string(&dot_git).ok()?;
        let line = strip(text.split('\n').next().unwrap_or_default());
        return head_branch(&worktree.join(line.strip_prefix("gitdir: ")?));
    }
    head_branch(&dot_git)
}

#[cfg(test)]
mod tests;

/// git run for real
#[cfg(test)]
mod integration_tests;
