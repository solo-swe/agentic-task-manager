use std::sync::Arc;

use atm_common::{Error, ProjectPath, Result};
use atm_vcs::{LineNumber, LineOrigin, LineRange, Rev, ReverseBlameLine, VersionControl};

use super::CommitId;

/// A file as it is in one commit: the commit, and the path the file has there. A path alone says nothing about which
/// file it is: the same path may name another file in another commit, and a file may have another path there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileVersion {
    pub commit: CommitId,
    pub path: ProjectPath,
}

/// The lines a comment was made on, as they were: shown with it once they are gone. Lines joined by `\n`, with no
/// newline after the last.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Snippet(String);

impl Snippet {
    fn of(text: &str, lines: LineRange, path: &ProjectPath) -> Result<Self> {
        let all: Vec<&str> = text.lines().collect();
        let (first, last) = (lines.first().0 as usize, lines.last().0 as usize);
        if last > all.len() {
            return Err(Error::Invalid(format!(
                "lines {first} to {last} aren't in {path}: it has {} lines",
                all.len()
            )));
        }
        Ok(Self(all[first - 1..last].join("\n")))
    }

    /// Lines as a store kept them, or an old review quoted them: `\r\n` read as `\n`, with no newline after the last.
    #[must_use]
    pub fn new(lines: &str) -> Self {
        Self(
            lines
                .replace("\r\n", "\n")
                .trim_end_matches('\n')
                .to_owned(),
        )
    }

    /// The lines, joined by `\n`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// A line of a file not committed yet, as a live review shows it: the path, its number in the working copy, and its
/// text, by which it is found in the commit that takes it in (§4.7).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LivePosition {
    pub path: ProjectPath,
    pub line: LineNumber,
    pub content: String,
}

/// Where a chain points.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// Lines of a committed file: the first one's blame origin.
    Line(LineOrigin),
    /// Lines of a file not committed yet: the first one, in the working copy.
    Live(LivePosition),
    /// A whole file.
    File(FileVersion),
    /// The whole review.
    Review,
}

impl Anchor {
    /// The file it points into, by the path it has where the anchor names it; none for the whole review.
    #[must_use]
    pub fn path(&self) -> Option<&ProjectPath> {
        match self {
            Self::Line(origin) => Some(&origin.path),
            Self::Live(position) => Some(&position.path),
            Self::File(file) => Some(&file.path),
            Self::Review => None,
        }
    }
}

/// The anchor of a comment made on `lines` of a file as shown (a round's commit, the path the file has there): the
/// first line's blame origin, whatever commit last changed it, renames followed back. A line nobody changed in the
/// review's range is anchored the same way, to a commit older than its baseline. The snippet is kept with it.
///
/// # Errors
/// The file isn't in the commit, or the lines aren't all in it; version control's, when it can't blame the file.
pub fn anchor_at(
    shown: &FileVersion,
    lines: LineRange,
    vcs: &dyn VersionControl,
) -> Result<(Anchor, Snippet)> {
    let text = vcs
        .file_in(&shown.commit.rev(), shown.path.as_str())
        .ok_or_else(|| Error::Invalid(format!("{} isn't in {}", shown.path, shown.commit)))?;
    let snippet = Snippet::of(&text, lines, &shown.path)?;
    let origin = vcs
        .line_origins(&shown.commit.rev(), &shown.path)?
        .into_iter()
        .nth(lines.first().0 as usize - 1)
        .ok_or_else(|| {
            Error::failed(format!(
                "version control's blame of {} has no line {}",
                shown.path,
                lines.first().0
            ))
        })?;
    Ok((Anchor::Line(origin), snippet))
}

/// The anchor of a comment made on `lines` of a file not committed yet, its text in the working copy `working`: the
/// first line, by its number and its text.
///
/// # Errors
/// The lines aren't all in the text.
pub fn live_anchor_at(
    path: &ProjectPath,
    lines: LineRange,
    working: &str,
) -> Result<(Anchor, Snippet)> {
    let snippet = Snippet::of(working, lines, path)?;
    let content = snippet.text().lines().next().unwrap_or_default().to_owned();
    let at = LivePosition {
        path: path.clone(),
        line: lines.first(),
        content,
    };
    Ok((Anchor::Live(at), snippet))
}

/// The anchor of a comment made on `lines` of `path` as the working copy has it (a live review's, ADR-018 §4.7, C12):
/// the first line's blame origin when it is committed already, as on any commit; otherwise `Live`, by its number and
/// text. The snippet is kept with it.
///
/// # Errors
/// The working copy hasn't the file, or the lines aren't all in it; version control's, when it can't blame the file.
pub fn working_anchor_at(
    path: &ProjectPath,
    lines: LineRange,
    vcs: &dyn VersionControl,
) -> Result<(Anchor, Snippet)> {
    let bytes = vcs.read_file(path)?;
    let working = String::from_utf8_lossy(&bytes);
    let (live, snippet) = live_anchor_at(path, lines, &working)?;
    let committed = vcs
        .working_line_origins(path)?
        .into_iter()
        .nth(lines.first().0 as usize - 1)
        .flatten();
    Ok((committed.map_or(live, Anchor::Line), snippet))
}

/// Where a line-anchored chain shows in a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// The anchored line is there, at `line` of the file's `path` there.
    On { path: ProjectPath, line: LineNumber },
    /// A later commit, `by`, changed or deleted the line, or deleted its file: shown outdated, with the snippet,
    /// naming that commit.
    Outdated { by: CommitId },
    /// The anchor's commit isn't in the commit's history (gone, or rewritten, §6 C10): shown outdated, with the
    /// snippet.
    Lost,
}

/// Where the chain anchored at `anchor` shows in `head`: its line followed forward from the origin to `head`, renames
/// followed, as version control's reverse blame follows it.
///
/// # Errors
/// Version control's, when it can't follow the file from a commit in `head`'s history.
pub fn place(anchor: &LineOrigin, head: &CommitId, vcs: &dyn VersionControl) -> Result<Placement> {
    place_with(anchor, head, vcs, |from, to| {
        vcs.blame_reverse(from, to, &anchor.path).map(Arc::new)
    })
}

/// As [`place`], the anchor's file followed from its commit to `head` by `fates`, which may give a reverse blame it
/// made for another chain of the same file and commits.
///
/// # Errors
/// Version control's, or `fates`', when the file can't be followed from a commit in `head`'s history.
pub fn place_with(
    anchor: &LineOrigin,
    head: &CommitId,
    vcs: &dyn VersionControl,
    fates: impl FnOnce(&Rev, &Rev) -> Result<Arc<Vec<ReverseBlameLine>>>,
) -> Result<Placement> {
    let origin = CommitId::new(anchor.commit.clone());
    if vcs.resolve(&origin.rev()).is_none() || !vcs.is_ancestor(&origin.rev(), &head.rev())? {
        return Ok(Placement::Lost);
    }
    let fates = fates(&origin.rev(), &head.rev())?;
    let fate = fates.iter().find(|fate| fate.line == anchor.line);
    Ok(match fate {
        None => Placement::Lost,
        Some(fate) => match &fate.deleted_by {
            Some(by) => Placement::Outdated {
                by: CommitId::new(by.clone()),
            },
            None => Placement::On {
                path: fate.last.path.clone(),
                line: fate.last.line,
            },
        },
    })
}

#[cfg(test)]
mod tests;
