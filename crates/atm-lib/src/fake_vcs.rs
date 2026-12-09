//! A version control for atm-lib's unit tests (ATM-918), given to a project with [`crate::project::Project::with_vcs`]:
//! a working copy and commits held in memory, diffs and trees answered from what a test set, every commit asked of it
//! recorded. What a test doesn't set answers as an empty repository does.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use atm_common::{Error, Result};
use atm_vcs::{Diff, ListedFile, Listing, Rev, Vcs, VersionControl};
use serde_json::Value;

/// A full object ID made from `name`: the fake's commits and trees.
pub(crate) fn id(name: &str) -> String {
    atm_common::sha1::sha1_hex(name.as_bytes())
}

/// What the fake holds and what it was asked: a test sets the first, reads the second.
#[derive(Debug, Default)]
pub(crate) struct FakeVcsState {
    pub(crate) not_a_repository: bool,
    pub(crate) head: Option<String>,
    /// The working copy's files
    pub(crate) files: HashMap<String, Vec<u8>>,
    pub(crate) tracked: Vec<String>,
    pub(crate) ignored: Vec<String>,
    /// Commits by name (a branch, a tag) to their SHA
    pub(crate) names: HashMap<String, String>,
    /// Commit messages by SHA; a commit here is in `HEAD`'s history
    pub(crate) messages: HashMap<String, String>,
    /// `diff_range`'s answers, by (base, head); `diff_working`'s by base
    pub(crate) ranges: HashMap<(String, String), Diff>,
    pub(crate) working: HashMap<String, Diff>,
    pub(crate) remote: Option<String>,
    /// The commits made through it: (files, message)
    pub(crate) committed: Vec<(Vec<String>, String)>,
}

/// The fake, shared: clone it to keep a hold of what it was asked after giving it to a project.
#[derive(Debug, Clone, Default)]
pub(crate) struct FakeVcs(pub(crate) Arc<Mutex<FakeVcsState>>);

impl FakeVcs {
    /// A repository at commit `head`, with `files` in its working copy, all tracked.
    pub(crate) fn at(head: &str, files: &[(&str, &str)]) -> Self {
        let fake = Self::default();
        {
            let mut s = fake.state();
            s.head = Some(id(head));
            s.names.insert("HEAD".into(), id(head));
            s.names.insert(head.into(), id(head));
            s.messages.insert(id(head), head.into());
            for (path, text) in files {
                s.files.insert((*path).into(), text.as_bytes().to_vec());
                s.tracked.push((*path).into());
            }
        }
        fake
    }

    pub(crate) fn state(&self) -> std::sync::MutexGuard<'_, FakeVcsState> {
        self.0.lock().expect("the fake's lock")
    }

    /// The handle a project holds.
    pub(crate) fn handle(&self) -> Vcs {
        Vcs::new(Arc::new(self.clone()))
    }
}

impl VersionControl for FakeVcs {
    fn in_repository(&self) -> bool {
        !self.state().not_a_repository
    }
    fn shown_folder(&self) -> Option<&str> {
        None
    }
    fn submodule_at(&self, _: &str) -> Option<Vcs> {
        None
    }
    fn submodule_containing(&self, _: &Path) -> Option<String> {
        None
    }
    fn in_submodule(&self, _: &str) -> Option<(Vcs, String)> {
        None
    }
    fn submodule_of(&self, _: &str) -> Option<Value> {
        None
    }
    fn file_stamp(&self, relative: &str) -> Option<(u64, u128)> {
        self.state()
            .files
            .get(relative)
            .map(|d| (d.len() as u64, 0))
    }
    fn read_file(&self, relative: &str) -> Result<Vec<u8>> {
        self.state()
            .files
            .get(relative)
            .cloned()
            .ok_or_else(|| Error::NotFound(relative.into()))
    }
    fn read_file_start(&self, relative: &str, limit: usize) -> Option<Vec<u8>> {
        let s = self.state();
        let data = s.files.get(relative)?;
        Some(data[..data.len().min(limit)].to_vec())
    }
    fn ignored(&self, relative: &str) -> bool {
        self.state().ignored.iter().any(|i| i == relative)
    }
    fn any_not_ignored(&self, relative: &[String]) -> bool {
        relative.iter().any(|r| !self.ignored(r))
    }
    fn tracked(&self, relative: &str) -> Option<bool> {
        Some(self.state().tracked.iter().any(|t| t == relative))
    }
    fn working_state(&self) -> Option<String> {
        let s = self.state();
        let mut files: Vec<_> = s.files.iter().collect();
        files.sort();
        Some(format!("{:?} {files:?}", s.head))
    }
    fn listed_files(&self) -> Option<Listing> {
        let s = self.state();
        let mut files: Vec<ListedFile> = s
            .files
            .keys()
            .filter(|p| !s.ignored.contains(p))
            .map(|p| ListedFile {
                path: p.clone(),
                tracked: s.tracked.contains(p),
            })
            .collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Some(Listing {
            files,
            submodules: Vec::new(),
        })
    }
    fn paths(&self, files: &[String], _: Option<&Path>) -> Result<Vec<String>> {
        match files
            .iter()
            .find(|f| f.starts_with("../") || f.starts_with('/'))
        {
            Some(outside) => Err(Error::Invalid(format!(
                "{outside} is outside the repository"
            ))),
            None => Ok(files.to_vec()),
        }
    }
    fn changes_under(&self, folders: &[String], _: Option<&Path>) -> Result<Vec<String>> {
        let s = self.state();
        let mut found: Vec<String> = s
            .files
            .keys()
            .filter(|p| folders.iter().any(|f| p.starts_with(&format!("{f}/"))))
            .cloned()
            .collect();
        found.sort();
        Ok(found)
    }
    fn commit(&self, files: &[String], message: &str) -> Result<String> {
        let mut s = self.state();
        let sha = id(&format!("commit {}", s.committed.len()));
        s.committed.push((files.to_vec(), message.into()));
        s.messages.insert(sha.clone(), message.into());
        s.head = Some(sha.clone());
        Ok(sha)
    }
    fn remote_url(&self) -> Option<String> {
        self.state().remote.clone()
    }
    fn head(&self) -> Option<String> {
        self.state().head.clone()
    }
    fn resolve(&self, rev: &Rev) -> Option<String> {
        let s = self.state();
        s.names.get(rev.as_str()).cloned().or_else(|| {
            s.messages
                .contains_key(rev.as_str())
                .then(|| rev.to_string())
        })
    }
    fn resolve_tree(&self, _: &Rev) -> Option<String> {
        None
    }
    fn in_history(&self, sha: &Rev) -> bool {
        self.state().messages.contains_key(sha.as_str())
    }
    fn message(&self, sha: &Rev) -> Result<String> {
        self.state()
            .messages
            .get(sha.as_str())
            .cloned()
            .ok_or_else(|| Error::NotFound(sha.to_string()))
    }
    fn commits_between(&self, _: &Rev, _: &Rev) -> Result<Vec<(String, String)>> {
        Ok(Vec::new())
    }
    fn blob_in(&self, _: &Rev, _: &str) -> Option<(u64, String)> {
        None
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        Err(Error::NotFound(blob.to_string()))
    }
    fn gitlink_in(&self, _: &Rev, _: &str) -> Option<String> {
        None
    }
    fn diff_range(&self, base: &Rev, head: &Rev, _: &[&str]) -> Result<Diff> {
        Ok(self
            .state()
            .ranges
            .get(&(base.to_string(), head.to_string()))
            .cloned()
            .unwrap_or_default())
    }
    fn diff_working(&self, base: &Rev, _: &[&str]) -> Result<Diff> {
        Ok(self
            .state()
            .working
            .get(base.as_str())
            .cloned()
            .unwrap_or_default())
    }
    fn diff_files(&self, paths: &[String]) -> Result<Diff> {
        let s = self.state();
        let patch = paths
            .iter()
            .map(|path| {
                s.files
                    .get(path)
                    .map(|text| format!("+++ b/{path}\n{}", String::from_utf8_lossy(text)))
                    .ok_or_else(|| Error::NotFound(format!("{path}: no such file")))
            })
            .collect::<Result<String>>()?;
        Ok(Diff {
            patch,
            files: Vec::new(),
        })
    }
    fn diff_between(&self, from: &Rev, to: &Rev, _: &[String], _: &[&str]) -> Result<Diff> {
        Ok(Diff {
            patch: format!("{from}..{to}"),
            files: Vec::new(),
        })
    }
    fn diff_trees(&self, _: &Rev, _: &Rev, _: &[String]) -> Result<String> {
        Ok(String::new())
    }
    fn empty_tree(&self) -> Result<String> {
        Ok(id("empty tree"))
    }
    fn tree_of(&self, commit: &Rev) -> Result<String> {
        Ok(id(&format!("tree {commit}")))
    }
    fn tree_after(&self, base: Option<&Rev>, patch: &str, _: &[String]) -> Result<String> {
        Ok(id(&format!("{base:?} + {patch}")))
    }
    fn file_in(&self, _: &Rev, _: &str) -> Option<String> {
        None
    }
}
