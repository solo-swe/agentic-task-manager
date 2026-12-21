//! The fake repository as a version control: each question answered from what it holds, as git answers it; a commit
//! made through it moves its `HEAD`.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use atm_common::document::DocumentSubmodule;
use atm_common::{BranchName, Error, FileStamp, ObjectId, ProjectPath, Result};

use super::patch::{self, Files};
use super::range_comparison;
use super::{CommitLogEntry, FakeRepository, RepositoryCommit, blame, changes, id, tree_id};
use crate::{
    BlameLine, CommitAuthor, CommitPairing, CommitRange, Diff, DiffOptions, FileChange, Gitlink,
    KeepName, LineOrigin, LineRange, LineStep, ListedFile, ListedSubmodule, Listing, MergeTrial,
    Rev, ReverseBlameLine, Vcs, VersionControl, WHOLE_TREE,
};

/// The version control of a [`FakeRepository`].
#[derive(Debug)]
pub(super) struct FakeGit(Mutex<FakeRepository>);

impl FakeGit {
    pub(super) fn of(repository: FakeRepository) -> Self {
        Self(Mutex::new(repository))
    }

    fn repo(&self) -> MutexGuard<'_, FakeRepository> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The ID of the empty tree.
fn empty_tree() -> ObjectId {
    id("empty tree")
}

impl FakeRepository {
    /// The commit `rev` names: `HEAD`, a name, a commit's ID or an unambiguous start of one (four characters at
    /// least).
    fn resolve_commit(&self, rev: &str) -> Option<ObjectId> {
        // A branch by its full ref is its name
        if let Some(branch) = rev.strip_prefix("refs/heads/") {
            return self.names.get(branch).cloned();
        }
        if rev == "HEAD" && !self.names.contains_key(rev)
            || self.head.as_ref().is_some_and(|head| head == rev)
        {
            return self.head.clone();
        }
        if let Some(sha) = self.names.get(rev) {
            return Some(sha.clone());
        }
        if let Some((sha, _)) = self.commits.get_key_value(rev) {
            return Some(sha.clone());
        }
        let parent = rev.strip_suffix('^');
        if let Some(child) = parent.and_then(|c| self.resolve_commit(c)) {
            return self.commits.get(&child)?.parent.clone();
        }
        let started: Vec<&ObjectId> = self
            .commits
            .keys()
            .filter(|sha| rev.len() >= 4 && sha.as_str().starts_with(rev))
            .collect();
        match started.as_slice() {
            [one] => Some((*one).clone()),
            _ => None,
        }
    }

    /// The files of a commit or a tree `rev` names: none when it names neither.
    fn files_of(&self, rev: &str) -> Option<Files> {
        if empty_tree() == rev {
            return Some(Files::new());
        }
        if let Some(files) = self.trees.get(rev) {
            return Some(files.clone());
        }
        if let Some(files) = self.log().trees.get(rev) {
            return Some(files.clone());
        }
        if let Some(sha) = self.commits.keys().find(|sha| tree_id(sha) == rev) {
            return Some(self.commits[sha].files.clone());
        }
        let sha = self.resolve_commit(rev)?;
        match self.commits.get(&sha) {
            Some(commit) => Some(commit.files.clone()),
            // `HEAD` with no commit held: an empty history
            None => (self.head.as_ref() == Some(&sha)).then(Files::new),
        }
    }

    /// What a blame of `path` (as the project shows it) over `from..to` reads, refused as git refuses an end it hasn't
    /// or a path outside it.
    fn blame_ends(&self, from: &Rev, to: &Rev, path: &ProjectPath) -> Result<blame::BlameEnds> {
        let commit = |rev: &Rev| {
            self.resolve_commit(rev.as_str())
                .filter(|sha| self.commits.contains_key(sha))
                .ok_or_else(|| {
                    Error::failed(format!("git blame failed: fatal: bad revision '{rev}'"))
                })
        };
        let folder = self
            .shown_folder
            .as_deref()
            .map(ProjectPath::parse)
            .transpose()?;
        let inside = match &folder {
            Some(folder) => path
                .as_str()
                .strip_prefix(&format!("{folder}/"))
                .ok_or_else(|| Error::Invalid(format!("{path} isn't in this repository")))
                .and_then(ProjectPath::parse)?,
            None => path.clone(),
        };
        Ok(blame::BlameEnds {
            from: commit(from)?,
            to: commit(to)?,
            path: inside,
            folder,
        })
    }

    fn files_or_refuse(&self, rev: &Rev) -> Result<Files> {
        self.files_of(rev.as_str())
            .ok_or_else(|| Error::failed(format!("{rev} isn't a commit or a tree here")))
    }

    /// The working copy's files git sees: those it doesn't ignore.
    fn working_files(&self) -> Files {
        self.working
            .iter()
            .filter(|(_, f)| !f.ignored)
            .map(|(p, f)| (p.clone(), f.data.clone()))
            .collect()
    }
}

/// `files` but those in the folders `leave_out`.
fn without(mut files: Files, leave_out: &[&str]) -> Files {
    files.retain(|p, _| !patch::left_out(p, leave_out));
    files
}

impl VersionControl for FakeGit {
    fn in_repository(&self) -> bool {
        !self.repo().not_a_repository
    }
    fn data_folder(&self) -> Option<std::path::PathBuf> {
        let repo = self.repo();
        (!repo.not_a_repository)
            .then(|| repo.data_folder.clone())
            .flatten()
    }
    fn shown_folder(&self) -> Option<String> {
        self.repo().shown_folder.clone()
    }
    /// As git's: its files shown from the project's root (`lib/a.rs`), under this one's own folder when it is a
    /// submodule too.
    fn submodule_at(&self, folder: &str) -> Option<Vcs> {
        let repo = self.repo();
        let (_, sub) = repo.submodules.iter().find(|(f, _)| f == folder)?;
        let mut sub = sub.clone()?;
        sub.shown_folder = Some(match &repo.shown_folder {
            Some(outer) => format!("{outer}/{folder}"),
            None => folder.to_owned(),
        });
        Some(sub.handle())
    }
    /// The fake has no folders on disk: no folder is in a submodule.
    fn submodule_containing(&self, _: &Path) -> Option<String> {
        None
    }
    fn in_submodule(&self, relative: &str) -> Option<(Vcs, String)> {
        let repo = self.repo();
        let (folder, inside) = repo.submodule_part(relative)?;
        let (_, sub) = repo.submodules.iter().find(|(f, _)| f == folder)?;
        Some((sub.as_ref()?.handle(), inside))
    }
    fn submodule_of(&self, relative: &ProjectPath) -> Option<DocumentSubmodule> {
        let repo = self.repo();
        let (folder, _) = repo.submodule_part(relative.as_str())?;
        Some(DocumentSubmodule {
            path: ProjectPath::parse(folder).ok()?,
            commit: Some(id(folder)),
            repository: None,
        })
    }
    fn file_stamp(&self, relative: &ProjectPath) -> Option<FileStamp> {
        let repo = self.repo();
        let file = repo
            .working
            .get(relative.as_str())
            .filter(|f| !f.not_regular)?;
        Some(FileStamp {
            size: file.data.len() as u64,
            modified: u128::from(file.modified) * 1_000_000_000,
        })
    }
    fn read_file(&self, relative: &ProjectPath) -> Result<Vec<u8>> {
        let repo = self.repo();
        if repo.unreadable.iter().any(|path| path == relative.as_str()) {
            return Err(Error::failed(format!("{relative} can't be read")));
        }
        repo.working
            .get(relative.as_str())
            .map(|f| f.data.clone())
            .ok_or_else(|| Error::NotFound(relative.to_string()))
    }
    fn read_file_start(&self, relative: &ProjectPath, limit: usize) -> Option<Vec<u8>> {
        let repo = self.repo();
        let data = &repo.working.get(relative.as_str())?.data;
        Some(data[..data.len().min(limit)].to_vec())
    }
    fn ignored(&self, relative: &ProjectPath) -> bool {
        self.repo()
            .working
            .get(relative.as_str())
            .is_some_and(|f| f.ignored)
    }
    fn any_not_ignored(&self, relative: &[ProjectPath]) -> bool {
        relative.iter().any(|p| !self.ignored(p))
    }
    fn tracked(&self, relative: &ProjectPath) -> Option<bool> {
        let repo = self.repo();
        Some(
            repo.working
                .get(relative.as_str())
                .is_some_and(|f| f.tracked)
                || repo.head_files().contains_key(relative.as_str()),
        )
    }
    /// What the working copy is now: `HEAD` and each file's path, size and time.
    fn working_state(&self) -> Option<String> {
        let repo = self.repo();
        if repo.not_a_repository {
            return None;
        }
        let mut files: Vec<String> = repo
            .working
            .iter()
            .map(|(path, f)| format!("{path} {}:{}", f.data.len(), f.modified))
            .collect();
        files.sort();
        Some(format!("{:?}\n{}", repo.head, files.join("\n")))
    }
    /// The files that differ from `HEAD`'s, outside the task folder, as its working-copy diff has them.
    fn uncommitted_files(&self) -> Option<Vec<ProjectPath>> {
        if self.repo().not_a_repository {
            return None;
        }
        let diff = self
            .diff_working(&Rev::head(), &[atm_common::TASK_DIR])
            .ok()?;
        Some(
            diff.files
                .into_iter()
                .filter_map(|f| ProjectPath::parse(&f.path).ok())
                .collect(),
        )
    }
    fn listed_files(&self) -> Option<Listing> {
        let repo = self.repo();
        if repo.not_a_repository {
            return None;
        }
        let mut files: Vec<ListedFile> = repo
            .working
            .iter()
            .filter(|(_, f)| !f.ignored)
            .filter_map(|(path, f)| {
                Some(ListedFile {
                    path: ProjectPath::parse(path).ok()?,
                    tracked: f.tracked,
                })
            })
            .collect();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Some(Listing {
            files,
            submodules: repo
                .submodules
                .iter()
                .filter_map(|(path, sub)| {
                    Some(ListedSubmodule {
                        path: ProjectPath::parse(path).ok()?,
                        checked_out: sub.is_some(),
                    })
                })
                .collect(),
        })
    }
    /// Paths named from the repository's root, `./` dropped: one outside it, one staging the whole tree, or one git
    /// neither has nor tracks, refused.
    fn paths(&self, files: &[String], _: Option<&Path>) -> Result<Vec<ProjectPath>> {
        let repo = self.repo();
        let head = repo.head_files();
        let mut picked: Vec<ProjectPath> = Vec::new();
        for name in files {
            if WHOLE_TREE.contains(&name.as_str()) || name.starts_with(':') {
                return Err(Error::Invalid(format!(
                    "atm vcs commit stages only the files you name; '{name}' would stage the whole tree"
                )));
            }
            if name.starts_with("../") || name.starts_with('/') {
                return Err(Error::Invalid(format!("{name} is outside the repository")));
            }
            let path = name.trim_start_matches("./").to_owned();
            if !repo.working.contains_key(&path) && !head.contains_key(&path) {
                return Err(Error::failed(format!(
                    "{name}: no such file, and git doesn't track it"
                )));
            }
            let path = ProjectPath::parse(&path)?;
            if !picked.contains(&path) {
                picked.push(path);
            }
        }
        Ok(picked)
    }
    /// Every change under each folder: the working copy's files git doesn't ignore that `HEAD` hasn't as they are, and
    /// those `HEAD` has that are gone.
    fn changes_under(&self, folders: &[String], _: Option<&Path>) -> Result<Vec<ProjectPath>> {
        let repo = self.repo();
        let (head, now) = (repo.head_files(), repo.working_files());
        let mut picked: Vec<ProjectPath> = Vec::new();
        for name in folders {
            let folder = name.trim_start_matches("./").trim_end_matches('/');
            if folder.is_empty()
                || folder == "."
                || folder.starts_with("..")
                || folder.starts_with('/')
            {
                return Err(Error::Invalid(format!(
                    "--dir {name}: name a folder inside the repository, not the repository itself or above it"
                )));
            }
            if patch::left_out(folder, &[atm_common::TASK_DIR]) {
                return Err(Error::Invalid(format!(
                    "--dir {name}: the task folder isn't committed this way (tasks.json goes with every commit)"
                )));
            }
            if now.contains_key(folder) {
                return Err(Error::Invalid(format!(
                    "--dir {name} is a file: name it with --file"
                )));
            }
            let under = |p: &&String| patch::left_out(p, &[folder]);
            let changed = now
                .iter()
                .filter(|(p, d)| head.get(*p) != Some(*d))
                .map(|(p, _)| p);
            let gone = head.keys().filter(|p| !now.contains_key(*p));
            let mut found: Vec<String> = changed.chain(gone).filter(under).cloned().collect();
            found.sort();
            if found.is_empty() {
                return Err(Error::failed(format!(
                    "--dir {name}: nothing changed under it"
                )));
            }
            for path in found {
                let path = ProjectPath::parse(&path)?;
                if !picked.contains(&path) {
                    picked.push(path);
                }
            }
        }
        Ok(picked)
    }
    /// A commit on `HEAD` of `HEAD`'s files with `files` as the working copy has them (one gone: removed); refused
    /// outside a repository and by a refusing hook.
    fn commit(&self, files: &[ProjectPath], message: &str) -> Result<ObjectId> {
        let mut repo = self.repo();
        if repo.not_a_repository {
            return Err(Error::failed("not a git repository"));
        }
        if let Some(said) = &repo.refusing_hook {
            return Err(Error::failed(said.clone()));
        }
        let parent = repo.head_commit().cloned();
        let mut tree = repo.head_files();
        for path in files {
            match repo.working.get_mut(path.as_str()) {
                Some(file) => {
                    file.tracked = true;
                    tree.insert(path.to_string(), file.data.clone());
                }
                None => {
                    tree.remove(path.as_str());
                }
            }
        }
        let sha = id(&format!("commit {parent:?} {message} {tree:?}"));
        let submodules = repo.head_submodules();
        repo.commits.insert(
            sha.clone(),
            RepositoryCommit {
                files: tree,
                submodules,
                message: message.to_owned(),
                parent,
                merged: None,
                author: None,
            },
        );
        repo.head = Some(sha.clone());
        if let Some(branch) = repo.checked_out.clone() {
            repo.names.insert(branch, sha.clone());
        }
        repo.log().commits.push(CommitLogEntry {
            sha: sha.clone(),
            files: files.to_vec(),
            message: message.to_owned(),
        });
        Ok(sha)
    }
    fn remote_url(&self) -> Option<String> {
        self.repo().remote.clone()
    }
    /// The origin's branch as [`FakeRepository::origin_branches`] has it, now its remote-tracking branch; no origin,
    /// or no such branch there, fails as git's fetch does
    fn fetch_branch(&self, branch: &atm_common::BranchName) -> Result<()> {
        let mut repo = self.repo();
        if repo.remote.is_none() {
            return Err(Error::failed(
                "fatal: 'origin' does not appear to be a git repository",
            ));
        }
        let tip = repo
            .origin_branches
            .get(branch.as_str())
            .cloned()
            .ok_or_else(|| Error::failed(format!("fatal: couldn't find remote ref {branch}")))?;
        repo.names
            .insert(Rev::remote_branch(branch).as_str().to_owned(), tip);
        Ok(())
    }
    fn default_base(&self) -> atm_common::BranchName {
        atm_common::BranchName::main()
    }
    fn user(&self) -> Option<atm_common::Person> {
        self.repo().user.clone()
    }
    fn head(&self) -> Option<ObjectId> {
        self.repo().head.clone()
    }
    fn resolve(&self, rev: &Rev) -> Option<ObjectId> {
        self.repo().resolve_commit(rev.as_str())
    }
    fn resolve_tree(&self, rev: &Rev) -> Option<ObjectId> {
        let repo = self.repo();
        let tree = ObjectId::parse(rev.as_str()).ok()?;
        (repo.trees.contains_key(&tree)
            || repo.log().trees.contains_key(&tree)
            || tree == empty_tree())
        .then_some(tree)
    }
    fn in_history(&self, sha: &Rev) -> bool {
        let repo = self.repo();
        repo.head
            .as_ref()
            .is_some_and(|head| repo.ancestors(head).iter().any(|a| a == sha.as_str()))
    }
    /// As git's `merge-base --is-ancestor`: a commit is in its own history; either not a commit held is git's failure.
    fn is_ancestor(&self, ancestor: &Rev, descendant: &Rev) -> Result<bool> {
        let repo = self.repo();
        let held = |rev: &Rev| {
            repo.resolve_commit(rev.as_str())
                .filter(|sha| repo.commits.contains_key(sha))
                .ok_or_else(|| {
                    Error::failed(format!(
                        "git merge-base failed: fatal: Not a valid commit name {rev}"
                    ))
                })
        };
        let (ancestor, descendant) = (held(ancestor)?, held(descendant)?);
        Ok(repo.ancestors(&descendant).contains(&ancestor))
    }
    /// As git's name-rev runs: of the names holding a commit, the one nearest it (fewest commits in its history,
    /// then by name); a commit not held is left out.
    fn commit_places(
        &self,
        commits: &[atm_common::CommitSha],
        base: &BranchName,
    ) -> Result<std::collections::HashMap<atm_common::CommitSha, crate::CommitPlace>> {
        let repo = self.repo();
        let nearest = |names: Vec<(&String, &ObjectId)>, commit: &ObjectId| {
            names
                .into_iter()
                .map(|(name, tip)| (repo.ancestors(tip), name))
                .filter(|(history, _)| history.contains(commit))
                .min_by(|(a, an), (b, bn)| a.len().cmp(&b.len()).then(an.cmp(bn)))
                .map(|(_, name)| name.clone())
        };
        let mut out = std::collections::HashMap::new();
        for given in commits {
            let Some(commit) = repo
                .resolve_commit(given.as_str())
                .filter(|sha| repo.commits.contains_key(sha))
            else {
                continue;
            };
            let branches = repo
                .names
                .iter()
                .filter(|(name, _)| repo.branches.contains(name))
                .collect();
            let tags = repo
                .names
                .iter()
                .filter(|(name, _)| repo.tags.contains(name))
                .collect();
            let in_base = [
                repo.names.get(base.as_str()),
                repo.origin_branches.get(base.as_str()),
            ]
            .into_iter()
            .flatten()
            .any(|tip| repo.ancestors(tip).contains(&commit));
            let place = crate::CommitPlace {
                branch: nearest(branches, &commit).and_then(|b| BranchName::parse(&b).ok()),
                in_base,
                release: nearest(tags, &commit).and_then(|t| atm_common::TagName::parse(&t).ok()),
            };
            out.insert(given.clone(), place);
        }
        Ok(out)
    }
    fn message(&self, sha: &Rev) -> Result<String> {
        let repo = self.repo();
        repo.resolve_commit(sha.as_str())
            .and_then(|sha| repo.commits.get(&sha))
            .map(|c| c.message.clone())
            .ok_or_else(|| Error::NotFound(sha.to_string()))
    }
    /// Its author, as the test recorded one; a commit with none can't say, as git can't for a commit it hasn't.
    fn author(&self, sha: &Rev) -> Result<CommitAuthor> {
        let repo = self.repo();
        repo.resolve_commit(sha.as_str())
            .and_then(|sha| repo.commits.get(&sha))
            .and_then(|c| c.author.clone())
            .ok_or_else(|| Error::NotFound(format!("{sha}'s author")))
    }
    /// The commits of `base..head`, oldest first, each with its message.
    fn commits_between(&self, base: &Rev, head: &Rev) -> Result<Vec<(ObjectId, String)>> {
        let repo = self.repo();
        if repo.unlisted_history {
            return Err(Error::failed("git log failed"));
        }
        let commit = |rev: &Rev| {
            repo.resolve_commit(rev.as_str())
                .filter(|sha| repo.commits.contains_key(sha))
                .ok_or_else(|| Error::failed(format!("{rev} isn't a commit")))
        };
        let (base, head) = (commit(base)?, commit(head)?);
        let in_base = repo.ancestors(&base);
        let mut out: Vec<(ObjectId, String)> = repo
            .ancestors(&head)
            .into_iter()
            .filter(|sha| !in_base.contains(sha))
            .map(|sha| {
                let message = repo.commits[&sha].message.trim().to_owned();
                (sha, message)
            })
            .collect();
        out.reverse();
        Ok(out)
    }
    fn first_commit_adding(&self, relative: &str) -> Option<ObjectId> {
        let repo = self.repo();
        let history = repo.ancestors(repo.head.as_ref()?);
        history.into_iter().rev().find(|sha| {
            let commit = &repo.commits[sha];
            commit.files.contains_key(relative)
                && !commit
                    .parent
                    .as_ref()
                    .and_then(|p| repo.commits.get(p))
                    .is_some_and(|p| p.files.contains_key(relative))
        })
    }
    fn blob_in(&self, object: &Rev, relative: &str) -> Option<(u64, ObjectId)> {
        let files = self.repo().files_of(object.as_str())?;
        let data = files.get(relative)?;
        Some((data.len() as u64, blob_id(data)))
    }
    fn blob_bytes(&self, blob: &Rev) -> Result<Vec<u8>> {
        let repo = self.repo();
        let patched = repo.log().trees.values().cloned().collect::<Vec<_>>();
        repo.commits
            .values()
            .map(|c| &c.files)
            .chain(repo.trees.values())
            .chain(patched.iter())
            .flat_map(Files::values)
            .find(|data| blob_id(data) == *blob.as_str())
            .cloned()
            .ok_or_else(|| Error::NotFound(blob.to_string()))
    }
    fn gitlink_in(&self, _: &Rev, relative: &str) -> Option<ObjectId> {
        let repo = self.repo();
        repo.submodules
            .iter()
            .any(|(folder, _)| folder == relative)
            .then(|| id(relative))
    }
    /// As git's `ls-tree -r`: the commit's submodule entries, by path; not a commit held is git's failure.
    fn submodules_at(&self, commit: &Rev) -> Result<Vec<Gitlink>> {
        let repo = self.repo();
        let Some(held) = repo
            .resolve_commit(commit.as_str())
            .and_then(|sha| repo.commits.get(&sha))
        else {
            // A tree made here (from a patch, or a commit's files) holds no submodule
            return match repo.files_of(commit.as_str()) {
                Some(_) => Ok(Vec::new()),
                None => Err(Error::failed(format!(
                    "git ls-tree failed: fatal: Not a valid object name {commit}^{{tree}}"
                ))),
            };
        };
        held.submodules
            .iter()
            .map(|(folder, sha)| {
                Ok(Gitlink {
                    path: ProjectPath::parse(folder)?,
                    commit: sha.clone(),
                })
            })
            .collect()
    }
    /// What the diff from one commit or tree to another did to each file, as `options` ask (`changes`' module says
    /// where that isn't git's); its submodules' pointers are not files.
    /// As git's: the path as the project shows it, and each origin's too, under a submodule's folder.
    fn blame(&self, from: &Rev, to: &Rev, path: &ProjectPath) -> Result<Vec<BlameLine>> {
        let repo = self.repo();
        let ends = repo.blame_ends(from, to, path)?;
        let mut lines = blame::blame(&repo.commits, &ends.from, &ends.to, &ends.path)?;
        for origin in lines.iter_mut().filter_map(|line| line.origin.as_mut()) {
            origin.path = ends.shown(&origin.path);
        }
        Ok(lines)
    }
    fn line_origins(&self, at: &Rev, path: &ProjectPath) -> Result<Vec<LineOrigin>> {
        let repo = self.repo();
        let ends = repo.blame_ends(at, at, path)?;
        let mut origins = blame::line_origins(&repo.commits, &ends.to, &ends.path)?;
        for origin in &mut origins {
            origin.path = ends.shown(&origin.path);
        }
        Ok(origins)
    }
    fn working_line_origins(&self, path: &ProjectPath) -> Result<Vec<Option<LineOrigin>>> {
        let working = self.read_file(path)?;
        let head = self.head();
        blame::working_line_origins(&self.repo().commits, head.as_ref(), path, &working)
    }
    fn blame_reverse(
        &self,
        from: &Rev,
        to: &Rev,
        path: &ProjectPath,
    ) -> Result<Vec<ReverseBlameLine>> {
        let repo = self.repo();
        let ends = repo.blame_ends(from, to, path)?;
        let mut lines = blame::blame_reverse(&repo.commits, &ends.from, &ends.to, &ends.path)?;
        for line in &mut lines {
            line.last.path = ends.shown(&line.last.path);
        }
        Ok(lines)
    }
    fn line_history(
        &self,
        from: Option<&Rev>,
        to: &Rev,
        path: &ProjectPath,
        lines: LineRange,
    ) -> Result<Vec<LineStep>> {
        let repo = self.repo();
        let ends = repo.blame_ends(from.unwrap_or(to), to, path)?;
        let from = from.map(|_| &ends.from);
        let mut steps = blame::line_history(&repo.commits, from, &ends.to, &ends.path, lines)?;
        for before in steps.iter_mut().filter_map(|step| step.before.as_mut()) {
            before.path = ends.shown(&before.path);
        }
        Ok(steps)
    }
    fn compare_ranges(&self, old: &CommitRange, new: &CommitRange) -> Result<Vec<CommitPairing>> {
        let old = self.commits_between(&old.base, &old.head)?;
        let new = self.commits_between(&new.base, &new.head)?;
        let repo = self.repo();
        let read = |range: &[(ObjectId, String)]| -> Vec<crate::range_comparison::RangeCommit> {
            range
                .iter()
                .map(|(sha, _)| range_comparison::range_commit(&repo.commits, sha))
                .collect()
        };
        Ok(crate::range_comparison::pair(&read(&old), &read(&new)))
    }
    /// As git's: a commit it hasn't is refused, and so is a name keeping another commit
    fn keep(&self, name: &KeepName, commit: &Rev) -> Result<ObjectId> {
        let sha = self
            .resolve(commit)
            .ok_or_else(|| Error::NotFound(format!("{commit} isn't a commit this clone has")))?;
        let mut repo = self.repo();
        let kept = repo
            .keeps
            .entry(name.clone())
            .or_insert_with(|| sha.clone());
        if *kept == sha {
            Ok(sha)
        } else {
            Err(Error::Conflict(format!(
                "{} keeps {kept}, not {sha}",
                name.git_ref()
            )))
        }
    }
    fn kept(&self, name: &KeepName) -> Option<ObjectId> {
        self.repo().keeps.get(name).cloned()
    }
    /// As git's `switch`: `HEAD` moves to the branch (made from `from` first), the files it doesn't change on the way
    /// follow it, and a change not committed is carried along, or refused where the branches' versions differ.
    fn switch_branch(&self, branch: &BranchName, from: Option<&BranchName>) -> Result<()> {
        let mut repo = self.repo();
        let exists = repo.names.contains_key(branch.as_str());
        let target = match from {
            Some(_) if exists => {
                return Err(Error::failed(format!(
                    "git switch failed: fatal: a branch named '{branch}' already exists"
                )));
            }
            Some(start) => repo.names.get(start.as_str()).cloned(),
            None => repo.names.get(branch.as_str()).cloned(),
        };
        let target = target.ok_or_else(|| {
            let name = from.unwrap_or(branch);
            Error::failed(format!(
                "git switch failed: fatal: invalid reference: {name}"
            ))
        })?;
        let (old, new) = (
            repo.head_files(),
            repo.files_of(target.as_str()).unwrap_or_default(),
        );
        let changed: Vec<String> = repo
            .working
            .iter()
            .filter(|(path, file)| file.tracked && old.get(*path) != Some(&file.data))
            .map(|(path, _)| path.clone())
            .collect();
        if let Some(path) = changed.iter().find(|path| old.get(*path) != new.get(*path)) {
            return Err(Error::failed(format!(
                "git switch failed: error: Your local changes to the following files would be overwritten by \
                 checkout:\n\t{path}"
            )));
        }
        for path in old.keys().chain(new.keys()) {
            if changed.contains(path) {
                continue;
            }
            match new.get(path) {
                Some(data) => {
                    let file = repo.file(path);
                    file.data.clone_from(data);
                    file.tracked = true;
                }
                None => {
                    repo.working.remove(path);
                }
            }
        }
        if from.is_some() {
            repo.names.insert(branch.to_string(), target.clone());
        }
        repo.head = Some(target);
        repo.checked_out = Some(branch.to_string());
        Ok(())
    }
    /// As git's `merge-base`: the first of `one`'s history that `other`'s holds.
    fn merge_base(&self, one: &Rev, other: &Rev) -> Option<ObjectId> {
        let repo = self.repo();
        let (one, other) = (
            repo.resolve_commit(one.as_str())?,
            repo.resolve_commit(other.as_str())?,
        );
        let theirs = repo.ancestors(&other);
        repo.ancestors(&one)
            .into_iter()
            .find(|sha| theirs.contains(sha))
    }
    /// As git's `merge-tree`: each file as the side that changed it from the merge base has it; a file both changed,
    /// differently, conflicts. A clean merge's tree is kept for [`VersionControl::land_merge`].
    fn merge_trial(&self, into: &BranchName, from: &BranchName) -> Result<MergeTrial> {
        let (ours, theirs) = (Rev::branch(into), Rev::branch(from));
        let tip = |branch: &BranchName, rev: &Rev| {
            self.resolve(rev)
                .ok_or_else(|| Error::NotFound(format!("{branch} isn't a branch here")))
        };
        let (our_tip, their_tip) = (tip(into, &ours)?, tip(from, &theirs)?);
        if self.is_ancestor(&theirs, &ours)? {
            return Ok(MergeTrial::Contained);
        }
        let base = self.merge_base(&ours, &theirs);
        let repo = self.repo();
        let files = |sha: Option<&ObjectId>| {
            sha.and_then(|sha| repo.files_of(sha.as_str()))
                .unwrap_or_default()
        };
        let (base, mine, other) = (
            files(base.as_ref()),
            files(Some(&our_tip)),
            files(Some(&their_tip)),
        );
        let mut merged = Files::new();
        let mut conflicted: Vec<ProjectPath> = Vec::new();
        let mut paths: Vec<&String> = mine.keys().chain(other.keys()).collect();
        paths.sort();
        paths.dedup();
        for path in paths {
            let (was, mine, other) = (base.get(path), mine.get(path), other.get(path));
            let kept = if mine == other || other == was {
                mine
            } else if mine == was {
                other
            } else {
                conflicted.push(ProjectPath::parse(path)?);
                continue;
            };
            if let Some(data) = kept {
                merged.insert(path.clone(), data.clone());
            }
        }
        if !conflicted.is_empty() {
            return Ok(MergeTrial::Conflicted { paths: conflicted });
        }
        let tree = id(&format!("merge {our_tip} {their_tip}"));
        repo.log().trees.insert(tree.clone(), merged);
        Ok(MergeTrial::Clean { tree })
    }
    /// As git's `commit-tree` and `update-ref`: a commit of `tree` on both tips, `into` moved to it.
    fn land_merge(
        &self,
        into: &BranchName,
        from: &BranchName,
        tree: &ObjectId,
        message: &str,
    ) -> Result<ObjectId> {
        let mut repo = self.repo();
        let tip = |branch: &BranchName| {
            repo.names
                .get(branch.as_str())
                .cloned()
                .ok_or_else(|| Error::NotFound(format!("{branch} isn't a branch here")))
        };
        let (ours, theirs) = (tip(into)?, tip(from)?);
        let files = repo.files_of(tree.as_str()).ok_or_else(|| {
            Error::failed(format!(
                "git commit-tree failed: fatal: {tree} is not a valid tree"
            ))
        })?;
        let sha = id(&format!("merge commit {ours} {theirs} {message}"));
        let submodules = repo
            .commits
            .get(&ours)
            .map(|commit| commit.submodules.clone())
            .unwrap_or_default();
        repo.commits.insert(
            sha.clone(),
            RepositoryCommit {
                files,
                submodules,
                message: message.to_owned(),
                parent: Some(ours),
                merged: Some(theirs),
                author: None,
            },
        );
        repo.names.insert(into.to_string(), sha.clone());
        if repo.checked_out.as_deref() == Some(into.as_str()) {
            repo.head = Some(sha.clone());
        }
        Ok(sha)
    }
    fn file_changes(&self, from: &Rev, to: &Rev, options: &DiffOptions) -> Result<Vec<FileChange>> {
        let repo = self.repo();
        // A submodule's, as git's: shown from the project's root
        let folder = repo
            .shown_folder
            .as_deref()
            .map(ProjectPath::parse)
            .transpose()?;
        changes::file_changes(
            &repo.files_or_refuse(from)?,
            &repo.files_or_refuse(to)?,
            *options,
        )
        .map(|changes| match &folder {
            Some(folder) => changes.into_iter().map(|c| c.under(folder)).collect(),
            None => changes,
        })
    }
    fn diff_range(&self, base: &Rev, head: &Rev, leave_out: &[&str]) -> Result<Diff> {
        let repo = self.repo();
        let commit = |rev: &Rev| {
            repo.resolve_commit(rev.as_str())
                .and_then(|sha| repo.files_of(sha.as_str()))
                .ok_or_else(|| Error::failed(format!("{rev} isn't a commit")))
        };
        Ok(patch::diff(
            &without(commit(base)?, leave_out),
            &without(commit(head)?, leave_out),
        ))
    }
    /// The working copy's changes against `base`, as if all were staged: new files git doesn't ignore included.
    fn diff_working(&self, base: &Rev, leave_out: &[&str]) -> Result<Diff> {
        let repo = self.repo();
        let before = repo
            .resolve_commit(base.as_str())
            .and_then(|sha| repo.files_of(sha.as_str()))
            .ok_or_else(|| Error::failed(format!("{base} isn't a commit")))?;
        Ok(patch::diff(
            &without(before, leave_out),
            &without(repo.working_files(), leave_out),
        ))
    }
    /// The working copy's files, each as added.
    fn diff_files(&self, paths: &[ProjectPath]) -> Result<Diff> {
        let repo = self.repo();
        let mut after = Files::new();
        for path in paths {
            let file = repo
                .working
                .get(path.as_str())
                .ok_or_else(|| Error::NotFound(format!("{path}: not in the working copy")))?;
            after.insert(path.to_string(), file.data.clone());
        }
        Ok(patch::diff(&Files::new(), &after))
    }
    fn diff_between(
        &self,
        from: &Rev,
        to: &Rev,
        only: &[String],
        leave_out: &[&str],
    ) -> Result<Diff> {
        let repo = self.repo();
        let pick = |files: Files| {
            if only.is_empty() {
                without(files, leave_out)
            } else {
                files
                    .into_iter()
                    .filter(|(p, _)| only.contains(p))
                    .collect()
            }
        };
        Ok(patch::diff(
            &pick(repo.files_or_refuse(from)?),
            &pick(repo.files_or_refuse(to)?),
        ))
    }
    fn diff_trees(&self, from: &Rev, to: &Rev, paths: &[String]) -> Result<String> {
        let repo = self.repo();
        let pick = |files: Files| -> Files {
            files
                .into_iter()
                .filter(|(p, _)| paths.is_empty() || paths.contains(p))
                .collect()
        };
        Ok(patch::diff(
            &pick(repo.files_or_refuse(from)?),
            &pick(repo.files_or_refuse(to)?),
        )
        .patch)
    }
    /// As [`Self::diff_trees`]: the fake's files are text, every byte in its patch.
    fn diff_trees_whole(&self, from: &Rev, to: &Rev) -> Result<String> {
        self.diff_trees(from, to, &[])
    }
    fn empty_tree(&self) -> Result<ObjectId> {
        Ok(empty_tree())
    }
    fn tree_of(&self, commit: &Rev) -> Result<ObjectId> {
        let repo = self.repo();
        repo.resolve_commit(commit.as_str())
            .filter(|sha| repo.commits.contains_key(sha))
            .map(|sha| tree_id(&sha))
            .ok_or_else(|| Error::failed(format!("{commit} isn't a commit")))
    }
    /// The tree `patch` makes of `base` (none: the empty tree), `skip` left out: refused where it doesn't apply.
    fn tree_after(&self, base: Option<&Rev>, patch: &str, skip: &[String]) -> Result<ObjectId> {
        let repo = self.repo();
        let before = match base {
            Some(base) => repo.files_or_refuse(base)?,
            None => Files::new(),
        };
        let after = patch::apply(&before, patch, skip)?;
        let tree = id(&format!("tree {after:?}"));
        repo.log().trees.insert(tree.clone(), after);
        Ok(tree)
    }
    /// `tree` with `paths` as `commit` has them (removed where it hasn't).
    fn tree_with(&self, tree: &Rev, commit: &Rev, paths: &[String]) -> Result<ObjectId> {
        let repo = self.repo();
        let mut files = repo.files_or_refuse(tree)?;
        let from = repo.files_or_refuse(commit)?;
        for path in paths {
            match from.get(path) {
                Some(data) => files.insert(path.clone(), data.clone()),
                None => files.remove(path),
            };
        }
        let id = id(&format!("tree {files:?}"));
        repo.log().trees.insert(id.clone(), files);
        Ok(id)
    }
    /// As git's: the path as the project shows it, none in a submodule's when it isn't under its folder.
    fn file_in(&self, tree: &Rev, path: &str) -> Option<String> {
        let repo = self.repo();
        let inside = match &repo.shown_folder {
            Some(folder) => path.strip_prefix(folder.as_str())?.strip_prefix('/')?,
            None => path,
        };
        let files = repo.files_of(tree.as_str())?;
        String::from_utf8(files.get(inside)?.clone()).ok()
    }
}

/// A blob's ID: made from its bytes.
fn blob_id(data: &[u8]) -> ObjectId {
    id(&format!("blob {}", String::from_utf8_lossy(data)))
}
