//! A repository for other crates' unit tests (ATM-918, ATM-921): held in memory, with what git would say of it. Its
//! working copy (each file's bytes, time, and whether git tracks or ignores it), its commits (each its files, message
//! and parent; `HEAD`'s history is its parents'), its revision names, trees, submodules and remote. Its
//! [`FakeRepository::handle`] is a version control answering from what it holds, as git would: a diff is worked out
//! from the files ([`patch`]), a patch applied to a tree is refused where it doesn't fit, a commit made through it
//! moves its `HEAD`. Every handle shares the trees and commits made through any of them.

mod blame;
mod changes;
pub mod patch;
mod range_comparison;
mod version_control;

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use atm_common::ObjectId;

use patch::Files;

use crate::Vcs;

/// A full object ID made from `name`.
///
/// # Panics
/// Never: a SHA-1's hex digest is a full object ID.
#[must_use]
pub fn id(name: &str) -> ObjectId {
    ObjectId::parse(&atm_common::sha1::sha1_hex(name.as_bytes()))
        .expect("a SHA-1 is an object's ID")
}

/// The ID of the tree of the commit `sha`.
#[must_use]
pub fn tree_id(sha: &ObjectId) -> ObjectId {
    id(&format!("tree {sha}"))
}

/// A file of the working copy: its bytes, mtime (seconds) and what git says of it.
#[derive(Debug, Clone, Default)]
pub struct WorkingCopyFile {
    pub data: Vec<u8>,
    pub modified: u64,
    pub tracked: bool,
    pub ignored: bool,
    /// Reached through a symbolic link, or not a regular file: git has it, the viewer doesn't read it
    pub not_regular: bool,
}

/// A commit the repository holds: its files, its submodules' pointers, its message and the commit before it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RepositoryCommit {
    pub files: Files,
    /// Its tree's submodule entries: each folder and the commit it points to
    pub submodules: BTreeMap<String, ObjectId>,
    pub message: String,
    pub parent: Option<ObjectId>,
    /// A merge's second parent: the tip of the branch merged in
    pub merged: Option<ObjectId>,
    /// Who wrote it, and when; none where the test doesn't say
    pub author: Option<crate::CommitAuthor>,
}

/// An entry of the handles' log of commits: a commit one made, its ID, the files it named and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitLogEntry {
    pub sha: ObjectId,
    pub files: Vec<atm_common::ProjectPath>,
    pub message: String,
}

/// What the handles of one repository wrote, shared by all of them: the trees a patch was applied to, the commits.
#[derive(Debug, Default)]
struct HandleLog {
    trees: HashMap<ObjectId, Files>,
    commits: Vec<CommitLogEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct FakeRepository {
    pub not_a_repository: bool,
    /// What `HEAD` is: a commit's ID, or one the repository holds no commit of (its history then empty)
    pub head: Option<ObjectId>,
    /// The branch checked out, among `names`: a commit made through a handle moves it with `HEAD`; none, detached
    pub checked_out: Option<String>,
    pub working: HashMap<String, WorkingCopyFile>,
    /// Commits by ID
    pub commits: HashMap<ObjectId, RepositoryCommit>,
    /// Revision names (a branch, a tag, `HEAD`) to their commits' IDs
    pub names: HashMap<String, ObjectId>,
    /// Trees by their object ID, each its files
    pub trees: HashMap<ObjectId, Files>,
    /// Submodules by folder: checked out ones are repositories of their own
    pub submodules: Vec<(String, Option<FakeRepository>)>,
    /// The folder a submodule's repository is shown at in the project; none for the project's own
    pub shown_folder: Option<String>,
    /// The `origin` remote's address
    pub remote: Option<String>,
    /// The origin's branches, each its tip, as a fetch finds them (one of the repository's commits)
    pub origin_branches: HashMap<String, ObjectId>,
    /// Which of `names` are local branches, as where a commit is (`commit_places`) reads them
    pub branches: Vec<String>,
    /// Which of `names` are tags (a release's)
    pub tags: Vec<String>,
    /// The person the working copy commits as
    pub user: Option<atm_common::Person>,
    /// A hook refusing every commit, with what it says
    pub refusing_hook: Option<String>,
    /// git can't list the commits between two (`commits_between` fails), though it has them
    pub unlisted_history: bool,
    /// The working copy's files that are there, with their size and time, but whose bytes can't be read (no
    /// permission)
    pub unreadable: Vec<String>,
    /// The commits kept under atm's names
    pub keeps: HashMap<crate::KeepName, ObjectId>,
    /// The folder of the clone's own data (a test's own folder); none: the clone has none to give
    pub data_folder: Option<std::path::PathBuf>,
    log: Arc<Mutex<HandleLog>>,
}

impl FakeRepository {
    /// A working copy of `files` (path, text), each tracked, modified at 2026-05-01T08:00:00Z; `HEAD` is `id("HEAD")`.
    #[must_use]
    pub fn with_files(files: &[(&str, &str)]) -> Self {
        Self {
            head: Some(id("HEAD")),
            working: files
                .iter()
                .map(|(path, text)| {
                    (
                        (*path).to_owned(),
                        WorkingCopyFile {
                            data: text.as_bytes().to_vec(),
                            modified: 1_777_622_400,
                            tracked: true,
                            ..WorkingCopyFile::default()
                        },
                    )
                })
                .collect(),
            ..Self::default()
        }
    }

    /// The working copy's file `path`, made empty when it isn't there.
    pub fn file(&mut self, path: &str) -> &mut WorkingCopyFile {
        self.working.entry(path.to_owned()).or_default()
    }

    /// A commit named `name` (its ID is `id(name)`) holding `files`, its message `name`, on no branch: `HEAD` stays.
    pub fn commit(&mut self, name: &str, files: &[(&str, &[u8])]) {
        self.commits.insert(
            id(name),
            RepositoryCommit {
                files: as_files(files),
                message: name.to_owned(),
                ..RepositoryCommit::default()
            },
        );
        self.names.insert(name.to_owned(), id(name));
    }

    /// A commit named `name` (its ID is `id(name)`) on `HEAD`, which moves to it: `HEAD`'s files with `files` changed
    /// (none: removed), with `message`. Its ID.
    pub fn commit_on_head(
        &mut self,
        name: &str,
        message: &str,
        files: &[(&str, Option<&[u8]>)],
    ) -> ObjectId {
        let parent = self.head_commit().cloned();
        let mut tree = self.head_files();
        for (path, data) in files {
            match data {
                Some(data) => tree.insert((*path).to_owned(), data.to_vec()),
                None => tree.remove(*path),
            };
        }
        let sha = id(name);
        self.commits.insert(
            sha.clone(),
            RepositoryCommit {
                files: tree,
                submodules: self.head_submodules(),
                message: message.to_owned(),
                parent,
                merged: None,
                author: None,
            },
        );
        self.names.insert(name.to_owned(), sha.clone());
        self.head = Some(sha.clone());
        sha
    }

    /// A commit named `name` on `HEAD`, which moves to it, pointing the submodule at `folder` to `to` (none: the
    /// submodule removed), its files and other submodules as `HEAD`'s. Its ID.
    pub fn point_submodule(&mut self, name: &str, folder: &str, to: Option<ObjectId>) -> ObjectId {
        let mut pointers = self.head_submodules();
        match to {
            Some(commit) => pointers.insert(folder.to_owned(), commit),
            None => pointers.remove(folder),
        };
        let sha = self.commit_on_head(name, name, &[]);
        if let Some(commit) = self.commits.get_mut(&sha) {
            commit.submodules = pointers;
        }
        sha
    }

    /// The commits its handles made, in order.
    #[must_use]
    pub fn commit_log(&self) -> Vec<CommitLogEntry> {
        self.log().commits.clone()
    }

    /// The version control that reads and writes it: what it holds now, with what every handle wrote.
    #[must_use]
    pub fn handle(&self) -> Vcs {
        Vcs::new(Arc::new(version_control::FakeGit::of(self.clone())))
    }

    fn log(&self) -> MutexGuard<'_, HandleLog> {
        self.log.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `HEAD`'s commit, when the repository holds it.
    fn head_commit(&self) -> Option<&ObjectId> {
        self.head
            .as_ref()
            .filter(|sha| self.commits.contains_key(*sha))
    }

    /// `HEAD`'s files: none without its commit.
    fn head_files(&self) -> Files {
        self.head_commit()
            .map(|sha| self.commits[sha].files.clone())
            .unwrap_or_default()
    }

    /// `HEAD`'s submodule pointers: none without its commit.
    fn head_submodules(&self) -> BTreeMap<String, ObjectId> {
        self.head_commit()
            .map(|sha| self.commits[sha].submodules.clone())
            .unwrap_or_default()
    }

    /// The commits `sha` has in its history, itself first.
    fn ancestors(&self, sha: &ObjectId) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = Vec::new();
        // A merge's other side is walked once its first parents' line is
        let mut sides = vec![sha.clone()];
        while let Some(side) = sides.pop() {
            let mut at = Some(side);
            while let Some(sha) = at.take() {
                let Some(commit) = self.commits.get(&sha).filter(|_| !out.contains(&sha)) else {
                    break;
                };
                at.clone_from(&commit.parent);
                sides.extend(commit.merged.clone());
                out.push(sha);
            }
        }
        out
    }

    /// The submodule a path is in, and the path in it.
    fn submodule_part(&self, relative: &str) -> Option<(&str, String)> {
        self.submodules.iter().find_map(|(folder, _)| {
            relative
                .strip_prefix(&format!("{folder}/"))
                .map(|inside| (folder.as_str(), inside.to_owned()))
        })
    }
}

fn as_files(files: &[(&str, &[u8])]) -> Files {
    files
        .iter()
        .map(|(p, d)| ((*p).to_owned(), d.to_vec()))
        .collect::<BTreeMap<_, _>>()
}

#[cfg(test)]
mod tests;
