use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use atm_common::document::DocumentSubmodule;
use atm_common::{BranchName, CommitSha, FileStamp, ObjectId, ProjectPath, Result};
use atm_fs::git::Git;

use crate::{
    BlameLine, CommitAuthor, CommitPairing, CommitPlace, CommitRange, CommitRecord, Diff,
    DiffOptions, FileChange, GitVcs, Gitlink, KeepName, LineOrigin, LineRange, LineStep, Listing,
    MergeTrial, Rev, ReverseBlameLine,
};

/// What atm asks of a project's version control.
#[allow(
    missing_docs,
    clippy::missing_errors_doc,
    reason = "each is GitVcs's method of the same name, documented there"
)]
#[cfg_attr(feature = "mock", mockall::automock)]
pub trait VersionControl: Send + Sync + fmt::Debug {
    fn in_repository(&self) -> bool;
    fn data_folder(&self) -> Option<PathBuf>;
    fn shown_folder(&self) -> Option<String>;
    fn submodule_at(&self, folder: &str) -> Option<Vcs>;
    fn submodule_containing(&self, dir: &Path) -> Option<String>;
    fn in_submodule(&self, relative: &str) -> Option<(Vcs, String)>;
    fn submodule_of(&self, relative: &ProjectPath) -> Option<DocumentSubmodule>;
    fn file_stamp(&self, relative: &ProjectPath) -> Option<FileStamp>;
    fn read_file(&self, relative: &ProjectPath) -> Result<Vec<u8>>;
    fn read_file_start(&self, relative: &ProjectPath, limit: usize) -> Option<Vec<u8>>;
    fn ignored(&self, relative: &ProjectPath) -> bool;
    fn any_not_ignored(&self, relative: &[ProjectPath]) -> bool;
    fn tracked(&self, relative: &ProjectPath) -> Option<bool>;
    fn working_state(&self) -> Option<String>;
    fn uncommitted_files(&self) -> Option<Vec<ProjectPath>>;
    fn changes_in(&self, paths: &[ProjectPath]) -> Option<Vec<ProjectPath>>;
    fn listed_files(&self) -> Option<Listing>;
    fn paths<'a>(&self, files: &[String], cwd: Option<&'a Path>) -> Result<Vec<ProjectPath>>;
    fn changes_under<'a>(
        &self,
        folders: &[String],
        cwd: Option<&'a Path>,
    ) -> Result<Vec<ProjectPath>>;
    fn commit(&self, files: &[ProjectPath], message: &str) -> Result<ObjectId>;
    fn put_back_as_head(&self, paths: &[ProjectPath]) -> Result<()>;
    fn remote_url(&self) -> Option<String>;
    fn fetch_branch(&self, branch: &BranchName) -> Result<()>;
    fn default_base(&self) -> atm_common::BranchName;
    fn user(&self) -> Option<atm_common::Person>;
    fn head(&self) -> Option<ObjectId>;
    fn resolve(&self, rev: &Rev) -> Option<ObjectId>;
    fn resolve_tree(&self, rev: &Rev) -> Option<ObjectId>;
    fn in_history(&self, sha: &Rev) -> bool;
    fn is_ancestor(&self, ancestor: &Rev, descendant: &Rev) -> Result<bool>;
    fn message(&self, sha: &Rev) -> Result<String>;
    fn author(&self, sha: &Rev) -> Result<CommitAuthor>;
    fn commits_between(&self, base: &Rev, head: &Rev) -> Result<Vec<(ObjectId, String)>>;
    fn commit_records(&self, base: &Rev, head: &Rev) -> Result<Vec<CommitRecord>>;
    fn commit_places(
        &self,
        commits: &[CommitSha],
        base: &BranchName,
    ) -> Result<HashMap<CommitSha, CommitPlace>>;
    fn first_commit_adding(&self, relative: &str) -> Option<ObjectId>;
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, ObjectId)>;
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>>;
    fn gitlink_in(&self, object: &Rev, relative: &str) -> Option<ObjectId>;
    fn submodules_at(&self, commit: &Rev) -> Result<Vec<Gitlink>>;
    fn blame(&self, from: &Rev, to: &Rev, path: &ProjectPath) -> Result<Vec<BlameLine>>;
    fn line_origins(&self, at: &Rev, path: &ProjectPath) -> Result<Vec<LineOrigin>>;
    fn working_line_origins(&self, path: &ProjectPath) -> Result<Vec<Option<LineOrigin>>>;
    fn blame_reverse(
        &self,
        from: &Rev,
        to: &Rev,
        path: &ProjectPath,
    ) -> Result<Vec<ReverseBlameLine>>;
    fn line_history<'a>(
        &self,
        from: Option<&'a Rev>,
        to: &Rev,
        path: &ProjectPath,
        lines: LineRange,
    ) -> Result<Vec<LineStep>>;
    fn compare_ranges(&self, old: &CommitRange, new: &CommitRange) -> Result<Vec<CommitPairing>>;
    fn keep(&self, name: &KeepName, commit: &Rev) -> Result<ObjectId>;
    fn kept(&self, name: &KeepName) -> Option<ObjectId>;
    fn switch_branch<'a>(&self, branch: &BranchName, from: Option<&'a BranchName>) -> Result<()>;
    fn merge_base(&self, one: &Rev, other: &Rev) -> Option<ObjectId>;
    fn merge_trial(&self, into: &BranchName, from: &BranchName) -> Result<MergeTrial>;
    fn land_merge(
        &self,
        into: &BranchName,
        from: &BranchName,
        tree: &ObjectId,
        message: &str,
    ) -> Result<ObjectId>;
    fn file_changes(&self, from: &Rev, to: &Rev, options: &DiffOptions) -> Result<Vec<FileChange>>;
    fn diff_range<'a>(&self, base: &Rev, head: &Rev, leave_out: &[&'a str]) -> Result<Diff>;
    fn diff_working<'a>(&self, base: &Rev, leave_out: &[&'a str]) -> Result<Diff>;
    fn diff_files(&self, paths: &[ProjectPath]) -> Result<Diff>;
    fn diff_between<'a>(
        &self,
        from: &Rev,
        to: &Rev,
        only: &[String],
        leave_out: &[&'a str],
    ) -> Result<Diff>;
    fn diff_trees(&self, from: &Rev, to: &Rev, paths: &[String]) -> Result<String>;
    /// The change from one tree (or commit) to another, binary files as git's binary patches: what
    /// [`Self::tree_after`] rebuilds the second from, every byte (an older atm's round, converted with its images).
    fn diff_trees_whole(&self, from: &Rev, to: &Rev) -> Result<String>;
    fn empty_tree(&self) -> Result<ObjectId>;
    fn tree_of(&self, commit: &Rev) -> Result<ObjectId>;
    fn tree_after<'a>(
        &self,
        base: Option<&'a Rev>,
        patch: &str,
        skip: &[String],
    ) -> Result<ObjectId>;
    fn tree_with(&self, tree: &Rev, commit: &Rev, paths: &[String]) -> Result<ObjectId>;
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

    /// Git, at `root`, running `git` (the runtime's: a scripted one in the unit tests, ATM-987).
    #[must_use]
    pub fn git(root: &Path, git: Git) -> Self {
        Self(Arc::new(GitVcs::with_git(root, git)))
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
    fn data_folder(&self) -> Option<PathBuf> {
        GitVcs::data_folder(self)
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
    fn submodule_of(&self, relative: &ProjectPath) -> Option<DocumentSubmodule> {
        GitVcs::submodule_of(self, relative.as_str())
    }
    fn file_stamp(&self, relative: &ProjectPath) -> Option<FileStamp> {
        GitVcs::file_stamp(self, relative.as_str())
    }
    fn read_file(&self, relative: &ProjectPath) -> Result<Vec<u8>> {
        GitVcs::read_file(self, relative.as_str())
    }
    fn read_file_start(&self, relative: &ProjectPath, limit: usize) -> Option<Vec<u8>> {
        GitVcs::read_file_start(self, relative.as_str(), limit)
    }
    fn ignored(&self, relative: &ProjectPath) -> bool {
        GitVcs::ignored(self, relative.as_str())
    }
    fn any_not_ignored(&self, relative: &[ProjectPath]) -> bool {
        let relative: Vec<String> = relative.iter().map(ToString::to_string).collect();
        GitVcs::any_not_ignored(self, &relative)
    }
    fn tracked(&self, relative: &ProjectPath) -> Option<bool> {
        GitVcs::tracked(self, relative.as_str())
    }
    fn working_state(&self) -> Option<String> {
        GitVcs::working_state(self)
    }
    fn uncommitted_files(&self) -> Option<Vec<ProjectPath>> {
        GitVcs::uncommitted_files(self)
    }
    fn changes_in(&self, paths: &[ProjectPath]) -> Option<Vec<ProjectPath>> {
        GitVcs::changes_in(self, paths)
    }
    fn listed_files(&self) -> Option<Listing> {
        GitVcs::listed_files(self)
    }
    fn paths(&self, files: &[String], cwd: Option<&Path>) -> Result<Vec<ProjectPath>> {
        GitVcs::paths(self, files, cwd)
    }
    fn changes_under(&self, folders: &[String], cwd: Option<&Path>) -> Result<Vec<ProjectPath>> {
        GitVcs::changes_under(self, folders, cwd)
    }
    fn commit(&self, files: &[ProjectPath], message: &str) -> Result<ObjectId> {
        GitVcs::commit(self, files, message)
    }
    fn put_back_as_head(&self, paths: &[ProjectPath]) -> Result<()> {
        GitVcs::put_back_as_head(self, paths)
    }
    fn remote_url(&self) -> Option<String> {
        GitVcs::remote_url(self)
    }
    fn fetch_branch(&self, branch: &BranchName) -> Result<()> {
        GitVcs::fetch_branch(self, branch)
    }
    fn default_base(&self) -> atm_common::BranchName {
        GitVcs::default_base(self)
    }
    fn user(&self) -> Option<atm_common::Person> {
        GitVcs::user(self)
    }
    fn head(&self) -> Option<ObjectId> {
        GitVcs::head(self)
    }
    fn resolve(&self, rev: &Rev) -> Option<ObjectId> {
        GitVcs::resolve(self, rev)
    }
    fn resolve_tree(&self, rev: &Rev) -> Option<ObjectId> {
        GitVcs::resolve_tree(self, rev)
    }
    fn in_history(&self, sha: &Rev) -> bool {
        GitVcs::in_history(self, sha)
    }
    fn is_ancestor(&self, ancestor: &Rev, descendant: &Rev) -> Result<bool> {
        GitVcs::is_ancestor(self, ancestor, descendant)
    }
    fn message(&self, sha: &Rev) -> Result<String> {
        GitVcs::message(self, sha)
    }
    fn author(&self, sha: &Rev) -> Result<CommitAuthor> {
        GitVcs::author(self, sha)
    }
    fn commits_between(&self, base: &Rev, head: &Rev) -> Result<Vec<(ObjectId, String)>> {
        GitVcs::commits_between(self, base, head)
    }
    fn commit_records(&self, base: &Rev, head: &Rev) -> Result<Vec<CommitRecord>> {
        GitVcs::commit_records(self, base, head)
    }
    fn commit_places(
        &self,
        commits: &[CommitSha],
        base: &BranchName,
    ) -> Result<HashMap<CommitSha, CommitPlace>> {
        GitVcs::commit_places(self, commits, base)
    }
    fn first_commit_adding(&self, relative: &str) -> Option<ObjectId> {
        GitVcs::first_commit_adding(self, relative)
    }
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, ObjectId)> {
        GitVcs::blob_in(self, object, relative)
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        GitVcs::blob_bytes(self, blob)
    }
    fn gitlink_in(&self, object: &Rev, relative: &str) -> Option<ObjectId> {
        GitVcs::gitlink_in(self, object, relative)
    }
    fn submodules_at(&self, commit: &Rev) -> Result<Vec<Gitlink>> {
        GitVcs::submodules_at(self, commit)
    }
    fn blame(&self, from: &Rev, to: &Rev, path: &ProjectPath) -> Result<Vec<BlameLine>> {
        GitVcs::blame(self, from, to, path)
    }
    fn line_origins(&self, at: &Rev, path: &ProjectPath) -> Result<Vec<LineOrigin>> {
        GitVcs::line_origins(self, at, path)
    }
    fn working_line_origins(&self, path: &ProjectPath) -> Result<Vec<Option<LineOrigin>>> {
        GitVcs::working_line_origins(self, path)
    }
    fn blame_reverse(
        &self,
        from: &Rev,
        to: &Rev,
        path: &ProjectPath,
    ) -> Result<Vec<ReverseBlameLine>> {
        GitVcs::blame_reverse(self, from, to, path)
    }
    fn line_history(
        &self,
        from: Option<&Rev>,
        to: &Rev,
        path: &ProjectPath,
        lines: LineRange,
    ) -> Result<Vec<LineStep>> {
        GitVcs::line_history(self, from, to, path, lines)
    }
    fn compare_ranges(&self, old: &CommitRange, new: &CommitRange) -> Result<Vec<CommitPairing>> {
        GitVcs::compare_ranges(self, old, new)
    }
    fn keep(&self, name: &KeepName, commit: &Rev) -> Result<ObjectId> {
        GitVcs::keep(self, name, commit)
    }
    fn kept(&self, name: &KeepName) -> Option<ObjectId> {
        GitVcs::kept(self, name)
    }
    fn switch_branch(&self, branch: &BranchName, from: Option<&BranchName>) -> Result<()> {
        GitVcs::switch_branch(self, branch, from)
    }
    fn merge_base(&self, one: &Rev, other: &Rev) -> Option<ObjectId> {
        GitVcs::merge_base(self, one, other)
    }
    fn merge_trial(&self, into: &BranchName, from: &BranchName) -> Result<MergeTrial> {
        GitVcs::merge_trial(self, into, from)
    }
    fn land_merge(
        &self,
        into: &BranchName,
        from: &BranchName,
        tree: &ObjectId,
        message: &str,
    ) -> Result<ObjectId> {
        GitVcs::land_merge(self, into, from, tree, message)
    }
    fn file_changes(&self, from: &Rev, to: &Rev, options: &DiffOptions) -> Result<Vec<FileChange>> {
        GitVcs::file_changes(self, from, to, options)
    }
    fn diff_range(&self, base: &Rev, head: &Rev, leave_out: &[&str]) -> Result<Diff> {
        GitVcs::diff_range(self, base, head, leave_out)
    }
    fn diff_working(&self, base: &Rev, leave_out: &[&str]) -> Result<Diff> {
        GitVcs::diff_working(self, base, leave_out)
    }
    fn diff_files(&self, paths: &[ProjectPath]) -> Result<Diff> {
        let paths: Vec<String> = paths.iter().map(ToString::to_string).collect();
        GitVcs::diff_files(self, &paths)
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
    fn diff_trees_whole(&self, from: &Rev, to: &Rev) -> Result<String> {
        GitVcs::diff_trees_whole(self, from, to)
    }
    fn empty_tree(&self) -> Result<ObjectId> {
        GitVcs::empty_tree(self)
    }
    fn tree_of(&self, commit: &Rev) -> Result<ObjectId> {
        GitVcs::tree_of(self, commit)
    }
    fn tree_after(&self, base: Option<&Rev>, patch: &str, skip: &[String]) -> Result<ObjectId> {
        GitVcs::tree_after(self, base, patch, skip)
    }
    fn tree_with(&self, tree: &Rev, commit: &Rev, paths: &[String]) -> Result<ObjectId> {
        GitVcs::tree_with(self, tree, commit, paths)
    }
    fn file_in(&self, tree: &Rev, path: &str) -> Option<String> {
        GitVcs::file_in(self, tree, path)
    }
}

#[cfg(test)]
mod tests;
