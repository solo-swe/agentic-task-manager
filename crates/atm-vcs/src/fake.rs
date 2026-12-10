//! A repository for other crates' unit tests (ATM-918): files in a working copy and in commits, held in memory, with
//! what git would say of each (ignored, tracked, its submodule); [`FakeRepository::handle`] is a mock version control
//! answering from them. atm-docs' tests read files through it, atm-api's routes' fixtures serve them.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

use atm_common::document::DocumentSubmodule;
use atm_common::{Error, FileStamp, Result};

use crate::{
    ChangedFile, Diff, ListedFile, ListedSubmodule, Listing, MockVersionControl, Rev, Vcs,
};

/// A full object ID made from `name`.
#[must_use]
pub fn id(name: &str) -> String {
    atm_common::sha1::sha1_hex(name.as_bytes())
}

/// A file of the working copy: its bytes, mtime (seconds) and what git says of it.
#[derive(Debug, Clone, Default)]
pub struct WorkingFile {
    pub data: Vec<u8>,
    pub modified: u64,
    pub tracked: bool,
    pub ignored: bool,
    /// Reached through a symbolic link, or not a regular file: git has it, the viewer doesn't read it
    pub not_regular: bool,
}

#[derive(Debug, Clone, Default)]
pub struct FakeRepository {
    pub not_a_repository: bool,
    pub head: Option<String>,
    pub working: HashMap<String, WorkingFile>,
    /// Commits by SHA, each its files
    pub commits: HashMap<String, HashMap<String, Vec<u8>>>,
    /// Revision names (a tag, `HEAD`) to their commits' SHAs
    pub names: HashMap<String, String>,
    /// Trees by their object ID, each its files
    pub trees: HashMap<String, HashMap<String, Vec<u8>>>,
    /// Submodules by folder: checked out ones are repositories of their own
    pub submodules: Vec<(String, Option<FakeRepository>)>,
    /// The trees made from a patch (a review's round of files): each its patch, shared by every handle
    made: Arc<Mutex<HashMap<String, String>>>,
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
                        WorkingFile {
                            data: text.as_bytes().to_vec(),
                            modified: 1_777_622_400,
                            tracked: true,
                            ..WorkingFile::default()
                        },
                    )
                })
                .collect(),
            ..Self::default()
        }
    }

    /// The working copy's file `path`, made empty when it isn't there.
    pub fn file(&mut self, path: &str) -> &mut WorkingFile {
        self.working.entry(path.to_owned()).or_default()
    }

    /// A commit named `name` (its SHA is `id(name)`) holding `files`.
    pub fn commit(&mut self, name: &str, files: &[(&str, &[u8])]) {
        self.commits.insert(
            id(name),
            files
                .iter()
                .map(|(p, d)| ((*p).to_owned(), d.to_vec()))
                .collect(),
        );
        self.names.insert(name.to_owned(), id(name));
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

impl FakeRepository {
    /// The version control the viewer reads it through: a mock answering from what it holds.
    #[must_use]
    pub fn handle(&self) -> Vcs {
        let mut git = MockVersionControl::new();
        let held = self.clone();
        let it = held.clone();
        git.expect_in_repository()
            .returning(move || it.in_repository());
        let it = held.clone();
        git.expect_file_stamp().returning(move |p| it.file_stamp(p));
        let it = held.clone();
        git.expect_ignored().returning(move |p| it.ignored(p));
        let it = held.clone();
        git.expect_read_file().returning(move |p| it.read_file(p));
        let it = held.clone();
        git.expect_read_file_start()
            .returning(move |p, limit| it.read_file_start(p, limit));
        let it = held.clone();
        git.expect_tracked().returning(move |p| Some(it.tracked(p)));
        git.expect_head().return_const(held.head.clone());
        let it = held.clone();
        git.expect_submodule_of()
            .returning(move |p| it.submodule_of(p));
        let it = held.clone();
        git.expect_resolve().returning(move |rev| it.resolve(rev));
        let it = held.clone();
        git.expect_resolve_tree()
            .returning(move |rev| it.resolve_tree(rev));
        let it = held.clone();
        git.expect_in_submodule().returning(move |p| {
            it.in_submodule(p)
                .map(|(sub, inside)| (sub.handle(), inside))
        });
        let it = held.clone();
        git.expect_blob_in()
            .returning(move |object, p| it.blob_in(object, p));
        let it = held.clone();
        git.expect_blob_bytes()
            .returning(move |blob| it.blob_bytes(blob));
        let it = held.clone();
        git.expect_listed_files()
            .returning(move || it.listed_files());
        let it = held.clone();
        git.expect_submodule_at()
            .returning(move |folder| it.submodule_at(folder).map(|s| s.handle()));
        // A review of files: its paths, its diff, the tree it makes, what it is seen against
        git.expect_shown_folder().return_const(None);
        git.expect_remote_url().return_const(None);
        git.expect_paths().returning(|files, _| paths(files));
        let it = held.clone();
        git.expect_diff_files().returning(move |p| it.diff_files(p));
        let it = held.clone();
        git.expect_diff_working()
            .returning(move |base, _| Ok(it.diff_working(base)));
        let it = held.clone();
        git.expect_tree_after()
            .returning(move |_, patch, _| Ok(it.tree_after(patch)));
        git.expect_empty_tree().returning(|| Ok(id("empty tree")));
        let it = held.clone();
        git.expect_diff_between()
            .returning(move |_, after, _, _| Ok(it.diff_to(after)));
        git.expect_working_state()
            .returning(move || held.working_state());
        Vcs::new(Arc::new(git))
    }

    fn in_repository(&self) -> bool {
        !self.not_a_repository
    }
    fn file_stamp(&self, relative: &str) -> Option<FileStamp> {
        let file = self.working.get(relative).filter(|f| !f.not_regular)?;
        Some(FileStamp {
            size: file.data.len() as u64,
            modified: u128::from(file.modified) * 1_000_000_000,
        })
    }
    fn ignored(&self, relative: &str) -> bool {
        self.working.get(relative).is_some_and(|f| f.ignored)
    }
    fn read_file(&self, relative: &str) -> Result<Vec<u8>> {
        self.working
            .get(relative)
            .map(|f| f.data.clone())
            .ok_or_else(|| Error::NotFound(relative.to_owned()))
    }
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>> {
        let data = &self.working.get(relative)?.data;
        Some(data[..data.len().min(limit)].to_vec())
    }
    fn tracked(&self, relative: &str) -> bool {
        self.working.get(relative).is_some_and(|f| f.tracked)
    }
    fn submodule_of(&self, relative: &str) -> Option<DocumentSubmodule> {
        self.submodule_part(relative)
            .map(|(folder, _)| DocumentSubmodule {
                path: folder.to_owned(),
                commit: Some(id(folder)),
                repository: None,
            })
    }
    fn resolve(&self, rev: &Rev) -> Option<String> {
        let name = rev.as_str();
        if (name == "HEAD" && !self.names.contains_key(name)) || self.head.as_deref() == Some(name)
        {
            return self.head.clone();
        }
        self.names
            .get(name)
            .cloned()
            .or_else(|| self.commits.contains_key(name).then(|| name.to_owned()))
    }
    fn resolve_tree(&self, rev: &Rev) -> Option<String> {
        self.trees
            .contains_key(rev.as_str())
            .then(|| rev.as_str().to_owned())
    }
    fn in_submodule(&self, relative: &str) -> Option<(FakeRepository, String)> {
        let (folder, inside) = self.submodule_part(relative)?;
        let sub = self
            .submodules
            .iter()
            .find(|(f, _)| f == folder)?
            .1
            .clone()?;
        Some((sub, inside))
    }
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, String)> {
        let files = self
            .commits
            .get(object.as_str())
            .or_else(|| self.trees.get(object.as_str()))?;
        let data = files.get(relative)?;
        Some((
            data.len() as u64,
            id(&format!("blob {}", String::from_utf8_lossy(data))),
        ))
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        self.commits
            .values()
            .chain(self.trees.values())
            .flat_map(HashMap::values)
            .find(|data| id(&format!("blob {}", String::from_utf8_lossy(data))) == blob.as_str())
            .cloned()
            .ok_or_else(|| Error::NotFound(blob.to_string()))
    }
    fn listed_files(&self) -> Option<Listing> {
        if self.not_a_repository {
            return None;
        }
        let mut files: Vec<ListedFile> = self
            .working
            .iter()
            .filter(|(_, f)| !f.ignored)
            .map(|(path, f)| ListedFile {
                path: path.clone(),
                tracked: f.tracked,
            })
            .collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Some(Listing {
            files,
            submodules: self
                .submodules
                .iter()
                .map(|(path, sub)| ListedSubmodule {
                    path: path.clone(),
                    checked_out: sub.is_some(),
                })
                .collect(),
        })
    }
    fn submodule_at(&self, folder: &str) -> Option<FakeRepository> {
        self.submodules
            .iter()
            .find(|(f, _)| f == folder)
            .and_then(|(_, sub)| sub.clone())
    }
    /// The working copy's files, each added whole: git's patch of them, as `git diff --no-index /dev/null` makes it.
    fn diff_files(&self, paths: &[String]) -> Result<Diff> {
        let mut diff = Diff::default();
        for path in paths {
            let file = self
                .working
                .get(path)
                .ok_or_else(|| Error::NotFound(format!("{path}: not in the working copy")))?;
            added(&mut diff, path, &file.data);
        }
        Ok(diff)
    }
    /// The working copy's files that `base`'s commit doesn't have as they are now, each as added whole (the fake keeps
    /// no history to diff a line against).
    fn diff_working(&self, base: &Rev) -> Diff {
        let had = self.commits.get(base.as_str());
        let mut paths: Vec<&String> = self
            .working
            .iter()
            .filter(|(path, f)| !f.ignored && had.and_then(|h| h.get(*path)) != Some(&f.data))
            .map(|(path, _)| path)
            .collect();
        paths.sort();
        let mut diff = Diff::default();
        for path in paths {
            added(&mut diff, path, &self.working[path].data);
        }
        diff
    }
    fn tree_after(&self, patch: &str) -> String {
        let tree = id(&format!("tree {patch}"));
        self.made
            .lock()
            .expect("the trees made")
            .insert(tree.clone(), patch.to_owned());
        tree
    }
    /// From the empty tree (or anything else) to a tree made from a patch: that patch; to any other, nothing.
    fn diff_to(&self, after: &Rev) -> Diff {
        let made = self.made.lock().expect("the trees made");
        let Some(patch) = made.get(after.as_str()) else {
            return Diff::default();
        };
        let files = patch
            .lines()
            .filter_map(|l| l.strip_prefix("+++ b/"))
            .map(|path| ChangedFile {
                path: path.to_owned(),
                status: 'A',
                from: None,
                binary: false,
            })
            .collect();
        Diff {
            patch: patch.clone(),
            files,
        }
    }
    /// What the working copy is now: `HEAD` and each file's path, size and time.
    fn working_state(&self) -> Option<String> {
        if self.not_a_repository {
            return None;
        }
        let mut files: Vec<String> = self
            .working
            .iter()
            .map(|(path, f)| format!("{path} {}:{}", f.data.len(), f.modified))
            .collect();
        files.sort();
        Some(format!("{:?}\n{}", self.head, files.join("\n")))
    }
}

/// `path`, holding `data`, added to `diff` whole.
fn added(diff: &mut Diff, path: &str, data: &[u8]) {
    let text = String::from_utf8_lossy(data);
    let lines: Vec<&str> = text.lines().collect();
    let _ = write!(
        diff.patch,
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{} @@\n",
        lines.len()
    );
    for line in lines {
        let _ = writeln!(diff.patch, "+{line}");
    }
    diff.files.push(ChangedFile {
        path: path.to_owned(),
        status: 'A',
        from: None,
        binary: false,
    });
}

/// Paths named from the project's root, `./` dropped; one outside it refused.
fn paths(files: &[String]) -> Result<Vec<String>> {
    files
        .iter()
        .map(|f| {
            if f.starts_with("../") || f.starts_with('/') {
                Err(Error::Invalid(format!("{f} is outside the repository")))
            } else {
                Ok(f.trim_start_matches("./").to_owned())
            }
        })
        .collect()
}
