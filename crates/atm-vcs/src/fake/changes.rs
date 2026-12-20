//! The fake repository's file changes: what git's diff of one set of files to another did to each file, as a view's
//! options ask. Renames found at the options' similarity (none when off), each hunk with the options' lines of context
//! around its change, two hunks whose context would touch made one, as git's are.
//!
//! Where the fake is not git: its similarity is the share of lines two files have in common (git's counts bytes in
//! chunks), its hunks are a longest common subsequence's whatever the algorithm asked (two algorithms differ only where
//! more than one alignment is as short), and a binary file's patch names only its new size.

use std::collections::BTreeMap;

use atm_common::{ProjectPath, Result};

use super::patch::{self, Files};
use crate::{
    BinaryFiles, BinaryPatch, ChangeKind, DiffOptions, FileChange, FileContent, Hunk, HunkLine,
    HunkSide, LineCount, LineEnd, LineKind, LineNumber, RenameDetection, Similarity,
};

/// A line of [`patch::lines`]'s, which marks a last line without a newline.
fn hunk_line(kind: LineKind, line: &str) -> HunkLine {
    match line.strip_suffix('\0') {
        Some(text) => HunkLine {
            kind,
            text: text.to_owned(),
            end: LineEnd::EndOfFile,
        },
        None => HunkLine {
            kind,
            text: line.to_owned(),
            end: LineEnd::Newline,
        },
    }
}

/// A hunk side starting after `before` lines, `count` long, as git numbers it.
fn side(before: usize, count: usize) -> HunkSide {
    let number = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    HunkSide {
        start: LineNumber(number(patch::start(before, count))),
        count: LineCount(number(count)),
    }
}

/// The hunks from `old` to `new`, `context` lines of context around each change.
fn hunks(old: &[String], new: &[String], context: usize) -> Vec<Hunk> {
    let stretches = patch::alignment(old, new);
    // The stretches each hunk takes: a stretch whose gap to the one before is at most twice the context joins its hunk
    let mut groups: Vec<Vec<(std::ops::Range<usize>, std::ops::Range<usize>)>> = Vec::new();
    for stretch in stretches {
        match groups.last_mut() {
            Some(group)
                if group
                    .last()
                    .is_some_and(|(gone, _)| stretch.0.start - gone.end <= 2 * context) =>
            {
                group.push(stretch);
            }
            _ => groups.push(vec![stretch]),
        }
    }
    let mut hunks = Vec::new();
    for group in groups {
        // Each group has a stretch at least: its first
        let (first, last) = (&group[0], &group[group.len() - 1]);
        let lead = first.0.start.min(context);
        let trail = (old.len() - last.0.end).min(context);
        let (old_from, new_from) = (first.0.start - lead, first.1.start - lead);
        let mut lines: Vec<HunkLine> = Vec::new();
        let mut at = old_from;
        for (gone, put) in &group {
            lines.extend(
                old[at..gone.start]
                    .iter()
                    .map(|l| hunk_line(LineKind::Kept, l)),
            );
            lines.extend(
                old[gone.clone()]
                    .iter()
                    .map(|l| hunk_line(LineKind::Removed, l)),
            );
            lines.extend(
                new[put.clone()]
                    .iter()
                    .map(|l| hunk_line(LineKind::Added, l)),
            );
            at = gone.end;
        }
        lines.extend(
            old[at..last.0.end + trail]
                .iter()
                .map(|l| hunk_line(LineKind::Kept, l)),
        );
        hunks.push(Hunk {
            old: side(old_from, last.0.end + trail - old_from),
            new: side(new_from, last.1.end + trail - new_from),
            lines,
        });
    }
    hunks
}

/// What a diff shows of a file that was `old` and is `new` (none: not there).
fn content(old: Option<&[u8]>, new: Option<&[u8]>, options: DiffOptions) -> FileContent {
    if old == new {
        return FileContent::Text(Vec::new());
    }
    let text = |data: Option<&[u8]>| data.map_or(Some(Vec::new()), patch::lines);
    match (text(old), text(new)) {
        (Some(old), Some(new)) => FileContent::Text(hunks(&old, &new, options.context.0 as usize)),
        _ => FileContent::Binary(match options.binary {
            BinaryFiles::Listed => None,
            BinaryFiles::Patched => Some(BinaryPatch::new(format!(
                "GIT binary patch\nliteral {}",
                new.map_or(0, <[u8]>::len)
            ))),
        }),
    }
}

/// What the diff from `before` to `after` did to each file, as `options` ask, in git's order: by path, a rename under
/// its new one.
///
/// # Errors
/// A path that isn't one in the project.
pub fn file_changes(
    before: &Files,
    after: &Files,
    options: DiffOptions,
) -> Result<Vec<FileChange>> {
    let renamed = match options.renames {
        RenameDetection::Off => BTreeMap::default(),
        RenameDetection::Similar(similarity) => {
            patch::renames(before, after, usize::from(similarity.as_percent()))
        }
    };
    let mut paths: Vec<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|p| !renamed.values().any(|(from, _)| from == *p))
        .collect();
    paths.sort();
    paths.dedup();
    let mut changes = Vec::new();
    for path in paths {
        let (old, new) = (before.get(path), after.get(path));
        if let Some((from, alike)) = renamed.get(path) {
            let similarity = u8::try_from(*alike)
                .ok()
                .and_then(|percent| Similarity::percent(percent).ok())
                .unwrap_or(Similarity::DEFAULT);
            changes.push(FileChange {
                kind: ChangeKind::Renamed {
                    from: ProjectPath::parse(from)?,
                    to: ProjectPath::parse(path)?,
                    similarity,
                },
                content: content(
                    before.get(from).map(Vec::as_slice),
                    new.map(Vec::as_slice),
                    options,
                ),
            });
            continue;
        }
        if old == new {
            continue;
        }
        let file = ProjectPath::parse(path)?;
        let kind = match (old, new) {
            (None, _) => ChangeKind::Added { path: file },
            (_, None) => ChangeKind::Deleted { path: file },
            _ => ChangeKind::Modified { path: file },
        };
        changes.push(FileChange {
            kind,
            content: content(old.map(Vec::as_slice), new.map(Vec::as_slice), options),
        });
    }
    Ok(changes)
}

#[cfg(test)]
mod tests;
