//! A line's history (ADR-018 §4.8, §7.1): the commits of a range that changed some lines of a file at its end, newest
//! first, as `git log -L <first>,<last>:<path> from..to` lists them, each with the lines it changed, as its parent had
//! them. A commit counts when it put lines into the range or took lines out from inside it; the range is followed back
//! through each commit's changes and through renames.

use atm_common::{Error, ObjectId, ProjectPath, Result};

use crate::{END_OF_OPTIONS, GitVcs, LineNumber, Rev};

/// A commit of a range's history, and the lines it changed into the range's, as they were just before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineStep {
    pub commit: ObjectId,
    /// None for the commit that added the lines (or the root commit): nothing was there before it.
    pub before: Option<ParentLines>,
}

/// Lines of a file in a commit's parent: those the commit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentLines {
    pub commit: ObjectId,
    pub path: ProjectPath,
    pub lines: LineRange,
}

/// What `git log -L` prints before each commit's patch, with the commit and its parents.
const STEP: &str = "atm-step ";

/// Lines of a file, from the first to the last, both included; never the other way round.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LineRange {
    first: LineNumber,
    last: LineNumber,
}

impl LineRange {
    /// The lines `first` to `last`; none when `first` is after `last`, or either is line 0, which no file has.
    #[must_use]
    pub fn new(first: LineNumber, last: LineNumber) -> Option<Self> {
        (first.0 >= 1 && first <= last).then_some(Self { first, last })
    }

    /// Its first line.
    #[must_use]
    pub fn first(self) -> LineNumber {
        self.first
    }

    /// Its last line.
    #[must_use]
    pub fn last(self) -> LineNumber {
        self.last
    }
}

impl GitVcs {
    /// The commits of `from..to` that changed `lines` of `path` (as the project shows it) at `to`, newest first, each
    /// with the lines it changed as its parent had them; with no `from`, every commit back to the one that added them.
    ///
    /// # Errors
    /// A path outside this repository; either end isn't a commit, the file isn't at `to` or hasn't the lines, or git
    /// fails.
    pub fn line_history(
        &self,
        from: Option<&Rev>,
        to: &Rev,
        path: &ProjectPath,
        lines: LineRange,
    ) -> Result<Vec<LineStep>> {
        let inside = self
            .inside_path(path.as_str())
            .ok_or_else(|| Error::Invalid(format!("{path} isn't in this repository")))?;
        let traced = format!("{},{}:{inside}", lines.first.0, lines.last.0);
        // A range whose ends are one commit has nothing in it, and git refuses it (`c..c`): `c` is asked alone, for
        // its refusals (a file or lines it hasn't), and what it lists isn't the range's
        let empty = from.is_some_and(|from| {
            self.resolve(from)
                .is_some_and(|f| self.resolve(to) == Some(f))
        });
        let range = match from {
            Some(from) if !empty => format!("{from}..{to}"),
            _ => to.to_string(),
        };
        // The prefixes and colors said, whatever the user's diff settings are
        let mut args = vec![
            "-c",
            "core.quotepath=off",
            "log",
            "--format=atm-step %H %P",
            "--no-color",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "-L",
            &traced,
        ];
        if empty {
            args.push("--max-count=1");
        }
        args.extend([END_OF_OPTIONS, &range]);
        let listed = self.step(&args, false)?;
        if empty {
            return Ok(Vec::new());
        }
        line_steps(&listed, |inside| self.shown_path(inside))
    }
}

/// The steps `git log -L` printed: each commit's line, then its patch of the range, whose header names the file in the
/// parent (`--- a/<path>`, `/dev/null` where it was added) and whose first hunk the lines there (`@@ -<start>,<count>`).
fn line_steps(listed: &str, shown: impl Fn(&str) -> String) -> Result<Vec<LineStep>> {
    let odd = |line: &str| Error::failed(format!("git log's output isn't as expected: {line}"));
    let mut steps = Vec::new();
    // The step being read: its parent, its file there, and whether its hunk was read
    let mut open: Option<(Option<ObjectId>, Option<String>, bool)> = None;
    for line in listed.lines() {
        if let Some(ids) = line.strip_prefix(STEP) {
            let mut ids = ids.split(' ');
            let commit = ids
                .next()
                .and_then(|sha| ObjectId::parse(sha).ok())
                .ok_or_else(|| odd(line))?;
            let parent = ids.next().and_then(|sha| ObjectId::parse(sha).ok());
            steps.push(LineStep {
                commit,
                before: None,
            });
            open = Some((parent, None, false));
            continue;
        }
        let Some((parent, file, read)) = open.as_mut() else {
            return Err(odd(line));
        };
        if *read {
            continue;
        }
        if let Some(old) = line.strip_prefix("--- ") {
            *file = old.strip_prefix("a/").map(&shown);
        } else if let Some(hunk) = line.strip_prefix("@@ -") {
            *read = true;
            let old = hunk.split(' ').next().unwrap_or_default();
            let (start, count) = old.split_once(',').unwrap_or((old, "1"));
            let (start, count) = (start.parse::<u32>(), count.parse::<u32>());
            let (Ok(start), Ok(count)) = (start, count) else {
                return Err(odd(line));
            };
            if let (Some(parent), Some(file), Some(lines)) = (
                parent.clone(),
                file.take(),
                LineRange::new(
                    LineNumber(start),
                    LineNumber((start + count).saturating_sub(1)),
                ),
            ) && let Some(step) = steps.last_mut()
            {
                step.before = Some(ParentLines {
                    commit: parent,
                    path: ProjectPath::parse(&file).map_err(|_| odd(line))?,
                    lines,
                });
            }
        }
    }
    Ok(steps)
}

#[cfg(test)]
mod tests;
