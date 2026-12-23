//! The version-control interface and git: committing exactly the files named, the
//! history, the base branch, the remote. Git's other role, carrying the task files, is the JSON-in-git store's. Only
//! this crate and atm-db run git.
//!
//! Part of atm's Rust port (T-415): docs/porting-to-rust.md, docs/layered-architecture.md, docs/guides/rust.md.
//!
//! [`GitVcs`]'s methods are by concern (ATM-711): [`commit`] (staging and committing), [`history`] (revisions,
//! messages, `HEAD`), [`files`] (the working copy's and a commit's files, ignore rules, submodules) and [`remote`]
//! (the base branch, the origin). [`git`] runs git; [`paths`] works paths out without it.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

use std::path::{Path, PathBuf};

use atm_common::project_config::VCS_KEY;
use atm_common::{Error, ProjectConfig, Result};

mod blame;
pub use blame::{BlameLine, LineOrigin, ReverseBlameLine};
mod commit;
mod commit_author;
pub use commit_author::CommitAuthor;
pub mod diff;
#[cfg(feature = "mock")]
pub mod fake;
pub use diff::{
    BinaryFiles, BinaryPatch, ChangeKind, ChangedFile, ContextLines, Diff, DiffAlgorithm,
    DiffOptions, FileChange, FileContent, Hunk, HunkLine, HunkSide, LineCount, LineEnd, LineKind,
    LineNumber, RenameDetection, Similarity,
};
mod files;
pub use files::{Gitlink, ListedFile, ListedSubmodule, Listing};
mod git;
use atm_fs::git::Git;
#[allow(clippy::needless_lifetimes, clippy::ref_option_ref)]
// reason: mockall's macro needs a nested reference's lifetime named, and writes `&Option<&T>` in the mock it makes
mod handle;
#[cfg(feature = "mock")]
pub use handle::MockVersionControl;
pub use handle::{Vcs, VersionControl};
mod history;
mod keep;
pub use keep::KeepName;
mod line_history;
pub use line_history::{LineRange, LineStep, ParentLines};
mod merge;
pub use merge::MergeTrial;
mod range_comparison;
pub use range_comparison::{CommitPairing, CommitRange};
mod paths;
mod places;
use paths::{real_path, relative_to};
pub use places::CommitPlace;
mod remote;
mod rev;
pub use rev::{Rev, is_object_id};
mod working_copy;
pub use working_copy::{main_worktree, project_root};

/// After a command's options, before its revisions: git reads nothing after it as an option, a second guard beside
/// [`Rev`]'s check (ATM-659).
const END_OF_OPTIONS: &str = "--end-of-options";

/// Pathspecs that stage more than the files named: another agent's work can be in the same tree.
const WHOLE_TREE: [&str; 7] = [".", "-A", "--all", "-u", "--update", ":/", "*"];
/// git reads a path as a pattern (`*.env` is every .env file); with this, a path names exactly one file (F6).
const LITERAL: &str = "--literal-pathspecs";

/// The version controls atm knows, by the name a project's configuration gives them (ADR-003 §4, ADR-013 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcsKind {
    /// git (`git`): the default.
    Git,
}

impl VcsKind {
    /// Every kind, by name.
    pub const ALL: [Self; 1] = [Self::Git];

    /// Its name in a configuration.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Git => "git",
        }
    }

    /// The kind `config` names (its `vcs` key), the default when it names none.
    ///
    /// # Errors
    /// `Invalid` for a name atm doesn't know, naming those it does.
    pub fn of(config: &ProjectConfig) -> Result<Self> {
        let Some(name) = config.get(VCS_KEY) else {
            return Ok(Self::Git);
        };
        Self::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .ok_or_else(|| {
                let known: Vec<&str> = Self::ALL.iter().map(|k| k.name()).collect();
                Error::Invalid(format!(
                    "the version control {name:?} isn't one atm knows ({})",
                    known.join(", ")
                ))
            })
    }
}

/// The version control `config` names (ATM-929), of the working copy at its root, running `git` (the runtime's).
///
/// # Errors
/// A kind atm doesn't know; a configuration that says no root.
pub fn open(config: &ProjectConfig, git: Git) -> Result<Vcs> {
    match VcsKind::of(config)? {
        VcsKind::Git => {
            let root = config.root().ok_or_else(|| {
                Error::Invalid("git's configuration says no working copy (no root)".into())
            })?;
            Ok(Vcs::git(&root, git))
        }
    }
}

/// Git as a project's version control, at its working copy's root.
#[derive(Debug, Clone)]
pub struct GitVcs {
    root: PathBuf,
    /// For a submodule's repository opened from the project (ATM-583): its folder from the project's root, with a
    /// trailing `/` (`lib/`), which its diffs show paths under and its patches are applied without; else empty.
    shown: String,
    /// The git it runs: the machine's, a scripted one in the unit tests (ATM-918)
    git: Git,
}

impl GitVcs {
    /// The version control of the working copy at `root`, running `git`: the runtime's (ATM-987: never the machine's
    /// below it, so a unit test starts no process).
    #[must_use]
    pub fn with_git(root: &Path, git: Git) -> Self {
        Self {
            root: root.to_path_buf(),
            shown: String::new(),
            git,
        }
    }

    /// The version control of another repository on this machine (a submodule's, at `root`), running the same git.
    fn beside(&self, root: &Path) -> Self {
        Self::with_git(root, self.git.clone())
    }

    /// The repository of the submodule at `folder` (from this root, `/`-separated), its diffs showing paths as the
    /// project has them (`lib/b.txt`), so a review's round of commits made in it reads like any other (ATM-583). None
    /// when `folder` isn't a submodule checked out here (a nested submodule's folder included: name the outer one).
    #[must_use]
    pub fn submodule_at(&self, folder: &str) -> Option<GitVcs> {
        let folder = folder.trim_end_matches('/');
        let (found, _) = self.submodule(&format!("{folder}/-"))?;
        (found == folder).then(|| GitVcs {
            root: self.root.join(folder),
            shown: format!("{}{folder}/", self.shown),
            git: self.git.clone(),
        })
    }

    /// The folder (from this root) of the submodule that `dir` is in, nearest the root; none when it is in none.
    #[must_use]
    pub fn submodule_containing(&self, dir: &Path) -> Option<String> {
        let relative = relative_to(&real_path(dir), &real_path(&self.root));
        if relative == "." || relative.starts_with("..") {
            return None;
        }
        self.submodule(&format!("{relative}/-"))
            .map(|(folder, _)| folder)
    }

    /// The folder of the submodule this repository is, from the project's root (`lib`), or none for the project's own.
    #[must_use]
    pub fn shown_folder(&self) -> Option<&str> {
        (!self.shown.is_empty()).then(|| self.shown.trim_end_matches('/'))
    }

    /// A path as the project has it, from one as this repository has it.
    fn shown_path(&self, inside: &str) -> String {
        format!("{}{inside}", self.shown)
    }

    /// A path as this repository has it, from one as the project has it; none for a path outside it.
    fn inside_path<'a>(&self, shown: &'a str) -> Option<&'a str> {
        shown.strip_prefix(self.shown.as_str())
    }

    /// Whether the folder is in a git repository.
    #[must_use]
    pub fn in_repository(&self) -> bool {
        self.ask(&["rev-parse", "--git-dir"]).is_some()
    }

    /// The folder atm keeps the clone's own data in (ADR-018 §7: the cache), which every worktree of it shares:
    /// `atm/` in git's common folder. None outside a repository. git names the common folder from this root, relative
    /// unless it is elsewhere (`--path-format` is newer than the git atm supports).
    #[must_use]
    pub fn data_folder(&self) -> Option<PathBuf> {
        let common = self.ask(&["rev-parse", "--git-common-dir"])?;
        Some(self.root.join(common).join("atm"))
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod integration_tests;
