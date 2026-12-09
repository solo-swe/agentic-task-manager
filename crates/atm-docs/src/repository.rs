//! The repository documents are read from (ATM-918): git's ([`GitVcs`]) in atm, a fake in the unit tests, so the
//! viewer's rules (which files it shows, how each is rendered, what a listing holds) are tested without a git
//! repository. Each method is [`GitVcs`]'s of the same name.

use atm_common::Result;
use atm_vcs::{GitVcs, Listing, Rev};
use serde_json::Value;

/// Where the viewer reads files: the working copy, and commits and trees.
pub trait DocumentRepository: Clone {
    /// Whether it is a repository at all.
    fn in_repository(&self) -> bool;
    /// A regular file's `(size, nanosecond mtime)`, reached through no symbolic link; none for anything else.
    fn file_stamp(&self, relative: &str) -> Option<(u64, u128)>;
    /// Whether git ignores the file.
    fn ignored(&self, relative: &str) -> bool;
    /// A file of the working copy.
    ///
    /// # Errors
    /// It can't be read.
    fn read_file(&self, relative: &str) -> Result<Vec<u8>>;
    /// A file's first `limit` bytes; none when it can't be read.
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>>;
    /// Whether git tracks the file; none outside a repository.
    fn tracked(&self, relative: &str) -> Option<bool>;
    /// `HEAD`'s commit; none without one.
    fn head(&self) -> Option<String>;
    /// The submodule a file is in, `{path, commit, url}`; null when it is in none.
    fn submodule_of(&self, relative: &str) -> Option<Value>;
    /// A revision's commit; none when it names none.
    fn resolve(&self, rev: &Rev) -> Option<String>;
    /// A revision's tree, when it names a tree rather than a commit.
    fn resolve_tree(&self, rev: &Rev) -> Option<String>;
    /// The submodule a path is in, as its own repository, and the path in it.
    fn in_submodule(&self, relative: &str) -> Option<(Self, String)>;
    /// A regular file's size and blob in a commit or tree; none when it isn't one there.
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, String)>;
    /// A blob's bytes.
    ///
    /// # Errors
    /// It isn't here.
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>>;
    /// The working copy's files git has (tracked, or untracked and not ignored) and its submodules.
    fn listed_files(&self) -> Option<Listing>;
    /// The submodule checked out at `folder`, a repository of its own.
    fn submodule_at(&self, folder: &str) -> Option<Self>;
}

/// A project's version control, whatever it is (ATM-918): git in atm, a fake in a test.
impl DocumentRepository for atm_vcs::Vcs {
    fn in_repository(&self) -> bool {
        (**self).in_repository()
    }
    fn file_stamp(&self, relative: &str) -> Option<(u64, u128)> {
        (**self).file_stamp(relative)
    }
    fn ignored(&self, relative: &str) -> bool {
        (**self).ignored(relative)
    }
    fn read_file(&self, relative: &str) -> Result<Vec<u8>> {
        (**self).read_file(relative)
    }
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>> {
        (**self).read_file_start(relative, limit)
    }
    fn tracked(&self, relative: &str) -> Option<bool> {
        (**self).tracked(relative)
    }
    fn head(&self) -> Option<String> {
        (**self).head()
    }
    fn submodule_of(&self, relative: &str) -> Option<Value> {
        (**self).submodule_of(relative)
    }
    fn resolve(&self, rev: &Rev) -> Option<String> {
        (**self).resolve(rev)
    }
    fn resolve_tree(&self, rev: &Rev) -> Option<String> {
        (**self).resolve_tree(rev)
    }
    fn in_submodule(&self, relative: &str) -> Option<(Self, String)> {
        (**self).in_submodule(relative)
    }
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, String)> {
        (**self).blob_in(object, relative)
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        (**self).blob_bytes(blob)
    }
    fn listed_files(&self) -> Option<Listing> {
        (**self).listed_files()
    }
    fn submodule_at(&self, folder: &str) -> Option<Self> {
        (**self).submodule_at(folder)
    }
}

impl DocumentRepository for GitVcs {
    fn in_repository(&self) -> bool {
        GitVcs::in_repository(self)
    }
    fn file_stamp(&self, relative: &str) -> Option<(u64, u128)> {
        GitVcs::file_stamp(self, relative)
    }
    fn ignored(&self, relative: &str) -> bool {
        GitVcs::ignored(self, relative)
    }
    fn read_file(&self, relative: &str) -> Result<Vec<u8>> {
        GitVcs::read_file(self, relative)
    }
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>> {
        GitVcs::read_file_start(self, relative, limit)
    }
    fn tracked(&self, relative: &str) -> Option<bool> {
        GitVcs::tracked(self, relative)
    }
    fn head(&self) -> Option<String> {
        GitVcs::head(self)
    }
    fn submodule_of(&self, relative: &str) -> Option<Value> {
        GitVcs::submodule_of(self, relative)
    }
    fn resolve(&self, rev: &Rev) -> Option<String> {
        GitVcs::resolve(self, rev)
    }
    fn resolve_tree(&self, rev: &Rev) -> Option<String> {
        GitVcs::resolve_tree(self, rev)
    }
    fn in_submodule(&self, relative: &str) -> Option<(Self, String)> {
        GitVcs::in_submodule(self, relative)
    }
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, String)> {
        GitVcs::blob_in(self, object, relative)
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        GitVcs::blob_bytes(self, blob)
    }
    fn listed_files(&self) -> Option<Listing> {
        GitVcs::listed_files(self)
    }
    fn submodule_at(&self, folder: &str) -> Option<Self> {
        GitVcs::submodule_at(self, folder)
    }
}
