//! Running git: the one place atm starts it (I24), behind [`GitCommands`], the git a working copy runs. atm-db and the
//! review store ask it where a working copy is through a [`Git`]; atm-vcs runs its commands through it too
//! (docs/porting-to-rust.md §2).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use atm_common::BranchName;

mod child;
mod system;
pub use system::SystemGit;

/// How long atm waits on one git command before it stops it: far longer than any command it runs takes, so only a git
/// waiting on what never comes (a pipe no one reads, a prompt no one sees) reaches it, and no atm command hangs for
/// good on one (ATM-1259).
pub const GIT_TIME_LIMIT: Duration = Duration::from_secs(600);

#[cfg(any(test, feature = "scripted-git"))]
pub mod scripted;

/// What a git command answered: its exit code (none when a signal ended it) and what it printed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitAnswer {
    pub code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl GitAnswer {
    /// Whether git succeeded.
    #[must_use]
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }

    /// The answer of a git command atm stopped after `limit`: no exit code, and a message naming the command, so the
    /// step that needed it says which git command didn't answer.
    #[must_use]
    pub fn stopped(args: &[&str], limit: Duration) -> Self {
        Self {
            code: None,
            stdout: Vec::new(),
            stderr: format!(
                "git {} didn't answer in {} s, so atm stopped it",
                args.join(" "),
                limit.as_secs()
            )
            .into_bytes(),
        }
    }
}

/// The git a working copy runs: one command, in its folder, with the environment it runs in and what it reads on
/// stdin (paths for `--stdin`, never as arguments; a patch to apply); none when git can't be started or fed. The
/// machine's ([`SystemGit`]), or a test's script.
pub trait GitCommands: std::fmt::Debug + Send + Sync {
    fn run(
        &self,
        args: &[&str],
        cwd: &Path,
        env: &[(&str, &Path)],
        input: Option<&[u8]>,
    ) -> Option<GitAnswer>;
}

/// How long a working copy's place in git is remembered ([`Git::where_in`]): long enough for one command, which asks
/// several times, short enough that the server (one long process) sees a folder become a repository soon after.
const REMEMBER: Duration = Duration::from_secs(5);

/// What git said of a folder's place in it (`rev-parse` with one query), by query and folder, and when.
type PlaceAnswers = HashMap<(&'static str, PathBuf), (Instant, Option<String>)>;

/// The git the file stores ask about a working copy (where its top level is, what it tracks) and stage files with:
/// its commands, and what it said of each folder's place in git, remembered for a few seconds. One command asks the
/// same several times, and each git process is slow to start where processes are (Windows: a status change ran it
/// seven times, ATM-482). Clones share what is remembered.
#[derive(Debug, Clone)]
pub struct Git {
    commands: Arc<dyn GitCommands>,
    places: Arc<Mutex<PlaceAnswers>>,
}

impl Git {
    /// The git installed on the machine, one for the whole process so that what it said is remembered across a
    /// command's stores.
    #[must_use]
    pub fn system() -> Self {
        static SYSTEM: OnceLock<Git> = OnceLock::new();
        SYSTEM.get_or_init(|| Self::of(Arc::new(SystemGit))).clone()
    }

    /// The git that runs `commands`, nothing remembered yet.
    #[must_use]
    pub fn of(commands: Arc<dyn GitCommands>) -> Self {
        Self {
            commands,
            places: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Run one command in `cwd`, with `env` set and `input` on its stdin; none when git can't be started or fed.
    #[must_use]
    pub fn run(
        &self,
        args: &[&str],
        cwd: &Path,
        env: &[(&str, &Path)],
        input: Option<&[u8]>,
    ) -> Option<GitAnswer> {
        self.commands.run(args, cwd, env, input)
    }

    /// A question for git in `cwd`: its output, trimmed, or none when git fails or can't be started (a question, not
    /// a step).
    #[must_use]
    pub fn ask(&self, args: &[&str], cwd: &Path) -> Option<String> {
        let answer = self.run(args, cwd, &[], None)?;
        answer
            .success()
            .then(|| String::from_utf8_lossy(&answer.stdout).trim().to_string())
    }

    /// What git says of `cwd`'s place in it, remembered for a few seconds: `git rev-parse` with one query
    /// (`--show-toplevel`, `--git-common-dir`, …), none outside git.
    #[must_use]
    pub fn where_in(&self, query: &'static str, cwd: &Path) -> Option<String> {
        let key = (query, cwd.to_path_buf());
        if let Ok(remembered) = self.places.lock()
            && let Some((asked, answer)) = remembered.get(&key)
            && asked.elapsed() < REMEMBER
        {
            return answer.clone();
        }
        let answer = self.ask(&["rev-parse", query], cwd);
        if let Ok(mut places) = self.places.lock() {
            places.insert(key, (Instant::now(), answer.clone()));
        }
        answer
    }
}

/// The branch checked out per a git folder's `HEAD`; a detached `HEAD` gives its short SHA, no file (or a `HEAD` that
/// names no branch) None.
#[must_use]
pub fn head_branch(git_dir: &Path) -> Option<BranchName> {
    let text = std::fs::read_to_string(git_dir.join("HEAD")).ok()?;
    let head = text.split('\n').next().unwrap_or_default().trim();
    if let Some(reference) = head.strip_prefix("ref: ") {
        return BranchName::parse(reference.strip_prefix("refs/heads/").unwrap_or(reference)).ok();
    }
    let short: String = head.chars().take(7).collect();
    BranchName::parse(&short).ok()
}

/// What "the branch" means everywhere in atm (a claim's, a project card's): the branch the working copy at
/// `worktree` has checked out, read from its `HEAD` without running git; a detached one gives its short SHA; None
/// outside git. A linked worktree's `.git` is a file naming its git folder.
#[must_use]
pub fn checked_out_branch(worktree: &Path) -> Option<BranchName> {
    let dot_git = worktree.join(".git");
    if dot_git.is_file() {
        let text = std::fs::read_to_string(&dot_git).ok()?;
        let line = text.split('\n').next().unwrap_or_default().trim();
        return head_branch(&worktree.join(line.strip_prefix("gitdir: ")?));
    }
    head_branch(&dot_git)
}

/// One of a clone's git worktrees: its folder and the branch checked out there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worktree {
    pub folder: PathBuf,
    /// The branch per its `HEAD` (a detached one's short SHA); none when its `HEAD` can't be read.
    pub branch: Option<BranchName>,
    /// Whether it is the clone's main worktree.
    pub main: bool,
}

/// The git worktrees of the clone whose main worktree is `root`, main first, the linked ones by name. Read from the
/// git folder, without running git, so a server can ask on every poll. Linked worktrees whose folder is gone are left
/// out; outside git (or a bare repository) the list is empty.
#[must_use]
pub fn worktrees(root: &Path) -> Vec<Worktree> {
    let git_dir = root.join(".git");
    if !git_dir.is_dir() {
        return Vec::new();
    }
    let mut found = vec![Worktree {
        folder: root.to_path_buf(),
        branch: head_branch(&git_dir),
        main: true,
    }];
    let linked = git_dir.join("worktrees");
    let mut names: Vec<String> = std::fs::read_dir(&linked)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    for name in names {
        let admin = linked.join(&name);
        let Ok(text) = std::fs::read_to_string(admin.join("gitdir")) else {
            continue;
        };
        // The worktree's `.git` file
        let line = text.split('\n').next().unwrap_or_default().trim();
        let Some(folder) = Path::new(line)
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
        else {
            continue;
        };
        if folder.is_dir() {
            found.push(Worktree {
                folder: folder.to_path_buf(),
                branch: head_branch(&admin),
                main: false,
            });
        }
    }
    found
}

#[cfg(test)]
mod tests;

/// git run for real
#[cfg(test)]
mod integration_tests;
