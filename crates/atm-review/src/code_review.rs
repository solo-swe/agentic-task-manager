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

use atm_common::review::{ChainId, ReviewRef};
use atm_common::{Actor, Error, Instant, ObjectId, ProjectPath, Result, TaskHandle};
use atm_vcs::{DiffOptions, KeepName, Rev, VersionControl};
use serde::{Deserialize, Serialize};

mod annotation;
pub use annotation::{
    AnchoredChain, Annotator, ChainIndex, ChainRef, FileAnnotation, LineAnnotation, LineChain,
    LineChange, LineSummary, LineVersion, ReviewIndex, RoundCommits, RoundRef, RoundSpan,
    ShownFile, annotate, annotate_file,
};
mod anchor;
pub use anchor::{
    Anchor, FileVersion, LivePosition, Placement, Snippet, anchor_at, live_anchor_at, place,
    working_anchor_at,
};
mod chain;
pub use chain::{
    Chain, ChainLines, ChainPlace, Comment, CommentContent, CommentKind, CommentState, Resolution,
};
mod review_data;
pub use review_data::{ReviewData, ReviewTitle};
mod identity;
pub(crate) use identity::ordinal;
pub use identity::{ReviewIdentity, ReviewModel};
mod live;
pub use live::{LiveReview, reanchor_live};
mod attribution;
pub use attribution::{
    ChangeOwners, CommitOwners, DeletedLine, FileOwners, LineOwner, Owner, PointerOwner, attribute,
};
mod cache;
pub use cache::RecipeCache;
mod changes;
pub use changes::{RoundChange, changes};
mod recipe;
pub use recipe::{DiffRecipe, RecipeKey, RecipeVersion, VersionTree};
mod version;
pub use version::{CodeVersion, CommitCodeVersion, DiffCodeVersion};
mod submodules;
pub use submodules::{PointerChange, SubmodulePointer, SubmodulePointers, SubmoduleState};
mod rewrite;
pub use rewrite::{
    CommitPair, CommitSpan, FileMoves, HistoryEdit, LineMoves, MovedHunk, Rewrite, RewriteId,
    RewriteSource, RewrittenCommit, rewrite_map,
};

/// A commit's full ID: what a round is, and where a review starts. A tree's or a blob's ID is an [`ObjectId`] too,
/// but never one of these.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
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
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, specta::Type,
)]
#[serde(transparent)]
pub struct RoundNumber(NonZeroU32);

impl RoundNumber {
    pub const FIRST: Self = Self(NonZeroU32::MIN);

    /// Round `n`; none for 0.
    #[must_use]
    pub fn new(n: u32) -> Option<Self> {
        NonZeroU32::new(n).map(Self)
    }

    /// Its number.
    #[must_use]
    pub fn get(self) -> u32 {
        self.0.get()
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

/// What a round says: its number, its version of the code (the head of the task's work when it was made, for every
/// round atm makes now), who made it (CR-520 c18: the round picker shows them) and its note (round 1's is the review's
/// description). Nothing about its diff: where it starts is the round before's version. What a round is given as to
/// its store, which stamps the time it keeps it (CR-520 c31).
#[derive(Debug, Clone)]
pub struct RoundContent {
    pub number: RoundNumber,
    pub version: Box<dyn CodeVersion>,
    pub note: Markdown,
    pub by: Actor,
}

/// What a new round is made of, before its review numbers it (ATM-1177): its version of the code, the submodule its
/// commits are in (none for the project's own, ATM-583), who makes it and its note. A review's first round, and every
/// round after, is opened from one; a live review's working copy is one too, never stored.
#[derive(Debug, Clone)]
pub struct Increment {
    pub version: Box<dyn CodeVersion>,
    pub submodule: Option<atm_common::ProjectPath>,
    pub note: Markdown,
    pub by: Actor,
}

impl Increment {
    /// The change it stores, as a diff: a working tree's or files'; none for a commit round, which stores none.
    #[must_use]
    pub fn stored_change(&self) -> Option<&crate::model::Patch> {
        self.version
            .as_any()
            .downcast_ref::<DiffCodeVersion>()
            .map(|change| &change.patch)
    }
}

// By hand: a derived comparison can't compare a boxed trait object in place
impl PartialEq for Increment {
    fn eq(&self, other: &Self) -> bool {
        self.version.same_as(&*other.version)
            && self.submodule == other.submodule
            && self.note == other.note
            && self.by == other.by
    }
}

// By hand: a derived comparison can't compare a boxed trait object in place
impl PartialEq for RoundContent {
    fn eq(&self, other: &Self) -> bool {
        self.number == other.number
            && self.version.same_as(&*other.version)
            && self.note == other.note
            && self.by == other.by
    }
}

impl Eq for RoundContent {}

/// One round of a review, as its store keeps it: what it says, and when the store kept it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Round {
    pub content: RoundContent,
    pub at: Instant,
}

impl Round {
    /// The change it stored, for a round of the working copy or of files (from before rounds were commits); none for a
    /// round at a commit, whose change is between commits.
    #[must_use]
    pub fn stored_change(&self) -> Option<&crate::model::Patch> {
        self.content
            .version
            .as_any()
            .downcast_ref::<DiffCodeVersion>()
            .map(|diff| &diff.patch)
    }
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

/// A code review: what it says about itself, the tasks it decides and those it only mentions, its rounds,
/// append-only (a round once added never changes), and its chains of comments, drafts among them.
#[derive(Debug, Clone)]
pub struct CodeReview {
    identity: ReviewIdentity,
    pub data: ReviewData,
    /// The tasks it decides (CR-520 c8): its approval approves them, and a line of its change is attributed to the
    /// task of the commit that made it. Usually one; none for a review of no task (an analysis to talk over). By key,
    /// or by ID in a project whose tasks have no keys.
    pub covers: Vec<TaskHandle>,
    /// Tasks it mentions, for information only: nothing it decides.
    pub references: Vec<TaskHandle>,
    /// The submodule whose repository its commits are in, by its folder (CR-520 c18: a review opened inside one);
    /// none for the project's own. One for the whole review: rounds of two repositories don't compare.
    pub submodule: Option<ProjectPath>,
    /// Where its work starts, round 1's start: a commit for every review atm opens now; no files, for an old review
    /// of files reviewed whole.
    baseline: Box<dyn CodeVersion>,
    rounds: Vec<Round>,
    chains: Vec<Chain>,
}

// By hand, as `Round`'s: its baseline is a boxed version
impl PartialEq for CodeReview {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity
            && self.data == other.data
            && self.covers == other.covers
            && self.references == other.references
            && self.submodule == other.submodule
            && self.baseline.same_as(&*other.baseline)
            && self.rounds == other.rounds
            && self.chains == other.chains
    }
}

impl Eq for CodeReview {}

impl CodeReview {
    /// The review `identity` is, as `data` says, of the tasks it `covers`, its work starting at the commit `baseline`,
    /// mentioning no task, with no round and no chain yet.
    #[must_use]
    pub fn new(
        identity: ReviewIdentity,
        data: ReviewData,
        covers: Vec<TaskHandle>,
        baseline: CommitId,
    ) -> Self {
        Self::starting_at(
            identity,
            data,
            covers,
            Box::new(CommitCodeVersion { commit: baseline }),
        )
    }

    /// The review as [`new`](Self::new) opens it, its work starting at `baseline`, any version: what a store reads
    /// back, an old review of files reviewed whole starting at no files.
    #[must_use]
    pub fn starting_at(
        identity: ReviewIdentity,
        data: ReviewData,
        covers: Vec<TaskHandle>,
        baseline: Box<dyn CodeVersion>,
    ) -> Self {
        Self {
            identity,
            data,
            covers,
            references: Vec::new(),
            submodule: None,
            baseline,
            rounds: Vec::new(),
            chains: Vec::new(),
        }
    }

    /// Its chains, oldest first, drafts included: [`Chain::visible_to`] says whose eyes each is for.
    #[must_use]
    pub fn chains(&self) -> &[Chain] {
        &self.chains
    }

    /// Adds `chain`.
    ///
    /// # Errors
    /// `Refused` when the review has a chain of its ID already, or hasn't the round it was made in.
    pub fn add_chain(&mut self, chain: Chain) -> Result<()> {
        if self.chains.iter().any(|c| c.id == chain.id) {
            return Err(Error::Refused(format!(
                "{} has a chain {} already",
                self.identity.reference, chain.id.0
            )));
        }
        if self.rounds.get(chain.place.made_in.index()).is_none() {
            return Err(Error::Refused(format!(
                "{}: chain {} is made in round {}, which it hasn't",
                self.identity.reference, chain.id.0, chain.place.made_in
            )));
        }
        self.chains.push(chain);
        Ok(())
    }

    /// Chain `id`, to reply in, publish a draft of or resolve.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't it.
    pub fn chain_mut(&mut self, id: &ChainId) -> Result<&mut Chain> {
        let reference = &self.identity.reference;
        self.chains
            .iter_mut()
            .find(|c| &c.id == id)
            .ok_or_else(|| Error::NotFound(format!("{reference} has no chain {}", id.0)))
    }

    /// Whether `reader` may approve it: refused while a chain they can see is open, one begun by a draft of their own
    /// included (ATM-1135). A draft is a comment in the review, so this is the one check, with nothing joined in from
    /// elsewhere; the page, the CLI and the REST route all ask it.
    ///
    /// # Errors
    /// `Refused`, naming every open chain `reader` can see.
    pub fn approval(&self, reader: &Actor) -> Result<()> {
        let open: Vec<&str> = self
            .chains
            .iter()
            .filter(|chain| chain.resolution.is_none() && chain.visible_to(reader))
            .map(|chain| chain.id.0.as_str())
            .collect();
        if open.is_empty() {
            return Ok(());
        }
        Err(Error::Refused(format!(
            "{} can't be approved while comments are open: {}",
            self.identity.reference,
            open.join(", ")
        )))
    }

    #[must_use]
    pub fn identity(&self) -> &ReviewIdentity {
        &self.identity
    }

    #[must_use]
    pub fn reference(&self) -> &ReviewRef {
        &self.identity.reference
    }

    /// Referred to as `reference` from now: what its store calls it while another review has its number.
    pub fn refer_to_as(&mut self, reference: ReviewRef) {
        self.identity.reference = reference;
    }

    /// Numbered `number` from now, and referred to as `CR-<number>`: the number its store gave it when it kept it.
    pub fn renumber(&mut self, number: u32) {
        self.identity = ReviewIdentity::numbered(self.identity.id.clone(), number);
    }

    /// Its chains, to change or remove one in place (a store's edit or removal of a comment).
    pub(crate) fn chains_mut(&mut self) -> &mut Vec<Chain> {
        &mut self.chains
    }

    #[must_use]
    pub fn baseline(&self) -> &dyn CodeVersion {
        &*self.baseline
    }

    /// Its rounds, round 1 first.
    #[must_use]
    pub fn rounds(&self) -> &[Round] {
        &self.rounds
    }

    /// Adds the next round, at `commit`, with its note, made by `by` at `at`, its commit kept under the round's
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
        (by, at): (Actor, Instant),
        vcs: &dyn VersionControl,
    ) -> Result<&Round> {
        let number = self.next_round();
        let start = self.start(number);
        if start.commit() == Some(&commit) {
            return Err(Error::Refused(format!(
                "{}: round {number} would have nothing in it: {commit} is where it starts",
                self.identity.reference
            )));
        }
        // After a round that named no commit, a round comes after the commit that round's change was taken against;
        // after files reviewed whole, which are on no commit, any commit does
        if let Some(point) = start.history_point()
            && !vcs.is_ancestor(&point.rev(), &commit.rev())?
        {
            return Err(Error::Refused(format!(
                "{}: round {number}'s commit {commit} doesn't come after {point}, where it starts",
                self.identity.reference
            )));
        }
        vcs.keep(&self.keep_name(number)?, &commit.rev())?;
        self.rounds.push(Round {
            content: RoundContent {
                number,
                version: Box::new(CommitCodeVersion { commit }),
                note,
                by,
            },
            at,
        });
        // The round just added, at its number's place
        Ok(&self.rounds[number.index()])
    }

    /// `round` as its store kept it: checked when it was added, so only its place is checked here (its version of the
    /// code, a commit kept or an old review's stored change, is not asked of version control again).
    ///
    /// # Errors
    /// `Refused` when its number isn't the review's next.
    pub fn restore_round(&mut self, round: Round) -> Result<()> {
        let next = self.next_round();
        if round.content.number != next {
            return Err(Error::Refused(format!(
                "{}: round {} read back where round {next} comes",
                self.identity.reference, round.content.number
            )));
        }
        self.rounds.push(round);
        Ok(())
    }

    /// Round `n`.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't it.
    pub fn round(&self, n: RoundNumber) -> Result<&Round> {
        self.rounds
            .get(n.index())
            .ok_or_else(|| Error::NotFound(format!("{} has no round {n}", self.identity.reference)))
    }

    /// Where round `n` starts: the round before's version, or the baseline for round 1.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't round `n`.
    pub fn start_of(&self, n: RoundNumber) -> Result<&dyn CodeVersion> {
        self.round(n)?;
        Ok(self.start(n))
    }

    /// Round `n`'s own change: from where it starts to its version.
    ///
    /// # Errors
    /// `NotFound` when the review hasn't round `n`; version control's, when it can't make a version's files.
    pub fn recipe(
        &self,
        n: RoundNumber,
        options: &DiffOptions,
        vcs: &dyn VersionControl,
    ) -> Result<DiffRecipe> {
        self.span(n, n, options, vcs)
    }

    /// Rounds `n` to `m` together: from where `n` starts to `m`'s version (`n` alone when they are the same).
    ///
    /// # Errors
    /// `Invalid` when `n` comes after `m`; `NotFound` when the review hasn't one of them; version control's, when it
    /// can't make a version's files.
    pub fn span(
        &self,
        n: RoundNumber,
        m: RoundNumber,
        options: &DiffOptions,
        vcs: &dyn VersionControl,
    ) -> Result<DiffRecipe> {
        if n > m {
            return Err(Error::Invalid(format!(
                "{}: rounds {n} to {m} run backwards",
                self.identity.reference
            )));
        }
        Ok(DiffRecipe::new(
            &self.start_of(n)?.tree(vcs)?,
            &self.round(m)?.content.version.tree(vcs)?,
            options,
        ))
    }

    /// The whole review so far: from its baseline to its last round's version.
    ///
    /// # Errors
    /// `NotFound` when it has no round yet; version control's, when it can't make the last version's files.
    pub fn whole(&self, options: &DiffOptions, vcs: &dyn VersionControl) -> Result<DiffRecipe> {
        let last = self.rounds.last().ok_or_else(|| {
            Error::NotFound(format!("{} has no round yet", self.identity.reference))
        })?;
        Ok(DiffRecipe::new(
            &self.baseline.tree(vcs)?,
            &last.content.version.tree(vcs)?,
            options,
        ))
    }

    /// The name round `n`'s commit is kept under: `rounds/<review>/<n>` (in git, `refs/atm/rounds/CR-7/2`).
    ///
    /// # Errors
    /// `Invalid` for a review whose reference can't be part of a name (only letters, digits, `-` and `_` can).
    pub fn keep_name(&self, n: RoundNumber) -> Result<KeepName> {
        round_keep(&self.identity.reference, n)
    }

    /// The number its next round takes: one after its last.
    #[must_use]
    pub fn next_round(&self) -> RoundNumber {
        self.rounds
            .last()
            .map_or(RoundNumber::FIRST, |r| r.content.number.next())
    }

    /// Where round `n` starts, for a round the review has or the next one.
    fn start(&self, n: RoundNumber) -> &dyn CodeVersion {
        match n.previous() {
            None => &*self.baseline,
            Some(before) => &*self.rounds[before.index()].content.version,
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
