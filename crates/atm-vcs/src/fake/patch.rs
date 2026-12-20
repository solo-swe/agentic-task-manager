//! The fake repository's diffs and their application: git's patch of one set of files to another, with no lines of
//! context (`git diff -U0`), and a patch applied to files as `git apply` does, refused where a hunk's lines aren't
//! there. A file without a last newline says so (`\ No newline at end of file`); a binary file (a NUL, or not UTF-8)
//! is listed, never in the patch.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::ops::Range;

use atm_common::{Error, Result};

use crate::{ChangedFile, Diff};

/// Files by path, their bytes.
pub type Files = BTreeMap<String, Vec<u8>>;

const NO_NEWLINE: &str = "\\ No newline at end of file";

/// A text file's lines; the last marked when it has no newline after it, so that a newline added or taken away is a
/// change of that line.
pub(super) fn lines(data: &[u8]) -> Option<Vec<String>> {
    if data.contains(&0) {
        return None;
    }
    let text = std::str::from_utf8(data).ok()?;
    let mut lines: Vec<String> = text.split_inclusive('\n').map(String::from).collect();
    if let Some(last) = lines.last_mut()
        && !last.ends_with('\n')
    {
        last.push('\0');
    }
    for line in &mut lines {
        if line.ends_with('\n') {
            line.pop();
        }
    }
    Some(lines)
}

/// The bytes of `lines` ([`lines`]'s).
fn text(lines: &[String]) -> Vec<u8> {
    let mut out = String::new();
    for line in lines {
        if let Some(last) = line.strip_suffix('\0') {
            out.push_str(last);
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.into_bytes()
}

fn write_line(patch: &mut String, sign: char, line: &str) {
    match line.strip_suffix('\0') {
        Some(last) => {
            let _ = writeln!(patch, "{sign}{last}\n{NO_NEWLINE}");
        }
        None => {
            let _ = writeln!(patch, "{sign}{line}");
        }
    }
}

/// A hunk's start as git writes it: the line before for none.
pub(super) fn start(at: usize, count: usize) -> usize {
    if count == 0 { at } else { at + 1 }
}

/// The stretches of `old` and `new` that differ, in order: a longest common subsequence's gaps, each the lines of
/// `old` it takes away and the lines of `new` it puts in their place. What lies between two is the same in both.
pub(super) fn alignment(old: &[String], new: &[String]) -> Vec<(Range<usize>, Range<usize>)> {
    let (n, m) = (old.len(), new.len());
    let mut common = vec![vec![0usize; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            common[i][j] = if old[i] == new[j] {
                common[i + 1][j + 1] + 1
            } else {
                common[i + 1][j].max(common[i][j + 1])
            };
        }
    }
    let mut stretches = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && old[i] == new[j] {
            i += 1;
            j += 1;
            continue;
        }
        let (from, to) = (i, j);
        while (i < n || j < m) && !(i < n && j < m && old[i] == new[j]) {
            if j == m || (i < n && common[i + 1][j] >= common[i][j + 1]) {
                i += 1;
            } else {
                j += 1;
            }
        }
        stretches.push((from..i, to..j));
    }
    stretches
}

/// The hunks from `old` to `new`, each with no line of context.
fn hunks(patch: &mut String, old: &[String], new: &[String]) {
    for (gone, put) in alignment(old, new) {
        let _ = writeln!(
            patch,
            "@@ -{},{} +{},{} @@",
            start(gone.start, gone.len()),
            gone.len(),
            start(put.start, put.len()),
            put.len()
        );
        for line in &old[gone] {
            write_line(patch, '-', line);
        }
        for line in &new[put] {
            write_line(patch, '+', line);
        }
    }
}

/// Whether `path` is in one of the folders `leave_out`.
#[must_use]
pub fn left_out(path: &str, leave_out: &[&str]) -> bool {
    leave_out
        .iter()
        .any(|folder| path == *folder || path.starts_with(&format!("{folder}/")))
}

/// How alike two files are, in percent, as git's rename detection judges it: the same bytes 100; text files the share
/// of the longer one's lines the other has too; a binary file that isn't the same 0.
fn similarity(old: &[u8], new: &[u8]) -> usize {
    if old == new {
        return 100;
    }
    let (Some(old), Some(new)) = (lines(old), lines(new)) else {
        return 0;
    };
    let mut pool: BTreeMap<&str, usize> = BTreeMap::new();
    for line in &old {
        *pool.entry(line.as_str()).or_default() += 1;
    }
    let common = new
        .iter()
        .filter(|line| {
            pool.get_mut(line.as_str())
                .filter(|left| **left > 0)
                .map(|left| *left -= 1)
                .is_some()
        })
        .count();
    common * 100 / old.len().max(new.len()).max(1)
}

/// The renames from `before` to `after`, as `git diff -M<at_least>%` finds them: a path gone paired with a path new
/// whose bytes are at least `at_least` percent the same, the most alike first, each path in one pair at most. New path
/// to the old one, with their similarity.
pub(super) fn renames(
    before: &Files,
    after: &Files,
    at_least: usize,
) -> BTreeMap<String, (String, usize)> {
    let gone: Vec<&String> = before.keys().filter(|p| !after.contains_key(*p)).collect();
    let new: Vec<&String> = after.keys().filter(|p| !before.contains_key(*p)).collect();
    let mut pairs: Vec<(usize, &String, &String)> = gone
        .iter()
        .flat_map(|old| new.iter().map(move |path| (old, path)))
        .map(|(old, path)| (similarity(&before[*old], &after[*path]), *old, *path))
        .filter(|(alike, _, _)| *alike >= at_least)
        .collect();
    pairs.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(b.1)).then(a.2.cmp(b.2)));
    let mut found: BTreeMap<String, (String, usize)> = BTreeMap::new();
    for (alike, old, path) in pairs {
        if found.contains_key(path) || found.values().any(|(from, _)| from == old) {
            continue;
        }
        found.insert(path.clone(), (old.clone(), alike));
    }
    found
}

/// A rename's part of the patch, as git writes it: its headers, then the hunks of what changed with it, when it did.
fn write_rename(
    diff: &mut Diff,
    (from, path): (&str, &str),
    alike: usize,
    (old, new): (&[u8], &[u8]),
) {
    let _ = writeln!(
        diff.patch,
        "diff --git a/{from} b/{path}\nsimilarity index {alike}%\nrename from {from}\nrename to {path}"
    );
    let text = lines(old).zip(lines(new));
    if let Some((old_lines, new_lines)) = text.as_ref().filter(|_| old != new) {
        let _ = writeln!(diff.patch, "--- a/{from}\n+++ b/{path}");
        hunks(&mut diff.patch, old_lines, new_lines);
    }
    diff.files.push(ChangedFile {
        path: path.to_owned(),
        status: 'R',
        from: Some(from.to_owned()),
        binary: text.is_none(),
    });
}

/// The diff from `before` to `after`: each path that differs, in order, a rename once, under its new path.
#[must_use]
pub fn diff(before: &Files, after: &Files) -> Diff {
    // git's default: half the same
    let renamed = renames(before, after, 50);
    let mut paths: Vec<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|p| !renamed.values().any(|(from, _)| from == *p))
        .collect();
    paths.sort();
    paths.dedup();
    let mut diff = Diff::default();
    for path in paths {
        let (old, new) = (before.get(path), after.get(path));
        if let Some((from, alike)) = renamed.get(path) {
            let contents = (before[from].as_slice(), after[path].as_slice());
            write_rename(&mut diff, (from, path), *alike, contents);
            continue;
        }
        if old == new {
            continue;
        }
        let status = match (old, new) {
            (None, _) => 'A',
            (_, None) => 'D',
            _ => 'M',
        };
        let (old_lines, new_lines) = (
            old.map_or(Some(Vec::new()), |d| lines(d)),
            new.map_or(Some(Vec::new()), |d| lines(d)),
        );
        let (Some(old_lines), Some(new_lines)) = (old_lines, new_lines) else {
            diff.files.push(ChangedFile {
                path: path.clone(),
                status,
                from: None,
                binary: true,
            });
            continue;
        };
        let _ = writeln!(diff.patch, "diff --git a/{path} b/{path}");
        match status {
            'A' => {
                let _ = writeln!(
                    diff.patch,
                    "new file mode 100644\n--- /dev/null\n+++ b/{path}"
                );
            }
            'D' => {
                let _ = writeln!(
                    diff.patch,
                    "deleted file mode 100644\n--- a/{path}\n+++ /dev/null"
                );
            }
            _ => {
                let _ = writeln!(diff.patch, "--- a/{path}\n+++ b/{path}");
            }
        }
        hunks(&mut diff.patch, &old_lines, &new_lines);
        diff.files.push(ChangedFile {
            path: path.clone(),
            status,
            from: None,
            binary: false,
        });
    }
    diff
}

/// One file's part of a patch: its path before and after (none for `/dev/null`) and its hunks' lines.
struct FilePatch {
    before: Option<String>,
    after: Option<String>,
    hunks: Vec<(usize, usize, Vec<String>, Vec<String>)>,
}

fn path_of(line: &str, prefix: &str) -> Option<String> {
    let path = line.strip_prefix(prefix)?;
    (path != "/dev/null").then(|| {
        path.split_once('/')
            .map_or(path, |(_, rest)| rest)
            .to_owned()
    })
}

fn count(text: &str) -> Option<(usize, usize)> {
    let (at, len) = text.split_once(',').unwrap_or((text, "1"));
    Some((at.parse().ok()?, len.parse().ok()?))
}

fn parse(patch: &str) -> Result<Vec<FilePatch>> {
    let refuse = |line: &str| Error::failed(format!("corrupt patch at: {line}"));
    let mut files: Vec<FilePatch> = Vec::new();
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            files.push(FilePatch {
                before: None,
                after: None,
                hunks: Vec::new(),
            });
            continue;
        }
        let Some(file) = files.last_mut() else {
            return Err(refuse(line));
        };
        if let Some(from) = line.strip_prefix("rename from ") {
            file.before = Some(from.to_owned());
        } else if let Some(to) = line.strip_prefix("rename to ") {
            file.after = Some(to.to_owned());
        } else if line.starts_with("--- ") {
            file.before = path_of(line, "--- ");
        } else if line.starts_with("+++ ") {
            file.after = path_of(line, "+++ ");
        } else if let Some(header) = line.strip_prefix("@@ -") {
            let mut parts = header.split(' ');
            let old = parts.next().and_then(count).ok_or_else(|| refuse(line))?;
            parts
                .next()
                .and_then(|p| p.strip_prefix('+'))
                .and_then(count)
                .ok_or_else(|| refuse(line))?;
            file.hunks.push((old.0, old.1, Vec::new(), Vec::new()));
        } else if line == NO_NEWLINE {
            let hunk = file.hunks.last_mut().ok_or_else(|| refuse(line))?;
            let last = if hunk.3.is_empty() {
                &mut hunk.2
            } else {
                &mut hunk.3
            };
            last.last_mut().ok_or_else(|| refuse(line))?.push('\0');
        } else if let Some(hunk) = file.hunks.last_mut() {
            match line.split_at_checked(1) {
                Some(("-", rest)) => hunk.2.push(rest.to_owned()),
                Some(("+", rest)) => hunk.3.push(rest.to_owned()),
                _ => {}
            }
        }
    }
    Ok(files)
}

/// `files` with `patch` applied, the paths `skip` left as they are: refused where a file it changes isn't there as
/// its hunks say.
///
/// # Errors
/// A hunk whose lines aren't in the file, a file added that is there, one changed that isn't, a patch it can't read.
pub fn apply(files: &Files, patch: &str, skip: &[String]) -> Result<Files> {
    let mut out = files.clone();
    for file in parse(patch)? {
        let named = file
            .after
            .clone()
            .or_else(|| file.before.clone())
            .unwrap_or_default();
        if skip.contains(&named) {
            continue;
        }
        let refuse = |why: &str| Error::failed(format!("error: {named}: {why}"));
        // A rename alone: its bytes move as they are, a binary file's too
        if let (Some(before), Some(after), true) =
            (&file.before, &file.after, file.hunks.is_empty())
            && before != after
        {
            let data = out
                .remove(before)
                .ok_or_else(|| refuse("does not exist in index"))?;
            out.insert(after.clone(), data);
            continue;
        }
        let mut old = match &file.before {
            None if out.contains_key(&named) => return Err(refuse("already exists in index")),
            None => Vec::new(),
            Some(before) => {
                let data = out
                    .get(before)
                    .ok_or_else(|| refuse("does not exist in index"))?;
                lines(data).ok_or_else(|| refuse("binary"))?
            }
        };
        let mut shift: isize = 0;
        for (at, len, minus, plus) in &file.hunks {
            let from = if *len == 0 { *at } else { at - 1 };
            let from = from
                .checked_add_signed(shift)
                .ok_or_else(|| refuse("patch does not apply"))?;
            if old.get(from..from + len) != Some(minus.as_slice()) {
                return Err(refuse("patch does not apply"));
            }
            old.splice(from..from + len, plus.iter().cloned());
            shift += plus.len().cast_signed() - len.cast_signed();
        }
        if let Some(before) = &file.before {
            out.remove(before);
        }
        if let Some(after) = &file.after {
            out.insert(after.clone(), text(&old));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
