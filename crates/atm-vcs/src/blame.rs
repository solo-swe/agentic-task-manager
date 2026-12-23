//! Blame of a range (ADR-018 §4.3, §7.1), as `git blame` says. Forward (`from..to -- <path>`): each line of the file at
//! the range's end, with the commit in the range that last changed it; a line older than the range is a boundary line,
//! with no origin here. Reverse (`--reverse from..to -- <path>`): each line of the file at the range's start, with the
//! last commit in the range that still had it, and the commit after it that deleted it (none when it lasts to `to`).
//! Whole-file renames are followed, as git follows them; lines moved within a file or copied from another are the
//! commit's that moved them (no `-M`, no `-C`).

use std::collections::HashMap;

use atm_common::{Error, ObjectId, ProjectPath, Result};

use crate::{END_OF_OPTIONS, GitVcs, LineNumber, Rev};

/// Where a line is in a commit: the commit, and the file's path and the line's number there.
#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, specta::Type)]
pub struct LineOrigin {
    pub commit: ObjectId,
    pub path: ProjectPath,
    pub line: LineNumber,
}

/// A line of the file at the range's end, and where in the range it came from: none for a line older than the range.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BlameLine {
    pub line: LineNumber,
    pub origin: Option<LineOrigin>,
}

/// A line of the file at the range's start: the last commit of the range that had it (its start, for a line the next
/// commit deleted; its end, for one that lasted), where it was there, and the commit that deleted it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReverseBlameLine {
    pub line: LineNumber,
    pub last: LineOrigin,
    pub deleted_by: Option<ObjectId>,
}

/// A line's record in git's `--line-porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PorcelainLine {
    /// Where git places it: the commit it names, at that commit's path and line
    origin: LineOrigin,
    /// Its number in the file blamed
    line: LineNumber,
    /// The commit is the range's boundary
    boundary: bool,
    /// The commit `previous` names: forward, the one before it; reverse, the one after it, which deleted the line
    previous: Option<ObjectId>,
}

impl GitVcs {
    /// The blame of `path` (as the project shows it) at `to`, over `from..to`.
    ///
    /// # Errors
    /// A path outside this repository; either end isn't a commit, the file isn't at `to`, or git fails.
    pub fn blame(&self, from: &Rev, to: &Rev, path: &ProjectPath) -> Result<Vec<BlameLine>> {
        // A range whose ends are one commit has nothing in it: every line is a boundary line. git would blame `HEAD`
        // for `c..c` (no commit left to start from), so `to` alone is blamed, for its lines
        let empty = self.one_commit(from, to);
        let lines = self.porcelain(&[], from, to, empty, path)?;
        Ok(lines
            .into_iter()
            .map(|record| BlameLine {
                line: record.line,
                origin: (!record.boundary && !empty).then_some(record.origin),
            })
            .collect())
    }

    /// Where each line of `path` (as the project shows it) at `at` was put by its last change, over the whole history
    /// (ADR-018 §4.4): the commit that last changed it, and the file's path and the line's number there, renames
    /// followed. A line nobody changed since the root commit is the root's.
    ///
    /// # Errors
    /// A path outside this repository; `at` isn't a commit, the file isn't there, or git fails.
    pub fn line_origins(&self, at: &Rev, path: &ProjectPath) -> Result<Vec<LineOrigin>> {
        // `at` alone: git blames back to the root, and every line has its commit, the root's marked as its boundary
        let lines = self.porcelain(&[], at, at, true, path)?;
        Ok(lines.into_iter().map(|record| record.origin).collect())
    }

    /// Where each line of `path` (as the project shows it) in the working copy was put by its last change, as
    /// [`Self::line_origins`] has it for a commit: none for a line not committed yet (a live review's, ADR-018 §4.7).
    ///
    /// # Errors
    /// A path outside this repository; the file isn't in the working copy, or git fails.
    pub fn working_line_origins(&self, path: &ProjectPath) -> Result<Vec<Option<LineOrigin>>> {
        let inside = self
            .inside_path(path.as_str())
            .ok_or_else(|| Error::Invalid(format!("{path} isn't in this repository")))?;
        // A file `HEAD` hasn't (new, untracked) has no line committed: git refuses to blame it
        let committed = self
            .head()
            .and_then(|head| self.blob_in(&Rev::of(&head), path.as_str()));
        if committed.is_none() {
            let text = self.read_file(path.as_str())?;
            return Ok(vec![None; String::from_utf8_lossy(&text).lines().count()]);
        }
        // No revision: git blames the file as the working copy has it, a line not committed yet its all-zero commit's
        let args = [
            "-c",
            "core.quotepath=off",
            "blame",
            "--line-porcelain",
            "--ignore-revs-file=",
            "--",
            inside,
        ];
        let lines = porcelain_lines(&self.step(&args, true)?, &|p| self.shown_path(p))?;
        Ok(lines
            .into_iter()
            .map(|record| (!record.origin.commit.is_zero()).then_some(record.origin))
            .collect())
    }

    /// The reverse blame of `path` (as the project shows it) at `from`, over `from..to`.
    ///
    /// # Errors
    /// A path outside this repository; either end isn't a commit, `to` isn't after `from`, the file isn't at `from`,
    /// or git fails.
    pub fn blame_reverse(
        &self,
        from: &Rev,
        to: &Rev,
        path: &ProjectPath,
    ) -> Result<Vec<ReverseBlameLine>> {
        // `c..c`, which git refuses: every line lasts, where it is in `c`
        let end = self.resolve(to);
        let one = self.resolve(from).filter(|f| end.as_ref() == Some(f));
        let lines = self.porcelain(&["--reverse"], from, to, one.is_some(), path)?;
        // git names the commit after a line's last (`previous`) only where it still has the file: for a file deleted,
        // it is the first commit after the last on the way to `to`, asked once for each such commit
        let mut deleters: HashMap<ObjectId, ObjectId> = HashMap::new();
        let mut out = Vec::with_capacity(lines.len());
        for record in lines {
            if let Some(commit) = &one {
                out.push(ReverseBlameLine {
                    line: record.line,
                    last: LineOrigin {
                        commit: commit.clone(),
                        path: path.clone(),
                        line: record.line,
                    },
                    deleted_by: None,
                });
                continue;
            }
            let last = &record.origin.commit;
            let deleted_by = match record.previous {
                Some(next) => Some(next),
                None if end.as_ref() == Some(last) => None,
                None => {
                    if !deleters.contains_key(last) {
                        let next = self.next_toward(last, to)?;
                        deleters.insert(last.clone(), next);
                    }
                    deleters.get(last).cloned()
                }
            };
            out.push(ReverseBlameLine {
                line: record.line,
                last: record.origin,
                deleted_by,
            });
        }
        Ok(out)
    }

    /// The first commit after `commit` on the way to `to` (its child on the ancestry path).
    ///
    /// # Errors
    /// None is (`commit` isn't before `to`), or git fails.
    fn next_toward(&self, commit: &ObjectId, to: &Rev) -> Result<ObjectId> {
        let range = format!("{commit}..{to}");
        let listed = self.step(
            &[
                "rev-list",
                "--reverse",
                "--ancestry-path",
                END_OF_OPTIONS,
                &range,
            ],
            false,
        )?;
        let first = listed.lines().next().unwrap_or_default();
        ObjectId::parse(first)
            .map_err(|_| Error::failed(format!("no commit after {commit} on the way to {to}")))
    }

    /// Whether `from` and `to` are one commit.
    fn one_commit(&self, from: &Rev, to: &Rev) -> bool {
        self.resolve(from)
            .is_some_and(|f| self.resolve(to) == Some(f))
    }

    /// git's blame of `path` over `from..to` (`empty`: of `to` alone), with `options`.
    fn porcelain(
        &self,
        options: &[&str],
        from: &Rev,
        to: &Rev,
        empty: bool,
        path: &ProjectPath,
    ) -> Result<Vec<PorcelainLine>> {
        let inside = self
            .inside_path(path.as_str())
            .ok_or_else(|| Error::Invalid(format!("{path} isn't in this repository")))?;
        let range = if empty {
            to.to_string()
        } else {
            format!("{from}..{to}")
        };
        let mut args = vec![
            "-c",
            "core.quotepath=off",
            "blame",
            "--line-porcelain",
            // the user's list of commits to look past, cleared: a review's owners are who changed each line
            "--ignore-revs-file=",
        ];
        if !empty {
            args.extend_from_slice(options);
        }
        // No `--end-of-options`: blame reads the `--` after it as a revision. The range is of two `Rev`s, neither
        // starting with `-`
        args.extend([range.as_str(), "--", inside]);
        porcelain_lines(&self.step(&args, true)?, &|p| self.shown_path(p))
    }
}

/// The lines git's `--line-porcelain` lists, their paths shown as `shown` makes them.
///
/// # Errors
/// Output git's format wouldn't have: a line's header without its numbers, a line with no header, a path it can't
/// read.
fn porcelain_lines(porcelain: &str, shown: &dyn Fn(&str) -> String) -> Result<Vec<PorcelainLine>> {
    let refuse =
        |what: &str| Error::failed(format!("git blame's output isn't as expected: {what}"));
    let object = |text: &str, sha: Option<&str>| {
        ObjectId::parse(sha.unwrap_or_default()).map_err(|_| refuse(text))
    };
    let mut lines = Vec::new();
    // The line being read: its commit, its number at the commit and in the file blamed; whether that commit is the
    // boundary, the commit `previous` names, its path
    let mut header: Option<(ObjectId, LineNumber, LineNumber)> = None;
    let (mut boundary, mut previous, mut path) = (false, None, None);
    for text in porcelain.split_inclusive('\n') {
        if text.starts_with('\t') {
            let (commit, at, line) = header
                .take()
                .ok_or_else(|| refuse("a line with no header"))?;
            let path = path
                .take()
                .ok_or_else(|| refuse("a line with no filename"))?;
            lines.push(PorcelainLine {
                origin: LineOrigin {
                    commit,
                    path,
                    line: at,
                },
                line,
                boundary,
                previous: previous.take(),
            });
            boundary = false;
            continue;
        }
        let text = text.trim_end_matches('\n');
        if text == "boundary" {
            boundary = true;
        } else if let Some(rest) = text.strip_prefix("previous ") {
            previous = Some(object(text, rest.split(' ').next())?);
        } else if let Some(name) = text.strip_prefix("filename ") {
            path = Some(ProjectPath::parse(&shown(&unquoted(name)?))?);
        } else if header.is_none() {
            let mut parts = text.split(' ');
            let number = |part: Option<&str>| {
                part.and_then(|n| n.parse().ok())
                    .map(LineNumber)
                    .ok_or_else(|| refuse(text))
            };
            let commit = object(text, parts.next())?;
            header = Some((commit, number(parts.next())?, number(parts.next())?));
        }
    }
    Ok(lines)
}

/// A path as git writes it: as it is, or in double quotes with C's escapes when it has a quote, a backslash or a
/// control character in it (with `core.quotepath=off`, never for other characters).
///
/// # Errors
/// A quoted path not closed, or with an escape C doesn't have.
fn unquoted(name: &str) -> Result<String> {
    let Some(quoted) = name.strip_prefix('"') else {
        return Ok(name.to_owned());
    };
    let refuse = || {
        Error::failed(format!(
            "git blame's output names a path it can't read: {name}"
        ))
    };
    let inner = quoted.strip_suffix('"').ok_or_else(refuse)?;
    let mut bytes = Vec::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            let mut buffer = [0; 4];
            bytes.extend_from_slice(c.encode_utf8(&mut buffer).as_bytes());
            continue;
        }
        let byte = match chars.next().ok_or_else(refuse)? {
            'a' => 0x07,
            'b' => 0x08,
            't' => b'\t',
            'n' => b'\n',
            'v' => 0x0b,
            'f' => 0x0c,
            'r' => b'\r',
            '"' => b'"',
            '\\' => b'\\',
            // three octal digits: a byte
            first @ '0'..='3' => {
                let digits: String = [Some(first), chars.next(), chars.next()]
                    .into_iter()
                    .collect::<Option<_>>()
                    .ok_or_else(refuse)?;
                u8::from_str_radix(&digits, 8).map_err(|_| refuse())?
            }
            _ => return Err(refuse()),
        };
        bytes.push(byte);
    }
    String::from_utf8(bytes).map_err(|_| refuse())
}

#[cfg(test)]
mod tests;
