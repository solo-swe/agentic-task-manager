//! Blame of a range (ADR-018 §4.3, §7.1): each line of a file at the range's end, with the commit in the range that
//! last changed it, as `git blame from..to -- <path>` says. A line older than the range is a boundary line: it has no
//! origin here. Whole-file renames are followed, as git follows them; lines moved within a file or copied from another
//! are the commit's that moved them (no `-M`, no `-C`).

use atm_common::{Error, ObjectId, ProjectPath, Result};

use crate::{GitVcs, LineNumber, Rev};

/// Where a line came from: the commit that last changed it, and the file's path and the line's number there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

impl GitVcs {
    /// The blame of `path` (as the project shows it) at `to`, over `from..to`.
    ///
    /// # Errors
    /// A path outside this repository; either end isn't a commit, the file isn't at `to`, or git fails.
    pub fn blame(&self, from: &Rev, to: &Rev, path: &ProjectPath) -> Result<Vec<BlameLine>> {
        let inside = self
            .inside_path(path.as_str())
            .ok_or_else(|| Error::Invalid(format!("{path} isn't in this repository")))?;
        // A range whose ends are one commit has nothing in it: every line is a boundary line. git would blame `HEAD`
        // for `c..c` (no commit left to start from), so `to` alone is blamed, for its lines
        let empty = self
            .resolve(from)
            .is_some_and(|f| self.resolve(to) == Some(f));
        let range = if empty {
            to.to_string()
        } else {
            format!("{from}..{to}")
        };
        let porcelain = self.step(
            &[
                "-c",
                "core.quotepath=off",
                "blame",
                "--line-porcelain",
                // the user's list of commits to look past, cleared: a review's owners are who changed each line
                "--ignore-revs-file=",
                // No `--end-of-options`: blame reads the `--` after it as a revision. The range is of two `Rev`s,
                // neither starting with `-`
                &range,
                "--",
                inside,
            ],
            true,
        )?;
        let mut lines = blame_lines(&porcelain, &|p| self.shown_path(p))?;
        if empty {
            for line in &mut lines {
                line.origin = None;
            }
        }
        Ok(lines)
    }
}

/// The lines git's `--line-porcelain` lists, their paths shown as `shown` makes them.
///
/// # Errors
/// Output git's format wouldn't have: a line's header without its numbers, a line with no header, a path it can't
/// read.
pub(crate) fn blame_lines(
    porcelain: &str,
    shown: &dyn Fn(&str) -> String,
) -> Result<Vec<BlameLine>> {
    let refuse =
        |what: &str| Error::failed(format!("git blame's output isn't as expected: {what}"));
    let mut lines = Vec::new();
    // The line being read: its commit, its number at the origin and at the end, whether it is a boundary line, its path
    let mut header: Option<(ObjectId, LineNumber, LineNumber)> = None;
    let (mut boundary, mut path) = (false, None);
    for text in porcelain.split_inclusive('\n') {
        if text.starts_with('\t') {
            let (commit, at, line) = header
                .take()
                .ok_or_else(|| refuse("a line with no header"))?;
            let path = path
                .take()
                .ok_or_else(|| refuse("a line with no filename"))?;
            lines.push(BlameLine {
                line,
                origin: (!boundary).then_some(LineOrigin {
                    commit,
                    path,
                    line: at,
                }),
            });
            boundary = false;
            continue;
        }
        let text = text.trim_end_matches('\n');
        if text == "boundary" {
            boundary = true;
        } else if let Some(name) = text.strip_prefix("filename ") {
            path = Some(ProjectPath::parse(&shown(&unquoted(name)?))?);
        } else if header.is_none() {
            let mut parts = text.split(' ');
            let number = |part: Option<&str>| {
                part.and_then(|n| n.parse().ok())
                    .map(LineNumber)
                    .ok_or_else(|| refuse(text))
            };
            let commit =
                ObjectId::parse(parts.next().unwrap_or_default()).map_err(|_| refuse(text))?;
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
