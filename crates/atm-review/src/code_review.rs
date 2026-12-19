//! A code review as ADR-018 models it (§3, §4.1): a task, the commit its work starts from (its baseline), and rounds,
//! each one commit and its author's note. Where a round starts is derived (the round before's commit, or the baseline
//! for round 1), and so is every diff a view shows: a [`DiffRecipe`], never stored.
//!
//! A layer with no I/O (ADR-018 §11.1): it reads version control only through the [`VersionControl`] it is given, and
//! the time only as the [`Instant`] it is told, so all of it runs in a unit test on atm-vcs's fake repository.
//!
//! The ADR's `RepoPath` is atm-common's [`atm_common::ProjectPath`], the path version control already names files by.

use std::fmt;
use std::num::NonZeroU32;

use atm_common::review::ReviewRef;
use atm_common::{Error, Instant, ObjectId, Result, TaskKey};
use atm_vcs::{DiffOptions, KeepName, Rev, VersionControl};
use serde::{Deserialize, Serialize};

mod attribution;
pub use attribution::{
    ChangeOwners, CommitOwners, DeletedLine, FileOwners, LineOwner, Owner, PointerOwner, attribute,
};
mod cache;
pub use cache::RecipeCache;
mod changes;
pub use changes::{RoundChange, changes};
mod recipe;
pub use recipe::{DiffRecipe, RecipeKey, RecipeVersion};
mod submodules;
pub use submodules::{PointerChange, SubmodulePointer, SubmodulePointers, SubmoduleState};

/// A commit's full ID: what a round is, and where a review starts. A tree's or a blob's ID is an [`ObjectId`] too,
/// but never one of these.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct CommitId(ObjectId);

impl CommitId {
    /// The commit whose ID is `id`.
    #[must_use]
    pub fn new(id: ObjectId) -> Self {
        Self(id)
    }

    /// The revision version control is asked about it by.
    #[must_use]
    pub fn rev(&self) -> Rev {
        Rev::of(&self.0)
    }

    /// Its object ID.
    #[must_use]
    pub fn object(&self) -> &ObjectId {
        &self.0
    }
}

impl fmt::Display for CommitId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// Text in Markdown, kept as written: a round's note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Markdown(String);

impl Markdown {
    /// `text`, as written.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A round's number: 1 for the first, one more for each after it. Never 0: there is no value for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoundNumber(NonZeroU32);

impl RoundNumber {
    pub const FIRST: Self = Self(NonZeroU32::MIN);

    /// Round `n`; none for 0.
    #[must_use]
    pub fn new(n: u32) -> Option<Self> {
        NonZeroU32::new(n).map(Self)
    }

    /// The round after it.
    ///
    /// # Panics
    /// After round 4,294,967,295: a review never has that many.
    #[must_use]
    pub fn next(self) -> Self {
        Self(self.0.checked_add(1).expect("fewer than 4 billion rounds"))
    }

    /// The round before it; none for round 1.
    #[must_use]
    pub fn previous(self) -> Option<Self> {
        Self::new(self.0.get() - 1)
    }

    /// Its place in a review's list of rounds, numbered from 1 with no gaps.
    fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}

impl fmt::Display for RoundNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// One round of a review: the head of the task's work when it was made, and its author's note (round 1's is the
/// review's description). Nothing about its diff: where it starts is the round before's commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    pub number: RoundNumber,
    pub commit: CommitId,
    pub note: Markdown,
    pub at: Instant,
}

/// The name round `n` of review `reference` keeps its commit under: `rounds/<review>/<n>` (in git,
/// `refs/atm/rounds/CR-7/2`).
///
/// # Errors
/// `Invalid` for a review whose reference can't be part of a name (only letters, digits, `-` and `_` can).
pub fn round_keep(reference: &ReviewRef, n: RoundNumber) -> Result<KeepName> {
    KeepName::new(&["rounds", &reference.0, &n.to_string()]).ok_or_else(|| {
        Error::Invalid(format!(
            "{reference} can't name a keep: only letters, digits, - and _ can"
        ))
    })
}

/// A task's code review: append-only, a round once added never changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeReview {
    reference: ReviewRef,
    task: TaskKey,
    baseline: CommitId,
    rounds: Vec<Round>,
}

impl CodeReview {
    /// The review `reference` of `task`, its work starting at `baseline`, with no round yet.
    #[must_use]
    pub fn new(reference: ReviewRef, task: TaskKey, baseline: CommitId) -> Self {
        Self {
            reference,
            task,
            baseline,
            rounds: Vec::new(),
        }
    }

    #[must_use]
    pub fn reference(&self) -> &ReviewRef {
        &self.reference
    }

    #[must_use]
    pub fn task(&self) -> &TaskKey {
        &self.task
    }

    #[must_use]
    pub fn baseline(&self) -> &CommitId {
        &self.baseline
    }

    /// Its rounds, round 1 first.
    #[must_use]
    pub fn rounds(&self) -> &[Round] {
        &self.rounds
    }

    /// Adds the next round, at `commit`, with its author's note, made at `at`, its commit kept under the round's
    /// [`keep`](Self::keep_name) so a deleted branch or garbage collection never drops it (C13).
    ///
    /// # Errors
    /// `Refused` when `commit` is where the round starts (nothing in it), or doesn't descend from it (rewritten
    /// history is recorded first, ADR-018 §4.6), so every round is a range of real history with something in it;
    /// version control's error when it can't tell (a commit it hasn't) or can't keep the commit (the round's keep
    /// holds another: a review folder copied from another clone's). A refused round keeps nothing.
    pub fn add_round(
        &mut self,
        commit: CommitId,
        note: Markdown,
        at: Instant,
        vcs: &dyn VersionControl,
    ) -> Result<&Round> {
        let number = self.next_round();
        let start = self.start(number);
        if &commit == start {
            return Err(Error::Refused(format!(
                "{}: round {number} would have nothing in it: {commit} is where it starts",
                self.reference
            )));
        }
        if !vcs.is_ancestor(&start.rev(), &commit.rev())? {
            return Err(Error::Refused(format!(
                "{}: round {number}'s commit {commit} doesn't come after {start}, where it starts",
                self.reference
            )));
        }
        vcs.keep(&self.keep_name(number)?, &commit.rev())?;
        self.rounds.push(Round {
            number,
            commit,
            note,
            at,
        });
        // The round just added, at its number's place
        Ok(&self.rounds[number.index()])
    }

    /// Round `n`.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't it.
    pub fn round(&self, n: RoundNumber) -> Result<&Round> {
        self.rounds
            .get(n.index())
            .ok_or_else(|| Error::NotFound(format!("{} has no round {n}", self.reference)))
    }

    /// Where round `n` starts: the round before's commit, or the baseline for round 1.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't round `n`.
    pub fn start_of(&self, n: RoundNumber) -> Result<&CommitId> {
        self.round(n)?;
        Ok(self.start(n))
    }

    /// Round `n`'s own change: from where it starts to its commit.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't round `n`.
    pub fn recipe(&self, n: RoundNumber, options: &DiffOptions) -> Result<DiffRecipe> {
        Ok(DiffRecipe::new(
            self.start_of(n)?,
            &self.round(n)?.commit,
            options,
        ))
    }

    /// Rounds `n` to `m` together: from where `n` starts to `m`'s commit (`n` alone when they are the same).
    ///
    /// # Errors
    /// `Invalid` when `n` comes after `m`; `NotFound` when the review hasn't one of them.
    pub fn span(
        &self,
        n: RoundNumber,
        m: RoundNumber,
        options: &DiffOptions,
    ) -> Result<DiffRecipe> {
        if n > m {
            return Err(Error::Invalid(format!(
                "{}: rounds {n} to {m} run backwards",
                self.reference
            )));
        }
        Ok(DiffRecipe::new(
            self.start_of(n)?,
            &self.round(m)?.commit,
            options,
        ))
    }

    /// The whole review so far: from its baseline to its last round's commit.
    ///
    /// # Errors
    /// `NotFound` when it has no round yet.
    pub fn whole(&self, options: &DiffOptions) -> Result<DiffRecipe> {
        let last = self
            .rounds
            .last()
            .ok_or_else(|| Error::NotFound(format!("{} has no round yet", self.reference)))?;
        Ok(DiffRecipe::new(&self.baseline, &last.commit, options))
    }

    /// The name round `n`'s commit is kept under: `rounds/<review>/<n>` (in git, `refs/atm/rounds/CR-7/2`).
    ///
    /// # Errors
    /// `Invalid` for a review whose reference can't be part of a name (only letters, digits, `-` and `_` can).
    pub fn keep_name(&self, n: RoundNumber) -> Result<KeepName> {
        round_keep(&self.reference, n)
    }

    fn next_round(&self) -> RoundNumber {
        self.rounds
            .last()
            .map_or(RoundNumber::FIRST, |r| r.number.next())
    }

    /// Where round `n` starts, for a round the review has or the next one.
    fn start(&self, n: RoundNumber) -> &CommitId {
        match n.previous() {
            None => &self.baseline,
            Some(before) => &self.rounds[before.index()].commit,
        }
    }
}

#[cfg(test)]
mod tests;
