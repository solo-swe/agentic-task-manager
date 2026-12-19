//! A line's history (ADR-018 §4.8, §7.1): the commits of a range that changed some lines of a file at its end, newest
//! first, as `git log -L <first>,<last>:<path> from..to` lists them. A commit counts when it put lines into the range
//! or took lines out from inside it; the range is followed back through each commit's changes and through renames.

use atm_common::{Error, ObjectId, ProjectPath, Result};

use crate::{END_OF_OPTIONS, GitVcs, LineNumber, Rev};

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
    /// The commits of `from..to` that changed `lines` of `path` (as the project shows it) at `to`, newest first.
    ///
    /// # Errors
    /// A path outside this repository; either end isn't a commit, the file isn't at `to` or hasn't the lines, or git
    /// fails.
    pub fn line_history(
        &self,
        from: &Rev,
        to: &Rev,
        path: &ProjectPath,
        lines: LineRange,
    ) -> Result<Vec<ObjectId>> {
        let inside = self
            .inside_path(path.as_str())
            .ok_or_else(|| Error::Invalid(format!("{path} isn't in this repository")))?;
        let traced = format!("{},{}:{inside}", lines.first.0, lines.last.0);
        // A range whose ends are one commit has nothing in it, and git refuses it (`c..c`): `c` is asked alone, for
        // its refusals (a file or lines it hasn't), and what it lists isn't the range's
        let empty = self
            .resolve(from)
            .is_some_and(|f| self.resolve(to) == Some(f));
        let range = if empty {
            to.to_string()
        } else {
            format!("{from}..{to}")
        };
        let mut args = vec![
            "-c",
            "core.quotepath=off",
            "log",
            "--format=%H",
            "--no-patch",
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
        listed
            .lines()
            .filter(|line| !line.is_empty())
            .map(|sha| {
                ObjectId::parse(sha).map_err(|_| {
                    Error::failed(format!("git log's output isn't as expected: {sha}"))
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
