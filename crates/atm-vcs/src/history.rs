use atm_common::{Error, ObjectId, ProjectPath, Result};

use crate::commit_author::FORMAT as AUTHOR_FORMAT;
use crate::git::failure;
use crate::{CommitAuthor, END_OF_OPTIONS, GitVcs, LITERAL, Rev};

/// A commit of a range: its parents, its message and the files it changes, their paths from the project's root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRecord {
    pub id: ObjectId,
    pub parents: Vec<ObjectId>,
    pub message: String,
    pub paths: Vec<ProjectPath>,
}

impl GitVcs {
    /// A revision's SHA, or none if there is no such commit.
    #[must_use]
    pub fn resolve(&self, rev: &Rev) -> Option<ObjectId> {
        self.ask_object(&[
            "rev-parse",
            "--verify",
            "--quiet",
            END_OF_OPTIONS,
            &format!("{rev}^{{commit}}"),
        ])
    }

    /// The tree a revision names (a commit's, or a tree itself, as a review's rebuilt round is), or none.
    #[must_use]
    pub fn resolve_tree(&self, rev: &Rev) -> Option<ObjectId> {
        self.ask_object(&[
            "rev-parse",
            "--verify",
            "--quiet",
            END_OF_OPTIONS,
            &format!("{rev}^{{tree}}"),
        ])
    }

    /// Whether the commit is an ancestor of HEAD (on the current branch).
    #[must_use]
    pub fn in_history(&self, sha: &Rev) -> bool {
        self.run(&[
            "merge-base",
            "--is-ancestor",
            END_OF_OPTIONS,
            sha.as_str(),
            "HEAD",
        ])
        .is_some_and(|o| o.success())
    }

    /// Whether `ancestor` is in the history of `descendant` (a commit is in its own): what a review round's commit
    /// must be of the commit its round starts at (ADR-018 §4.1).
    ///
    /// # Errors
    /// When git can't tell: either isn't a commit it has (a commit gone), or it can't be run.
    pub fn is_ancestor(&self, ancestor: &Rev, descendant: &Rev) -> Result<bool> {
        let args = [
            "merge-base",
            "--is-ancestor",
            END_OF_OPTIONS,
            ancestor.as_str(),
            descendant.as_str(),
        ];
        let answer = self
            .run(&args)
            .ok_or_else(|| Error::failed("git isn't available"))?;
        match answer.code {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(failure(&args, &answer)),
        }
    }

    /// The commit's message.
    ///
    /// # Errors
    /// When git can't read it.
    pub fn message(&self, sha: &Rev) -> Result<String> {
        self.step(
            &["log", "-1", "--format=%B", END_OF_OPTIONS, sha.as_str()],
            false,
        )
    }

    /// Who wrote the commit, and when.
    ///
    /// # Errors
    /// When git can't read it, or writes what isn't an author.
    pub fn author(&self, sha: &Rev) -> Result<CommitAuthor> {
        let text = self.step(
            &["log", "-1", AUTHOR_FORMAT, END_OF_OPTIONS, sha.as_str()],
            false,
        )?;
        CommitAuthor::read(&text)
            .ok_or_else(|| Error::failed(format!("{sha}'s author can't be read: {text:?}")))
    }

    /// The commits of `base..head`, oldest first, each with its message (ATM-786: which of them are a review's own).
    /// Merges included: a merge's change is from its first parent.
    ///
    /// # Errors
    /// Either isn't a commit, or git fails (or names a commit by something else than its ID).
    pub fn commits_between(&self, base: &Rev, head: &Rev) -> Result<Vec<(ObjectId, String)>> {
        let range = format!("{base}..{head}");
        let listed = self.step(
            &[
                "log",
                "--reverse",
                "--format=%H%x00%B%x00",
                END_OF_OPTIONS,
                range.as_str(),
            ],
            false,
        )?;
        let mut parts = listed.split('\0');
        let mut out = Vec::new();
        while let (Some(sha), Some(message)) = (parts.next(), parts.next()) {
            out.push((ObjectId::parse(sha.trim())?, message.trim().to_string()));
        }
        Ok(out)
    }

    /// The commits of `base..head`, oldest first, each with its parents, its message and the files it changes, in one
    /// listing (ATM-1407: a review of hundreds of commits attributes its lines without asking git once a line). A
    /// merge's files are those it changes from each of its parents.
    ///
    /// # Errors
    /// Either isn't a commit, or git fails, or lists what isn't a commit or a path.
    pub fn commit_records(&self, base: &Rev, head: &Rev) -> Result<Vec<CommitRecord>> {
        let range = format!("{base}..{head}");
        let listed = self.step(
            &[
                "log",
                "--reverse",
                "-m",
                "--no-renames",
                "--name-only",
                "-z",
                "--format=%x01%H%x00%P%x00%B%x00",
                END_OF_OPTIONS,
                range.as_str(),
            ],
            true,
        )?;
        let mut out: Vec<CommitRecord> = Vec::new();
        for record in listed.split('\x01').skip(1) {
            let mut fields = record.split('\0');
            let (Some(id), Some(parents), Some(message)) =
                (fields.next(), fields.next(), fields.next())
            else {
                return Err(Error::failed(format!(
                    "git log listed what isn't a commit: {record:?}"
                )));
            };
            let id = ObjectId::parse(id)?;
            let parents = parents
                .split_whitespace()
                .map(ObjectId::parse)
                .collect::<std::result::Result<Vec<_>, _>>()?;
            let paths = fields
                .map(|path| path.strip_prefix('\n').unwrap_or(path))
                .filter(|path| !path.is_empty())
                .map(|path| ProjectPath::parse(&self.shown_path(path)))
                .collect::<Result<Vec<_>>>()?;
            match out.last_mut() {
                Some(last) if last.id == id => last.paths.extend(paths),
                _ => out.push(CommitRecord {
                    id,
                    parents,
                    message: message.trim().to_owned(),
                    paths,
                }),
            }
        }
        Ok(out)
    }

    /// The commit that first added the file `relative` to the history of `HEAD` (the oldest, when it was removed and
    /// added again); none when the history doesn't have it, or git can't tell (ATM-630: a review's `review.md`, the
    /// commit its task's number is read at).
    #[must_use]
    pub fn first_commit_adding(&self, relative: &str) -> Option<ObjectId> {
        if relative.starts_with('-') {
            return None;
        }
        let listed = self.ask(&[
            LITERAL,
            "log",
            "--diff-filter=A",
            "--reverse",
            "--format=%H",
            "HEAD",
            "--",
            relative,
        ])?;
        listed
            .lines()
            .next()
            .and_then(|sha| ObjectId::parse(sha).ok())
    }

    /// The current commit's SHA; none outside a repository.
    #[must_use]
    pub fn head(&self) -> Option<ObjectId> {
        if self.in_repository() {
            self.resolve(&Rev::head())
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests;
