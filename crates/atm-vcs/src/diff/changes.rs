//! A diff as what it did to each file (ADR-018 §4.2, §4.5.1): added, deleted, modified or renamed, and its hunks, as
//! a view's [`DiffOptions`](super::DiffOptions) make them. Read from git's list of files (`--name-status -z`) and its
//! patch, which list the same files in the same order.

use atm_common::{Error, ProjectPath, Result};
use serde::{Deserialize, Serialize};

use super::Similarity;

/// A line's number in a file, from 1. A hunk side with no lines (a file added has none before) starts at the line
/// before where its lines would be: 0 before the first.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(transparent)]
pub struct LineNumber(pub u32);

/// How many lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LineCount(pub u32);

/// One side of a hunk: where its lines start in that version of the file, and how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HunkSide {
    pub start: LineNumber,
    pub count: LineCount,
}

/// What a hunk does with a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    /// In both versions: context around the change.
    Kept,
    Removed,
    Added,
}

/// How a line ends: only a file's last line can end with no newline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineEnd {
    Newline,
    EndOfFile,
}

/// A line of a hunk: its text without its newline.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HunkLine {
    pub kind: LineKind,
    pub text: String,
    pub end: LineEnd,
}

/// A part of a file a diff changed: its lines in the old version and the new, and every line, kept ones included, in
/// order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Hunk {
    pub old: HunkSide,
    pub new: HunkSide,
    pub lines: Vec<HunkLine>,
}

/// What a diff did to a file. A rename is a judgment, made with the options' similarity: under it, the same move is a
/// file deleted and another added.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "change")]
pub enum ChangeKind {
    Added {
        path: ProjectPath,
    },
    Deleted {
        path: ProjectPath,
    },
    /// Its content or its mode (a file made executable, or a link) changed.
    Modified {
        path: ProjectPath,
    },
    Renamed {
        from: ProjectPath,
        to: ProjectPath,
        similarity: Similarity,
    },
}

impl ChangeKind {
    /// Its path in the diff's `to` end: none for a file deleted.
    #[must_use]
    pub fn path_after(&self) -> Option<&ProjectPath> {
        match self {
            Self::Added { path } | Self::Modified { path } => Some(path),
            Self::Renamed { to, .. } => Some(to),
            Self::Deleted { .. } => None,
        }
    }

    /// Its path in the diff's `from` end: none for a file added.
    #[must_use]
    pub fn path_before(&self) -> Option<&ProjectPath> {
        match self {
            Self::Deleted { path } | Self::Modified { path } => Some(path),
            Self::Renamed { from, .. } => Some(from),
            Self::Added { .. } => None,
        }
    }
}

/// git's binary patch of a file (`--binary`): what turns its old bytes into its new ones.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct BinaryPatch(String);

impl BinaryPatch {
    /// `text`, as git wrote it.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a diff shows of a file's content.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileContent {
    /// A text file's hunks: none for a rename alone or a change of mode.
    Text(Vec<Hunk>),
    /// A binary file: its patch when the options ask for one ([`BinaryFiles::Patched`](super::BinaryFiles)).
    Binary(Option<BinaryPatch>),
}

/// What a diff between two commits did to one file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileChange {
    pub kind: ChangeKind,
    pub content: FileContent,
}

impl FileChange {
    /// The same change, its paths inside `folder` (a submodule's, as the project shows its files).
    #[must_use]
    pub fn under(self, folder: &ProjectPath) -> Self {
        let inside = |path: ProjectPath| folder.join(&path);
        let kind = match self.kind {
            ChangeKind::Added { path } => ChangeKind::Added { path: inside(path) },
            ChangeKind::Deleted { path } => ChangeKind::Deleted { path: inside(path) },
            ChangeKind::Modified { path } => ChangeKind::Modified { path: inside(path) },
            ChangeKind::Renamed {
                from,
                to,
                similarity,
            } => ChangeKind::Renamed {
                from: inside(from),
                to: inside(to),
                similarity,
            },
        };
        Self {
            kind,
            content: self.content,
        }
    }
}

const NO_NEWLINE: &str = "\\ No newline at end of file";

/// One side of a hunk's header, `12,3` (a count of 1 left out: `12`).
fn hunk_side(text: &str) -> Option<HunkSide> {
    let (start, count) = text.split_once(',').unwrap_or((text, "1"));
    Some(HunkSide {
        start: LineNumber(start.parse().ok()?),
        count: LineCount(count.parse().ok()?),
    })
}

/// A hunk's header, `@@ -12,3 +12,4 @@ …`: its two sides.
fn hunk_header(line: &str) -> Result<(HunkSide, HunkSide)> {
    let refuse = || {
        Error::failed(format!(
            "a hunk header git's patch can't be read by: {line}"
        ))
    };
    let mut parts = line.strip_prefix("@@ -").ok_or_else(refuse)?.split(' ');
    let old = parts.next().and_then(hunk_side).ok_or_else(refuse)?;
    let new = parts
        .next()
        .and_then(|p| p.strip_prefix('+'))
        .and_then(hunk_side)
        .ok_or_else(refuse)?;
    Ok((old, new))
}

/// One file's part of git's patch (its `diff --git` line and what follows, up to the next file's): its content.
fn file_content(section: &[&str]) -> Result<FileContent> {
    if let Some(at) = section.iter().position(|l| *l == "GIT binary patch") {
        return Ok(FileContent::Binary(Some(BinaryPatch::new(
            section[at..].join("\n"),
        ))));
    }
    if section.iter().any(|l| l.starts_with("Binary files ")) {
        return Ok(FileContent::Binary(None));
    }
    let mut hunks: Vec<Hunk> = Vec::new();
    for line in section {
        if line.starts_with("@@ ") {
            let (old, new) = hunk_header(line)?;
            hunks.push(Hunk {
                old,
                new,
                lines: Vec::new(),
            });
            continue;
        }
        // Before the first hunk: the file's headers
        let Some(hunk) = hunks.last_mut() else {
            continue;
        };
        if *line == NO_NEWLINE {
            if let Some(last) = hunk.lines.last_mut() {
                last.end = LineEnd::EndOfFile;
            }
            continue;
        }
        let kind = match line.chars().next() {
            Some(' ') => LineKind::Kept,
            Some('-') => LineKind::Removed,
            Some('+') => LineKind::Added,
            _ => {
                return Err(Error::failed(format!(
                    "a line git's patch can't be read by: {line}"
                )));
            }
        };
        hunk.lines.push(HunkLine {
            kind,
            text: line[1..].to_owned(),
            end: LineEnd::Newline,
        });
    }
    Ok(FileContent::Text(hunks))
}

/// The files of git's `--name-status -z` list: each one's kind, its paths as `shown` makes them (a submodule's under
/// its folder).
fn kinds(listed: &str, shown: &dyn Fn(&str) -> String) -> Result<Vec<ChangeKind>> {
    let path = |field: Option<&str>| -> Result<ProjectPath> {
        let field =
            field.ok_or_else(|| Error::failed("git's list of files ends in a change's middle"))?;
        ProjectPath::parse(&shown(field))
    };
    let mut fields = listed.split('\0').filter(|f| !f.is_empty());
    let mut kinds = Vec::new();
    while let Some(code) = fields.next() {
        let kind = match code.split_at_checked(1) {
            Some(("A", _)) => ChangeKind::Added {
                path: path(fields.next())?,
            },
            Some(("D", _)) => ChangeKind::Deleted {
                path: path(fields.next())?,
            },
            // A change of type (a file made a link) is a change of the file
            Some(("M" | "T", _)) => ChangeKind::Modified {
                path: path(fields.next())?,
            },
            Some(("R", score)) => {
                let similarity = score
                    .parse()
                    .ok()
                    .and_then(|percent| Similarity::percent(percent).ok())
                    .ok_or_else(|| Error::failed(format!("a rename git scored {code}")))?;
                ChangeKind::Renamed {
                    from: path(fields.next())?,
                    to: path(fields.next())?,
                    similarity,
                }
            }
            _ => {
                return Err(Error::failed(format!(
                    "a change git listed as {code}, which atm doesn't read"
                )));
            }
        };
        kinds.push(kind);
    }
    Ok(kinds)
}

/// The file changes of git's list of files and its patch of them, which name the same files in the same order.
///
/// # Errors
/// A list or a patch git's own format doesn't explain, or the two not naming as many files.
pub fn file_changes(
    listed: &str,
    patch: &str,
    shown: &dyn Fn(&str) -> String,
) -> Result<Vec<FileChange>> {
    let kinds = kinds(listed, shown)?;
    let mut sections: Vec<Vec<&str>> = Vec::new();
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            sections.push(Vec::new());
        }
        if let Some(section) = sections.last_mut() {
            section.push(line);
        }
    }
    if sections.len() != kinds.len() {
        return Err(Error::failed(format!(
            "git listed {} files and patched {}",
            kinds.len(),
            sections.len()
        )));
    }
    kinds
        .into_iter()
        .zip(sections)
        .map(|(kind, section)| {
            Ok(FileChange {
                kind,
                content: file_content(&section)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
