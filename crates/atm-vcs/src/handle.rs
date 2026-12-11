//! Version control as a project holds it (ATM-918): [`VersionControl`], what atm asks of it, behind a [`Vcs`] handle
//! that is cheap to clone. Git's ([`GitVcs`]) in atm; in a unit test, `MockVersionControl` (the `mock` feature), so
//! the rules that read a repository (a review's rounds, a document at a commit, a task's commit) are tested without
//! one. Each method is [`GitVcs`]'s of the same name.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use atm_common::document::DocumentSubmodule;
use atm_common::{FileStamp, Result};

use crate::{Diff, GitVcs, Listing, Rev};

/// What atm asks of a project's version control.
#[allow(missing_docs, clippy::missing_errors_doc)] // reason: each is GitVcs's method of the same name, documented there
#[cfg_attr(feature = "mock", mockall::automock)]
pub trait VersionControl: Send + Sync + fmt::Debug {
    // The repository and its submodules
    fn in_repository(&self) -> bool;
    fn shown_folder(&self) -> Option<String>;
    fn submodule_at(&self, folder: &str) -> Option<Vcs>;
    fn submodule_containing(&self, dir: &Path) -> Option<String>;
    fn in_submodule(&self, relative: &str) -> Option<(Vcs, String)>;
    fn submodule_of(&self, relative: &str) -> Option<DocumentSubmodule>;
    // The working copy
    fn file_stamp(&self, relative: &str) -> Option<FileStamp>;
    fn read_file(&self, relative: &str) -> Result<Vec<u8>>;
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>>;
    fn ignored(&self, relative: &str) -> bool;
    fn any_not_ignored(&self, relative: &[String]) -> bool;
    fn tracked(&self, relative: &str) -> Option<bool>;
    fn working_state(&self) -> Option<String>;
    fn listed_files(&self) -> Option<Listing>;
    // Committing
    fn paths<'a>(&self, files: &[String], cwd: Option<&'a Path>) -> Result<Vec<String>>;
    fn changes_under<'a>(&self, folders: &[String], cwd: Option<&'a Path>) -> Result<Vec<String>>;
    fn commit(&self, files: &[String], message: &str) -> Result<String>;
    fn remote_url(&self) -> Option<String>;
    fn default_base(&self) -> atm_common::BranchName;
    // History and objects
    fn head(&self) -> Option<String>;
    fn resolve(&self, rev: &Rev) -> Option<String>;
    fn resolve_tree(&self, rev: &Rev) -> Option<String>;
    fn in_history(&self, sha: &Rev) -> bool;
    fn message(&self, sha: &Rev) -> Result<String>;
    fn commits_between(&self, base: &Rev, head: &Rev) -> Result<Vec<(String, String)>>;
    fn first_commit_adding(&self, relative: &str) -> Option<String>;
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, String)>;
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>>;
    fn gitlink_in(&self, object: &Rev, relative: &str) -> Option<String>;
    // Diffs and trees
    fn diff_range<'a>(&self, base: &Rev, head: &Rev, leave_out: &[&'a str]) -> Result<Diff>;
    fn diff_working<'a>(&self, base: &Rev, leave_out: &[&'a str]) -> Result<Diff>;
    fn diff_files(&self, paths: &[String]) -> Result<Diff>;
    fn diff_between<'a>(
        &self,
        from: &Rev,
        to: &Rev,
        only: &[String],
        leave_out: &[&'a str],
    ) -> Result<Diff>;
    fn diff_trees(&self, from: &Rev, to: &Rev, paths: &[String]) -> Result<String>;
    fn empty_tree(&self) -> Result<String>;
    fn tree_of(&self, commit: &Rev) -> Result<String>;
    fn tree_after<'a>(&self, base: Option<&'a Rev>, patch: &str, skip: &[String])
    -> Result<String>;
    fn file_in(&self, tree: &Rev, path: &str) -> Option<String>;
}

/// A project's version control, shared: what [`VersionControl`] answers, cloned without copying it.
#[derive(Clone)]
pub struct Vcs(Arc<dyn VersionControl>);

impl Vcs {
    /// The version control `inner` is.
    #[must_use]
    pub fn new(inner: Arc<dyn VersionControl>) -> Self {
        Self(inner)
    }

    /// Git, at `root`.
    #[must_use]
    pub fn git(root: &Path) -> Self {
        Self(Arc::new(GitVcs::new(root)))
    }
}

impl fmt::Debug for Vcs {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::ops::Deref for Vcs {
    type Target = dyn VersionControl;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

impl From<GitVcs> for Vcs {
    fn from(git: GitVcs) -> Self {
        Self(Arc::new(git))
    }
}

impl VersionControl for GitVcs {
    fn in_repository(&self) -> bool {
        GitVcs::in_repository(self)
    }
    fn shown_folder(&self) -> Option<String> {
        GitVcs::shown_folder(self).map(String::from)
    }
    fn submodule_at(&self, folder: &str) -> Option<Vcs> {
        GitVcs::submodule_at(self, folder).map(Vcs::from)
    }
    fn submodule_containing(&self, dir: &Path) -> Option<String> {
        GitVcs::submodule_containing(self, dir)
    }
    fn in_submodule(&self, relative: &str) -> Option<(Vcs, String)> {
        GitVcs::in_submodule(self, relative).map(|(sub, inside)| (Vcs::from(sub), inside))
    }
    fn submodule_of(&self, relative: &str) -> Option<DocumentSubmodule> {
        GitVcs::submodule_of(self, relative)
    }
    fn file_stamp(&self, relative: &str) -> Option<FileStamp> {
        GitVcs::file_stamp(self, relative)
    }
    fn read_file(&self, relative: &str) -> Result<Vec<u8>> {
        GitVcs::read_file(self, relative)
    }
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>> {
        GitVcs::read_file_start(self, relative, limit)
    }
    fn ignored(&self, relative: &str) -> bool {
        GitVcs::ignored(self, relative)
    }
    fn any_not_ignored(&self, relative: &[String]) -> bool {
        GitVcs::any_not_ignored(self, relative)
    }
    fn tracked(&self, relative: &str) -> Option<bool> {
        GitVcs::tracked(self, relative)
    }
    fn working_state(&self) -> Option<String> {
        GitVcs::working_state(self)
    }
    fn listed_files(&self) -> Option<Listing> {
        GitVcs::listed_files(self)
    }
    fn paths(&self, files: &[String], cwd: Option<&Path>) -> Result<Vec<String>> {
        GitVcs::paths(self, files, cwd)
    }
    fn changes_under(&self, folders: &[String], cwd: Option<&Path>) -> Result<Vec<String>> {
        GitVcs::changes_under(self, folders, cwd)
    }
    fn commit(&self, files: &[String], message: &str) -> Result<String> {
        GitVcs::commit(self, files, message)
    }
    fn remote_url(&self) -> Option<String> {
        GitVcs::remote_url(self)
    }
    fn default_base(&self) -> atm_common::BranchName {
        GitVcs::default_base(self)
    }
    fn head(&self) -> Option<String> {
        GitVcs::head(self)
    }
    fn resolve(&self, rev: &Rev) -> Option<String> {
        GitVcs::resolve(self, rev)
    }
    fn resolve_tree(&self, rev: &Rev) -> Option<String> {
        GitVcs::resolve_tree(self, rev)
    }
    fn in_history(&self, sha: &Rev) -> bool {
        GitVcs::in_history(self, sha)
    }
    fn message(&self, sha: &Rev) -> Result<String> {
        GitVcs::message(self, sha)
    }
    fn commits_between(&self, base: &Rev, head: &Rev) -> Result<Vec<(String, String)>> {
        GitVcs::commits_between(self, base, head)
    }
    fn first_commit_adding(&self, relative: &str) -> Option<String> {
        GitVcs::first_commit_adding(self, relative)
    }
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, String)> {
        GitVcs::blob_in(self, object, relative)
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        GitVcs::blob_bytes(self, blob)
    }
    fn gitlink_in(&self, object: &Rev, relative: &str) -> Option<String> {
        GitVcs::gitlink_in(self, object, relative)
    }
    fn diff_range(&self, base: &Rev, head: &Rev, leave_out: &[&str]) -> Result<Diff> {
        GitVcs::diff_range(self, base, head, leave_out)
    }
    fn diff_working(&self, base: &Rev, leave_out: &[&str]) -> Result<Diff> {
        GitVcs::diff_working(self, base, leave_out)
    }
    fn diff_files(&self, paths: &[String]) -> Result<Diff> {
        GitVcs::diff_files(self, paths)
    }
    fn diff_between(
        &self,
        from: &Rev,
        to: &Rev,
        only: &[String],
        leave_out: &[&str],
    ) -> Result<Diff> {
        GitVcs::diff_between(self, from, to, only, leave_out)
    }
    fn diff_trees(&self, from: &Rev, to: &Rev, paths: &[String]) -> Result<String> {
        GitVcs::diff_trees(self, from, to, paths)
    }
    fn empty_tree(&self) -> Result<String> {
        GitVcs::empty_tree(self)
    }
    fn tree_of(&self, commit: &Rev) -> Result<String> {
        GitVcs::tree_of(self, commit)
    }
    fn tree_after(&self, base: Option<&Rev>, patch: &str, skip: &[String]) -> Result<String> {
        GitVcs::tree_after(self, base, patch, skip)
    }
    fn file_in(&self, tree: &Rev, path: &str) -> Option<String> {
        GitVcs::file_in(self, tree, path)
    }
}

#[cfg(test)]
mod tests;
