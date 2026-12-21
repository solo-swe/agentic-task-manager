//! The diffs a code review is made of (docs/code-review-design.md §3.3, §3.6, ATM-564): a commit range's, the working
//! tree's against a commit (uncommitted changes, new files included), and files as they are; and a round's files
//! rebuilt from its base and its diff, so two rounds compare without snapshots. Everything that needs an index uses a
//! temporary one (`GIT_INDEX_FILE`): the user's index and working tree are never touched.

use std::path::{Path, PathBuf};

use atm_common::{Error, ObjectId, Result};

use crate::{END_OF_OPTIONS, GitVcs, Rev};

mod changes;
pub use changes::{
    BinaryPatch, ChangeKind, FileChange, FileContent, Hunk, HunkLine, HunkSide, LineCount, LineEnd,
    LineKind, LineNumber,
};
mod options;
pub use options::{
    BinaryFiles, ContextLines, DiffAlgorithm, DiffOptions, RenameDetection, Similarity,
};

/// git's options for what `options` ask of a diff's files: how renames are found (both the list and the patch need
/// it, to pair the same files).
fn rename_option(options: DiffOptions) -> String {
    match options.renames {
        RenameDetection::Off => "--no-renames".to_owned(),
        RenameDetection::Similar(similarity) => {
            format!("--find-renames={}%", similarity.as_percent())
        }
    }
}

/// git's options for the rest of what `options` ask of a diff's patch: the algorithm, the context and binary files.
fn patch_options(options: DiffOptions) -> Vec<String> {
    let mut args = vec![
        format!("--diff-algorithm={}", options.algorithm.name()),
        format!("-U{}", options.context.0),
    ];
    if options.binary == BinaryFiles::Patched {
        args.push("--binary".to_owned());
    }
    args
}

/// `path` without Windows' extended prefix (`\\?\C:\…` is `C:\…`, `\\?\UNC\host\…` is `\\host\…`): git can't make a
/// file under a path in that form ("Invalid argument"), which canonicalize gives. Any other path as it is.
fn plain(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(share) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{share}"))
    } else if let Some(local) = text.strip_prefix(r"\\?\") {
        PathBuf::from(local)
    } else {
        path.to_path_buf()
    }
}

/// A file a diff changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    /// Its path, from the working copy's root (`/`-separated).
    pub path: String,
    /// `A` added, `M` modified, `D` deleted, `R` renamed.
    pub status: char,
    /// Where a renamed file was.
    pub from: Option<String>,
    /// A binary file: in the list, never in the patch.
    pub binary: bool,
}

/// A diff: git's patch (text files, three lines of context) and its files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Diff {
    /// The patch, as `git diff` prints it.
    pub patch: String,
    /// Its files, in git's order.
    pub files: Vec<ChangedFile>,
}

/// A pathspec of the whole working copy but `leave_out`'s folders; none when nothing is left out.
fn pathspec(leave_out: &[&str]) -> Vec<String> {
    if leave_out.is_empty() {
        return Vec::new();
    }
    let mut spec = vec!["--".to_string(), ".".to_string()];
    spec.extend(leave_out.iter().map(|p| format!(":(exclude){p}")));
    spec
}

/// The common options of every diff atm reads: renames found, no color or external diff tool, paths unquoted.
const DIFF: [&str; 5] = [
    "-c",
    "core.quotepath=off",
    "diff",
    "--no-color",
    "--no-ext-diff",
];

impl GitVcs {
    /// A revision as the commit's SHA: what reaches git as a diff's end (a [`Rev`] is never a name git could read as
    /// an option, whoever wrote it: the browser's write routes, ATM-572; a round's files, ATM-659).
    ///
    /// # Errors
    /// `NotFound` for one that names no commit.
    fn commit_sha(&self, revision: &Rev) -> Result<ObjectId> {
        self.resolve(revision)
            .ok_or_else(|| Error::NotFound(format!("{revision}: no such commit")))
    }

    /// A temporary index in the git folder, removed when `work` is done; `work` gets the environment that uses it.
    fn with_temporary_index<T>(
        &self,
        work: impl FnOnce(&[(&str, &Path)]) -> Result<T>,
    ) -> Result<T> {
        struct TempIndexFile(PathBuf);
        impl Drop for TempIndexFile {
            fn drop(&mut self) {
                let _ = std::fs::remove_file(&self.0);
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let name = format!("atm-review-index-{}-{nanos}", std::process::id());
        let answer = self.git_with(&["rev-parse", "--git-path", &name], &[], None)?;
        let answer = answer.trim();
        // git answers with `/` between the parts: joined part by part, as a root in Windows' extended form
        // (`\\?\C:\…`, which canonicalize gives) takes no `/`; an absolute answer (a worktree's) as it is
        let path = if Path::new(answer).is_absolute() {
            PathBuf::from(answer)
        } else {
            let mut path = plain(&self.root);
            path.extend(answer.split('/').filter(|part| !part.is_empty()));
            path
        };
        let removed = TempIndexFile(path);
        work(&[("GIT_INDEX_FILE", removed.0.as_path())])
    }

    /// The files of a diff (`args` select it, without the format options), binary ones marked; their paths as the
    /// project has them (a submodule's under its folder).
    fn changed_files(&self, args: &[&str], env: &[(&str, &Path)]) -> Result<Vec<ChangedFile>> {
        let with = |format: &[&str]| {
            let mut all: Vec<&str> = DIFF.to_vec();
            all.extend_from_slice(format);
            all.extend_from_slice(args);
            self.git_with(&all, env, None)
        };
        // NUL-separated (`-z`, ATM-670, audit R14): a path is as it is, never C-quoted for a tab or a quote in it
        let binary: Vec<String> = with(&["--numstat", "--no-renames", "-z"])?
            .split('\0')
            .filter_map(|record| record.strip_prefix("-\t-\t").map(str::to_string))
            .collect();
        let mut files = Vec::new();
        let listed = with(&["-M", "--name-status", "-z"])?;
        let mut fields = listed.split('\0').filter(|f| !f.is_empty());
        // Each change is its status, then its path; a rename or a copy, its old path and its new one
        while let Some(code) = fields.next() {
            let status = code.chars().next().unwrap_or('M');
            let (from, path) = if matches!(status, 'R' | 'C') {
                match (fields.next(), fields.next()) {
                    (Some(from), Some(to)) => (Some(from.to_string()), to.to_string()),
                    _ => break,
                }
            } else {
                match fields.next() {
                    Some(path) => (None, path.to_string()),
                    None => break,
                }
            };
            files.push(ChangedFile {
                binary: binary.contains(&path),
                path: self.shown_path(&path),
                status,
                from: from.map(|f| self.shown_path(&f)),
            });
        }
        Ok(files)
    }

    /// A submodule's diffs name its files as the project has them: under its folder (`a/lib/b.txt`).
    fn prefixes(&self) -> Vec<String> {
        match self.shown_folder() {
            Some(folder) => vec![
                format!("--src-prefix=a/{folder}/"),
                format!("--dst-prefix=b/{folder}/"),
            ],
            None => Vec::new(),
        }
    }

    fn patch(&self, args: &[&str], env: &[(&str, &Path)]) -> Result<String> {
        let prefixes = self.prefixes();
        let mut all: Vec<&str> = DIFF.to_vec();
        all.push("-M");
        all.extend(prefixes.iter().map(String::as_str));
        all.extend_from_slice(args);
        self.git_with(&all, env, None)
    }

    /// A path as this repository has it, or `Invalid` for one outside it (a submodule's round names only its files).
    fn inside<'a>(&self, path: &'a str) -> Result<&'a str> {
        self.inside_path(path).ok_or_else(|| {
            Error::Invalid(format!(
                "{path} isn't in the submodule {}",
                self.shown_folder().unwrap_or_default()
            ))
        })
    }

    /// The diff from one tree (or commit) to another, with the files it changes (ATM-725: a review's views, each from
    /// one round's result, or the review's base, to another's): only `only` when any are named, else everything but
    /// the folders `leave_out` (atm's own task folder).
    ///
    /// # Errors
    /// Either isn't a tree or a commit, a path outside a submodule's folder, or git fails.
    pub fn diff_between(
        &self,
        from: &Rev,
        to: &Rev,
        only: &[String],
        leave_out: &[&str],
    ) -> Result<Diff> {
        let spec = if only.is_empty() {
            pathspec(leave_out)
        } else {
            let mut spec = vec!["--".to_string()];
            for path in only {
                spec.push(format!(":(literal){}", self.inside(path)?));
            }
            spec
        };
        let mut args = vec![END_OF_OPTIONS, from.as_str(), to.as_str()];
        args.extend(spec.iter().map(String::as_str));
        Ok(Diff {
            patch: self.patch(&args, &[])?,
            files: self.changed_files(&args, &[])?,
        })
    }

    /// What the diff from one commit (or tree) to another did to each file, as `options` make it (ADR-018 §4.2): its
    /// paths as the project has them. A submodule's pointer isn't a file here: the review model reads pointers with
    /// [`Self::submodules_at`] and the submodule's own changes from its repository.
    ///
    /// # Errors
    /// Either isn't a commit or a tree, or git fails.
    pub fn file_changes(
        &self,
        from: &Rev,
        to: &Rev,
        options: &DiffOptions,
    ) -> Result<Vec<FileChange>> {
        let renames = rename_option(*options);
        let ends = [END_OF_OPTIONS, from.as_str(), to.as_str()];
        let ask = |format: &[&str]| {
            let mut all: Vec<&str> = DIFF.to_vec();
            all.extend(["--ignore-submodules=all", renames.as_str()]);
            all.extend_from_slice(format);
            all.extend(ends);
            self.git_with(&all, &[], None)
        };
        let listed = ask(&["--name-status", "-z"])?;
        let patch_options = patch_options(*options);
        let patch = ask(&patch_options.iter().map(String::as_str).collect::<Vec<_>>())?;
        changes::file_changes(&listed, &patch, &|path| self.shown_path(path))
    }

    /// The diff of a commit range, `base` to `head`, the folders `leave_out` left out (atm's own task folder).
    ///
    /// # Errors
    /// Either isn't a commit, or git fails.
    pub fn diff_range(&self, base: &Rev, head: &Rev, leave_out: &[&str]) -> Result<Diff> {
        let spec = pathspec(leave_out);
        let (base, head) = (self.commit_sha(base)?, self.commit_sha(head)?);
        let mut args = vec![END_OF_OPTIONS, base.as_str(), head.as_str()];
        args.extend(spec.iter().map(String::as_str));
        Ok(Diff {
            patch: self.patch(&args, &[])?,
            files: self.changed_files(&args, &[])?,
        })
    }

    /// The working tree's changes against `base`, new files included (ignored ones not), the folders `leave_out` left
    /// out, as if everything were staged: through a temporary index, so the user's index is untouched.
    ///
    /// # Errors
    /// `base` isn't a commit, or git fails.
    pub fn diff_working(&self, base: &Rev, leave_out: &[&str]) -> Result<Diff> {
        let spec = pathspec(leave_out);
        let base = self.commit_sha(base)?;
        let base = base.as_str();
        self.with_temporary_index(|env| {
            self.git_with(&["read-tree", END_OF_OPTIONS, base], env, None)?;
            self.git_with(&["add", "-A"], env, None)?;
            let mut args = vec!["--cached", END_OF_OPTIONS, base];
            args.extend(spec.iter().map(String::as_str));
            Ok(Diff {
                patch: self.patch(&args, env)?,
                files: self.changed_files(&args, env)?,
            })
        })
    }

    /// Files as they are in the working tree, as if each were added (a plan, a design reviewed whole).
    ///
    /// # Errors
    /// A file git can't add, or git fails.
    pub fn diff_files(&self, paths: &[String]) -> Result<Diff> {
        let empty = self.empty_tree()?;
        let inside: Vec<&str> = paths
            .iter()
            .map(|p| self.inside(p))
            .collect::<Result<_>>()?;
        self.with_temporary_index(|env| {
            self.git_with(&["read-tree", "--empty"], env, None)?;
            let mut add = vec!["--literal-pathspecs", "add", "-f", "--"];
            add.extend(inside.iter().copied());
            self.git_with(&add, env, None)?;
            let args = ["--cached", empty.as_str()];
            Ok(Diff {
                patch: self.patch(&args, env)?,
                files: self.changed_files(&args, env)?,
            })
        })
    }

    /// The empty tree's ID (it depends on the repository's hash).
    ///
    /// # Errors
    /// git fails.
    pub fn empty_tree(&self) -> Result<ObjectId> {
        ObjectId::parse(
            self.git_with(&["hash-object", "-t", "tree", "--stdin"], &[], Some(b""))?
                .trim(),
        )
    }

    /// The tree a patch makes of `base` (a commit or a tree; none: the empty tree), its files `skip` left out (the
    /// binary ones, which a patch doesn't carry): a round's files, rebuilt. Written to git's object store only.
    ///
    /// # Errors
    /// The patch doesn't apply to `base`, or git fails.
    pub fn tree_after(&self, base: Option<&Rev>, patch: &str, skip: &[String]) -> Result<ObjectId> {
        self.with_temporary_index(|env| {
            match base {
                Some(base) => {
                    self.git_with(&["read-tree", END_OF_OPTIONS, base.as_str()], env, None)?
                }
                None => self.git_with(&["read-tree", "--empty"], env, None)?,
            };
            if !patch.trim().is_empty() {
                // A submodule's patch names its files under its folder: applied without it (`-p` one more per part)
                let depth = format!(
                    "-p{}",
                    1 + self.shown_folder().map_or(0, |f| f.split('/').count())
                );
                let excludes: Vec<String> = skip
                    .iter()
                    .map(|p| format!("--exclude={}", self.inside_path(p).unwrap_or(p)))
                    .collect();
                let mut apply = vec!["apply", "--cached", "--whitespace=nowarn", depth.as_str()];
                apply.extend(excludes.iter().map(String::as_str));
                apply.push("-");
                self.git_with(&apply, env, Some(patch.as_bytes()))?;
            }
            ObjectId::parse(self.git_with(&["write-tree"], env, None)?.trim())
        })
    }

    /// `tree` with `paths` as they are in `commit`: each taken from it, or removed where it has none (ATM-1027: a
    /// round's binary files, which [`Self::tree_after`] leaves as they were, from the commit that changed them).
    /// Written to git's object store only.
    ///
    /// # Errors
    /// Either isn't a tree or a commit, a path outside a submodule's folder, or git fails.
    pub fn tree_with(&self, tree: &Rev, commit: &Rev, paths: &[String]) -> Result<ObjectId> {
        let inside: Vec<&str> = paths
            .iter()
            .map(|p| self.inside(p))
            .collect::<Result<_>>()?;
        self.with_temporary_index(|env| {
            self.git_with(&["read-tree", END_OF_OPTIONS, tree.as_str()], env, None)?;
            if !inside.is_empty() {
                let mut remove = vec!["update-index", "--force-remove", "--"];
                remove.extend(inside.iter().copied());
                self.git_with(&remove, env, None)?;
                // `ls-tree` lists what the commit has of them in the form `--index-info` reads
                let mut list = vec!["--literal-pathspecs", "ls-tree", "-z", END_OF_OPTIONS];
                list.push(commit.as_str());
                list.push("--");
                list.extend(inside.iter().copied());
                let entries = self.git_with(&list, &[], None)?;
                if !entries.is_empty() {
                    self.git_with(
                        &["update-index", "-z", "--index-info"],
                        env,
                        Some(entries.as_bytes()),
                    )?;
                }
            }
            ObjectId::parse(self.git_with(&["write-tree"], env, None)?.trim())
        })
    }

    /// The diff between two trees (or commits), only `paths` when any are named.
    ///
    /// # Errors
    /// Either isn't one, or git fails.
    pub fn diff_trees(&self, from: &Rev, to: &Rev, paths: &[String]) -> Result<String> {
        let inside: Vec<&str> = paths
            .iter()
            .map(|p| self.inside(p))
            .collect::<Result<_>>()?;
        let prefixes = self.prefixes();
        let mut all: Vec<&str> = vec!["--literal-pathspecs"];
        all.extend(DIFF);
        all.push("-M");
        all.extend(prefixes.iter().map(String::as_str));
        all.extend([END_OF_OPTIONS, from.as_str(), to.as_str(), "--"]);
        all.extend(inside);
        self.git_with(&all, &[], None)
    }

    /// The change from one tree (or commit) to another, binary files as git's binary patches (full object IDs, as
    /// `git apply` needs them): what [`Self::tree_after`] rebuilds the second from, every byte.
    ///
    /// # Errors
    /// Either isn't one, or git fails.
    pub fn diff_trees_whole(&self, from: &Rev, to: &Rev) -> Result<String> {
        let prefixes = self.prefixes();
        let mut all: Vec<&str> = DIFF.to_vec();
        all.extend(["-M", "--binary", "--full-index"]);
        all.extend(prefixes.iter().map(String::as_str));
        all.extend([END_OF_OPTIONS, from.as_str(), to.as_str()]);
        self.git_with(&all, &[], None)
    }

    /// A file's text in a tree (or commit), none when it isn't there (or, in a submodule's, isn't under its folder).
    #[must_use]
    pub fn file_in(&self, tree: &Rev, path: &str) -> Option<String> {
        let path = self.inside_path(path)?;
        self.git_with(
            &["show", END_OF_OPTIONS, &format!("{tree}:{path}")],
            &[],
            None,
        )
        .ok()
    }

    /// A commit's tree.
    ///
    /// # Errors
    /// Not a commit.
    pub fn tree_of(&self, commit: &Rev) -> Result<ObjectId> {
        // `--verify`: without it, rev-parse echoes `--end-of-options` back as one of its answers
        ObjectId::parse(
            self.git_with(
                &[
                    "rev-parse",
                    "--verify",
                    END_OF_OPTIONS,
                    &format!("{commit}^{{tree}}"),
                ],
                &[],
                None,
            )?
            .trim(),
        )
    }
}

#[cfg(test)]
mod tests;

/// Diffs of throwaway repositories, through git
#[cfg(test)]
mod integration_tests;
