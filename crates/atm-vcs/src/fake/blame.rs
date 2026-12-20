//! The fake repository's blame of a range, as git's. Forward: from `to`, each commit's file against its parent's, back
//! until a commit in `from`'s history (whose lines are boundary lines) or the root (whose lines are its own). Reverse:
//! from `from`, each commit's file against its child's, on to `to`; a line its child takes away was last in it. A file
//! not at its path in the next commit looked at is followed through a rename, at git's default similarity (50%);
//! otherwise it was added (forward) or deleted (reverse) there.
//!
//! Where the fake is not git: its lines are aligned by a longest common subsequence (git's diff may pick another of as
//! short an alignment), it holds no merges, and it refuses a reverse blame whose `from` isn't in `to`'s history.

use std::collections::{HashMap, HashSet};

use atm_common::{Error, ObjectId, ProjectPath, Result};

use super::RepositoryCommit;
use super::patch::{self, Files};
use crate::{
    BlameLine, LineNumber, LineOrigin, LineRange, LineStep, ParentLines, ReverseBlameLine,
};

/// git's default similarity for a rename blame follows, in percent.
const RENAME_SIMILARITY: usize = 50;

/// What a blame reads: its ends' commits, the path in this repository, and the folder it is shown under (a
/// submodule's), as the fake's version control resolved them.
pub(super) struct BlameEnds {
    pub(super) from: ObjectId,
    pub(super) to: ObjectId,
    pub(super) path: ProjectPath,
    pub(super) folder: Option<ProjectPath>,
}

impl BlameEnds {
    /// A path of this repository's, as the project shows it.
    pub(super) fn shown(&self, path: &ProjectPath) -> ProjectPath {
        self.folder
            .as_ref()
            .map_or_else(|| path.clone(), |folder| folder.join(path))
    }
}

/// The line at index `n`, numbered from 1.
fn number(n: usize) -> LineNumber {
    LineNumber(u32::try_from(n + 1).unwrap_or(u32::MAX))
}

/// A file's lines as blame counts them: a binary file's split at its newlines too.
fn lines_of(data: &[u8]) -> Vec<String> {
    patch::lines(data).unwrap_or_else(|| {
        patch::lines(String::from_utf8_lossy(data).replace('\0', " ").as_bytes())
            .unwrap_or_default()
    })
}

/// For each line of `new`, the line of `old` it is: none for a line `new` added.
fn old_lines(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let mut map = Vec::with_capacity(new.len());
    let mut at_old = 0;
    for (gone, put) in patch::alignment(old, new) {
        // Before the stretch, the same lines in both
        while map.len() < put.start {
            map.push(Some(at_old));
            at_old += 1;
        }
        map.extend(put.map(|_| None));
        at_old = gone.end;
    }
    while map.len() < new.len() {
        map.push(Some(at_old));
        at_old += 1;
    }
    map
}

/// For each line of `old`, the line of `new` it is: none for a line `new` took away.
fn new_lines(old: &[String], new: &[String]) -> Vec<Option<usize>> {
    let mut map = vec![None; old.len()];
    for (at_new, at_old) in old_lines(old, new).into_iter().enumerate() {
        if let Some(at_old) = at_old {
            map[at_old] = Some(at_new);
        }
    }
    map
}

/// The path `path` has in `child`, the files of its parent being `parent`: its own, the one it was renamed to, or
/// none when the child deleted it.
fn path_after(parent: &Files, child: &Files, path: &str) -> Option<String> {
    if child.contains_key(path) {
        return Some(path.to_owned());
    }
    patch::renames(parent, child, RENAME_SIMILARITY)
        .into_iter()
        .find(|(_, (from, _))| from == path)
        .map(|(to, _)| to)
}

/// The commits after `from`, up to `to`, oldest first: none when they are one.
///
/// # Errors
/// `from` isn't in `to`'s history.
fn commits_after(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    from: &ObjectId,
    to: &ObjectId,
) -> Result<Vec<ObjectId>> {
    let mut chain = Vec::new();
    let mut at = to.clone();
    while at != *from {
        let parent = commits.get(&at).and_then(|c| c.parent.clone());
        chain.push(at);
        at = parent.ok_or_else(|| {
            Error::failed(format!(
                "git blame failed: fatal: {from} isn't in the history of {to}"
            ))
        })?;
    }
    chain.reverse();
    Ok(chain)
}

/// The path `path` had in `parent`, the files of its child being `child`: its own, the one it was renamed from, or
/// none when the child added it.
fn path_before(parent: &Files, child: &Files, path: &str) -> Option<String> {
    if parent.contains_key(path) {
        return Some(path.to_owned());
    }
    patch::renames(parent, child, RENAME_SIMILARITY)
        .remove(path)
        .map(|(from, _)| from)
}

/// The commits in `from`'s history, itself included.
fn history(commits: &HashMap<ObjectId, RepositoryCommit>, from: &ObjectId) -> HashSet<ObjectId> {
    let mut seen = HashSet::new();
    let mut at = Some(from.clone());
    while let Some(sha) = at.filter(|sha| seen.insert(sha.clone())) {
        at = commits.get(&sha).and_then(|c| c.parent.clone());
    }
    seen
}

/// The blame of `path` at `to` over `from..to`.
///
/// # Errors
/// `to` isn't held, or hasn't the file, as git refuses them.
pub(super) fn blame(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    from: &ObjectId,
    to: &ObjectId,
    path: &ProjectPath,
) -> Result<Vec<BlameLine>> {
    let origins = walk_back(commits, &history(commits, from), to, path)?;
    Ok(origins
        .into_iter()
        .enumerate()
        .map(|(n, origin)| BlameLine {
            line: number(n),
            origin,
        })
        .collect())
}

/// Where each line of `path` at `at` was put by its last change, back through the whole history: no line is left
/// without one.
///
/// # Errors
/// `at` isn't held, or hasn't the file, as git refuses them.
pub(super) fn line_origins(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    at: &ObjectId,
    path: &ProjectPath,
) -> Result<Vec<LineOrigin>> {
    let origins = walk_back(commits, &HashSet::new(), at, path)?;
    // With no boundary, the walk ends at the commit that added the file or the root, where every line left is placed
    Ok(origins.into_iter().flatten().collect())
}

/// Where each line of the working copy's `working` text of `path` was put by its last change: a line `head` has too,
/// unchanged, `head`'s origin of it; one it hasn't (not committed yet), none. All none without a `head`, or when it
/// hasn't the file.
///
/// # Errors
/// `head` isn't held, as git refuses it.
pub(super) fn working_line_origins(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    head: Option<&ObjectId>,
    path: &ProjectPath,
    working: &[u8],
) -> Result<Vec<Option<LineOrigin>>> {
    let lines = lines_of(working);
    let Some(committed) = head.and_then(|h| Some((h, commits.get(h)?.files.get(path.as_str())?)))
    else {
        return Ok(vec![None; lines.len()]);
    };
    let (head, data) = committed;
    let origins = line_origins(commits, head, path)?;
    Ok(old_lines(&lines_of(data), &lines)
        .into_iter()
        .map(|at_head| at_head.and_then(|n| origins.get(n).cloned()))
        .collect())
}

/// Each line of `path` at `to`, the commit that last changed it: walked back from `to` through each commit's parent,
/// stopping at a commit of `boundary` (whose lines are left with none) or where the file was added (or the root).
///
/// # Errors
/// `to` isn't held, or hasn't the file, as git refuses them.
fn walk_back(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    boundary: &HashSet<ObjectId>,
    to: &ObjectId,
    path: &ProjectPath,
) -> Result<Vec<Option<LineOrigin>>> {
    let data = commits
        .get(to)
        .and_then(|commit| commit.files.get(path.as_str()))
        .ok_or_else(|| {
            Error::failed(format!(
                "git blame failed: fatal: no such path {path} in {to}"
            ))
        })?;
    let mut lines = lines_of(data);
    let mut origins: Vec<Option<LineOrigin>> = vec![None; lines.len()];
    // Each line not placed yet: its number at the end, and where it is in the version being looked at
    let mut pending: Vec<(usize, usize)> = (0..lines.len()).map(|n| (n, n)).collect();
    let (mut sha, mut at_path) = (to.clone(), path.as_str().to_owned());
    while !pending.is_empty() && !boundary.contains(&sha) {
        let commit = &commits[&sha];
        let origin = |n: usize| -> Result<LineOrigin> {
            Ok(LineOrigin {
                commit: sha.clone(),
                path: ProjectPath::parse(&at_path)?,
                line: number(n),
            })
        };
        let before = commit
            .parent
            .as_ref()
            .and_then(|p| commits.get_key_value(p))
            .and_then(|(parent_sha, parent)| {
                let old_path = path_before(&parent.files, &commit.files, &at_path)?;
                let old = lines_of(&parent.files[&old_path]);
                Some((parent_sha.clone(), old_path, old))
            });
        let Some((parent_sha, old_path, old)) = before else {
            // Added here, or the root: every line left is this commit's
            for (end, n) in pending.drain(..) {
                origins[end] = Some(origin(n)?);
            }
            break;
        };
        let map = old_lines(&old, &lines);
        let mut still = Vec::with_capacity(pending.len());
        for (end, n) in pending {
            match map[n] {
                Some(older) => still.push((end, older)),
                None => origins[end] = Some(origin(n)?),
            }
        }
        (pending, sha, at_path, lines) = (still, parent_sha, old_path, old);
    }
    Ok(origins)
}

/// The commits of `from..to` that changed `lines` of `path` at `to`, newest first, as git's line log follows them: a
/// commit counts when its diff puts lines into the range or takes lines out from strictly inside it; the range is then
/// carried to the parent, widened to the whole of a change that crosses its edges, until nothing older is left in it.
/// With no `from`, back to the commit that added them.
///
/// # Errors
/// `to` hasn't the file or the lines, as git refuses them.
pub(super) fn line_history(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    from: Option<&ObjectId>,
    to: &ObjectId,
    path: &ProjectPath,
    lines: LineRange,
) -> Result<Vec<LineStep>> {
    let data = commits
        .get(to)
        .and_then(|commit| commit.files.get(path.as_str()))
        .ok_or_else(|| {
            Error::failed(format!(
                "git log failed: fatal: There is no path {path} in the commit"
            ))
        })?;
    let mut current = lines_of(data);
    let last = lines.last().0 as usize;
    if last > current.len() {
        return Err(Error::failed(format!(
            "git log failed: fatal: file {path} has only {} lines",
            current.len()
        )));
    }
    let boundary = from.map(|from| history(commits, from)).unwrap_or_default();
    // The range in the version looked at, from 0, both ends included
    let (mut first, mut end) = (lines.first().0 as usize - 1, last - 1);
    let mut changed = Vec::new();
    let (mut sha, mut at_path) = (to.clone(), path.as_str().to_owned());
    while !boundary.contains(&sha) {
        let commit = &commits[&sha];
        let before = commit
            .parent
            .as_ref()
            .and_then(|p| commits.get_key_value(p))
            .and_then(|(parent_sha, parent)| {
                let old_path = path_before(&parent.files, &commit.files, &at_path)?;
                let old = lines_of(&parent.files[&old_path]);
                Some((parent_sha.clone(), old_path, old))
            });
        let Some((parent_sha, old_path, old)) = before else {
            // Added here, or the root: it made the lines
            changed.push(LineStep {
                commit: sha,
                before: None,
            });
            break;
        };
        let stretches = patch::alignment(&old, &current);
        let touched = stretches.iter().any(|(_, put)| {
            if put.is_empty() {
                first < put.start && put.start <= end
            } else {
                put.start <= end && put.end > first
            }
        });
        // Each end in the parent: its own line, or the edge of the change it is in
        let map = old_lines(&old, &current);
        let back = |n: usize, start: bool| -> Option<usize> {
            map[n].or_else(|| {
                let (gone, _) = stretches.iter().find(|(_, put)| put.contains(&n))?;
                if start {
                    Some(gone.start)
                } else {
                    gone.end.checked_sub(1)
                }
            })
        };
        let older = match (back(first, true), back(end, false)) {
            (Some(older_first), Some(older_end)) if older_first <= older_end => {
                Some((older_first, older_end))
            }
            // Every line of it new here: nothing older to follow
            _ => None,
        };
        if touched {
            let before = older.and_then(|(older_first, older_end)| {
                Some(ParentLines {
                    commit: parent_sha.clone(),
                    path: ProjectPath::parse(&old_path).ok()?,
                    lines: LineRange::new(number(older_first), number(older_end))?,
                })
            });
            changed.push(LineStep {
                commit: sha.clone(),
                before,
            });
        }
        let Some(older) = older else {
            break;
        };
        (first, end) = older;
        (sha, at_path, current) = (parent_sha, old_path, old);
    }
    Ok(changed)
}

/// The reverse blame of `path` at `from` over `from..to`.
///
/// # Errors
/// `from` hasn't the file, as git refuses it; `from` isn't in `to`'s history.
pub(super) fn blame_reverse(
    commits: &HashMap<ObjectId, RepositoryCommit>,
    from: &ObjectId,
    to: &ObjectId,
    path: &ProjectPath,
) -> Result<Vec<ReverseBlameLine>> {
    let data = commits
        .get(from)
        .and_then(|commit| commit.files.get(path.as_str()))
        .ok_or_else(|| {
            Error::failed(format!(
                "git blame failed: fatal: no such path {path} in {from}"
            ))
        })?;
    let mut lines = lines_of(data);
    let mut fates: Vec<Option<ReverseBlameLine>> = vec![None; lines.len()];
    // Each line still there: its number at the start, and where it is in the version being looked at
    let mut pending: Vec<(usize, usize)> = (0..lines.len()).map(|n| (n, n)).collect();
    let (mut sha, mut at_path) = (from.clone(), path.as_str().to_owned());
    for child_sha in commits_after(commits, from, to)? {
        let (parent, child) = (&commits[&sha], &commits[&child_sha]);
        let next = path_after(&parent.files, &child.files, &at_path).map(|next_path| {
            let next = lines_of(&child.files[&next_path]);
            (next_path, next)
        });
        // Deleted with the file: every line gone
        let map = next.as_ref().map_or_else(
            || vec![None; lines.len()],
            |(_, next)| new_lines(&lines, next),
        );
        let mut still = Vec::with_capacity(pending.len());
        for (start, n) in pending {
            match map[n] {
                Some(later) => still.push((start, later)),
                None => {
                    fates[start] = Some(ReverseBlameLine {
                        line: number(start),
                        last: LineOrigin {
                            commit: sha.clone(),
                            path: ProjectPath::parse(&at_path)?,
                            line: number(n),
                        },
                        deleted_by: Some(child_sha.clone()),
                    });
                }
            }
        }
        pending = still;
        if let Some((next_path, next)) = next {
            (at_path, lines) = (next_path, next);
        }
        sha = child_sha;
    }
    // Lasting to the end
    for (start, n) in pending {
        fates[start] = Some(ReverseBlameLine {
            line: number(start),
            last: LineOrigin {
                commit: sha.clone(),
                path: ProjectPath::parse(&at_path)?,
                line: number(n),
            },
            deleted_by: None,
        });
    }
    Ok(fates.into_iter().flatten().collect())
}

#[cfg(test)]
mod tests;
