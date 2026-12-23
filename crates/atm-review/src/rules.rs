//! Who may do what to a review, and when (docs/code-review-design.md §3.2's state diagram, §3.4's resolving), above any
//! [`ReviewStore`], so every store keeps the same rules. A review's decision (approve, request changes) is a
//! reviewer's: for an agent's review, the user's (I23); agents comment and reply.

use atm_common::{Error, Result};

use crate::code_review::{
    CodeReview, CommentContent, CommentKind, CommentState, CommitId, DiffCodeVersion, Increment,
    LiveReview, Markdown, ReviewData, ReviewModel,
};
use crate::model::{Actor, Anchor, CommentId, FileStatus, ReviewHeader, ReviewRef, Status};
use crate::records::{
    change_data, keep_opened, keep_opened_live, new_comment, place_of, record, reply_to,
    round_content, start_chain,
};
use crate::store::{ChainRevision, ReviewRevision, ReviewStore, RoundRevision};

/// What a reviewer submits (§3.11's *Submit*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Approved: every top-level comment must be resolved (ATM-1135).
    Approve,
    /// Sent back for fixes.
    RequestChanges,
    /// Only a comment on the review as a whole; the status stays.
    Comment,
}

/// A project's reviews, through a store, with the rules kept.
pub struct Reviews<'a, S: ReviewStore + ?Sized> {
    store: &'a mut S,
}

fn refused(message: impl Into<String>) -> Error {
    Error::Refused(message.into())
}

/// Comment `id` of `review`, published, with its chain.
fn published<'r>(
    review: &'r ReviewModel,
    id: &CommentId,
) -> Result<(
    &'r crate::code_review::Chain,
    &'r crate::code_review::CommentContent,
)> {
    review
        .published_comment(id)
        .map(|(chain, comment)| (chain, &comment.content))
        .ok_or_else(|| Error::NotFound(format!("no comment {id}")))
}

/// Comment `id` of `review`, a draft of `by`'s.
fn own_draft(review: &ReviewModel, id: &CommentId, by: &Actor) -> Result<CommentContent> {
    review
        .chains()
        .iter()
        .flat_map(crate::code_review::Chain::comments)
        .map(|c| &c.content)
        .find(|c| &c.id == id && c.state == CommentState::Draft && &c.author == by)
        .cloned()
        .ok_or_else(|| {
            Error::NotFound(format!(
                "you have no draft {id} on {}",
                review.identity().reference
            ))
        })
}

fn not_now(review: &ReviewModel, what: &str) -> Error {
    Error::failed(format!(
        "{} is {}: it can't {what}",
        review.identity().reference,
        review.data().status.name().replace('_', " ")
    ))
}

/// Whether `who` is whose change the review `data` is of (none is, while that isn't known).
#[must_use]
pub fn is_author(data: &ReviewData, who: &Actor) -> bool {
    data.author.as_ref() == Some(who)
}

/// Whether `who` answers the review `data` is of now (ATM-1155): its worker, else its author.
#[must_use]
pub fn answers(data: &ReviewData, who: &Actor) -> bool {
    data.answered_by() == Some(who)
}

/// Whether `who` decides the review `data` is of: one of its reviewers; with none named, anyone but its author and its
/// worker (no one decides work they answer for, ATM-1155).
#[must_use]
pub fn decides(data: &ReviewData, who: &Actor) -> bool {
    if data.reviewers.is_empty() {
        !is_author(data, who) && data.worker.as_ref().map(|take| &take.by) != Some(who)
    } else {
        data.reviewers.contains(who)
    }
}

/// Whether `by` may change the text of comment `id`, written by `author`, of `kind` (ATM-723, the one rule the page's
/// Edit shows by): a comment of their own, not a poke (a nudge has no text to change). An ended review's too
/// (ATM-1111): talk goes on after a decision.
///
/// # Errors
/// Why not, in the words the page shows.
pub fn may_edit(id: &CommentId, author: &Actor, kind: CommentKind, by: &Actor) -> Result<()> {
    if kind == CommentKind::Poke {
        return Err(refused(format!("{id} is a poke: it has no text to edit")));
    }
    if author != by {
        return Err(refused(format!("{id} is {author}'s to edit")));
    }
    Ok(())
}

/// Whether a comment can land on `anchor`, where the page placed it, in `review` (the one rule a comment and a
/// reviewer's draft are both checked by, ATM-1127): a round the review has, lines running forwards from line 1, and a
/// file with no control character in its path. On a round at a commit, any file the page shows (ATM-1130): whether the
/// commit has it is version control's to say, where the comment is anchored to its line's blame origin. On a round that
/// stored its change (an older atm's, CR-520 c13), a file some view of that round shows: one the changes stored by the
/// rounds up to it changed, a renamed file's old path too; any, once a round up to it is a commit, which is version
/// control's to say again.
///
/// # Errors
/// Which of those it isn't, in the words the page shows.
pub fn check_anchor(review: &ReviewModel, anchor: &Anchor) -> Result<()> {
    let reference = &review.identity().reference;
    // A live review has no rounds (ATM-1123): its comments are on the working copy, made on none; every other review's
    // are made on one of its rounds
    let on = match anchor.round {
        None if is_live_review(review) => None,
        None => {
            return Err(Error::Invalid(format!(
                "a comment on {reference} is made on one of its rounds"
            )));
        }
        Some(round) => match review
            .rounds()
            .iter()
            .find(|r| r.content.number.get() == round)
        {
            Some(on) => Some((on, round)),
            None => {
                return Err(Error::Invalid(format!("{reference} has no round {round}")));
            }
        },
    };
    // Lines run forwards from line 1 (ATM-670, audit R4: (5, 3) panicked the page that placed the comment)
    if let Some((first, last)) = anchor.lines
        && (first == 0 || last < first)
    {
        return Err(Error::Invalid(format!(
            "a comment's lines run from the first to the last, from line 1: not {first}-{last}"
        )));
    }
    // A path has no control character: comments.md's heading carries it, so a newline in it could add a heading or a
    // comment of its own (ATM-658, I31)
    if let Some(path) = &anchor.path {
        if path.chars().any(char::is_control) {
            return Err(Error::Invalid(
                "a comment's file can't have a control character (a newline, a tab, …) in its path"
                    .into(),
            ));
        }
        // A live review's file, any the working copy has: version control's to say, where it is anchored
        let Some((on, round)) = on else {
            return Ok(());
        };
        if on.content.version.commit().is_some() {
            return Ok(());
        }
        // A view of round N holds the files rounds up to N changed (a renamed file's old path too: its old side)
        let up_to: Vec<_> = review
            .rounds()
            .iter()
            .map(|r| &r.content)
            .filter(|r| r.number.get() <= round)
            .collect();
        if up_to.iter().any(|r| r.version.commit().is_some()) {
            return Ok(());
        }
        let shown = up_to
            .iter()
            .filter_map(|r| r.version.as_any().downcast_ref::<DiffCodeVersion>())
            .flat_map(|stored| crate::wire::files_of(&stored.patch.0))
            .any(|f| {
                &f.path == path || matches!(&f.status, FileStatus::Renamed { from } if from == path)
            });
        if !shown {
            return Err(Error::Invalid(format!(
                "{path} isn't one of the files round {round} shows in {reference}"
            )));
        }
    }
    Ok(())
}

/// The anchor of a comment atm adds on the review as a whole (a decision's words, a reason, a poke): its latest round,
/// or none in a live review, which has none (ATM-1123).
#[must_use]
pub fn on_the_review(review: &ReviewModel) -> Anchor {
    let round = if is_live_review(review) {
        None
    } else {
        Some(review.rounds().last().map_or(1, |r| r.content.number.get()))
    };
    Anchor {
        round,
        ..Anchor::default()
    }
}

/// Whether `review` is a live review (ATM-1123): the working copy against its baseline, with no rounds, live or closed
/// since.
#[must_use]
pub fn is_live_review(review: &ReviewModel) -> bool {
    matches!(review, ReviewModel::Live(_))
}

impl<'a, S: ReviewStore + ?Sized> Reviews<'a, S> {
    /// The reviews in `store`.
    pub fn new(store: &'a mut S) -> Self {
        Self { store }
    }

    /// The store, for reads.
    #[must_use]
    pub fn store(&self) -> &S {
        self.store
    }

    fn open(&self, reference: &ReviewRef) -> Result<ReviewModel> {
        self.store.review(reference)
    }

    /// `review`'s data, changed by `change`, given to the store ([`change_data`]).
    fn change_data(
        &mut self,
        review: &ReviewModel,
        change: impl FnOnce(&mut ReviewData),
    ) -> Result<ReviewRevision> {
        change_data(self.store, review, change)
    }

    /// Starts a chain on `review` at `placed` with a published comment of `kind`, by `by` ([`start_chain`]).
    fn start_chain(
        &mut self,
        review: &ReviewModel,
        placed: &Anchor,
        kind: CommentKind,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        start_chain(self.store, review, placed, kind, body, by)
    }

    /// A chain about the whole review, resolved at once by `by` ([`record`]).
    fn record(&mut self, review: &ReviewModel, body: &str, by: &Actor) -> Result<()> {
        record(self.store, review, body, by).map(|_| ())
    }

    /// Open a review: as a draft or open (waiting on its reviewers). A live review is opened with
    /// [`Self::create_live`].
    ///
    /// # Errors
    /// Another status, an empty title, or the store's.
    pub fn create(&mut self, review: CodeReview, first: &Increment) -> Result<ReviewHeader> {
        let status = review.data.status;
        if !matches!(status, Status::Draft | Status::Waiting) {
            return Err(Error::Invalid(format!(
                "a review starts as a draft or open, not {}",
                status.name()
            )));
        }
        if review.data.title.as_str().trim().is_empty() {
            return Err(Error::Invalid("a review needs a title".into()));
        }
        keep_opened(self.store, review, first)
    }

    /// Open a live review (ATM-1123): the working copy against its baseline, with no round.
    ///
    /// # Errors
    /// An empty title, or the store's.
    pub fn create_live(&mut self, review: LiveReview) -> Result<ReviewHeader> {
        if review.data.title.as_str().trim().is_empty() {
            return Err(Error::Invalid("a review needs a title".into()));
        }
        keep_opened_live(self.store, review)
    }

    /// A draft goes to its reviewers: open. The author's.
    ///
    /// # Errors
    /// Not a draft, not its author, or the store's.
    pub fn ask_for_review(&mut self, reference: &ReviewRef, by: &Actor) -> Result<()> {
        let review = self.open(reference)?;
        let next = review_next(&review, &ReviewEvent::AskForReview, by)?;
        self.apply(&review, &next)
    }

    /// What `next` says of the review's status, written.
    fn apply(&mut self, review: &ReviewModel, next: &Transition) -> Result<()> {
        next.status.map_or(Ok(()), |status| {
            self.change_data(review, |data| data.status = status)
                .map(|_| ())
        })
    }

    /// The author's next round, after addressing the comments: a review sent back is open again, a live one ends as an
    /// ordinary open review (§3.5), and an approved or closed one is reopened, its approval no longer counting
    /// (ATM-1111). Its number. A review whose author isn't known yet (a live review a person opened) takes the round's
    /// maker as its author, unless they are one of its reviewers. The round as kept, and the review's version once its
    /// status moved too.
    ///
    /// # Errors
    /// Not its author (or a reviewer, while there is none), or the store's.
    pub fn add_round(&mut self, reference: &ReviewRef, round: &Increment) -> Result<RoundRevision> {
        let review = self.open(reference)?;
        let next = review_next(&review, &ReviewEvent::Round, &round.by)?;
        let ReviewModel::Code(code) = &review else {
            return Err(refused("a live review has no rounds"));
        };
        let content = round_content(code, round)?;
        let mut added = self.store.add_round(&review.identity().id, content)?;
        if next.author.is_some() || next.status.is_some() {
            added.version = self
                .change_data(&review, |data| {
                    if let Some(author) = next.author {
                        data.author = Some(author);
                    }
                    if let Some(status) = next.status {
                        data.status = status;
                    }
                })?
                .version;
        }
        Ok(added)
    }

    /// Start a chain with a comment, open. Anyone, on an ended review too (ATM-1111). It lands on whatever the page
    /// shows ([`check_anchor`]), placed on that round.
    ///
    /// # Errors
    /// What [`check_anchor`] refuses, an empty comment, or the store's.
    pub fn comment(
        &mut self,
        reference: &ReviewRef,
        anchor: &Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        check_anchor(&review, anchor)?;
        if body.trim().is_empty() {
            return Err(Error::Invalid("a comment needs some text".into()));
        }
        self.start_chain(&review, anchor, CommentKind::Remark, body, by)
    }

    /// Poke the review (ATM-611): a nudge to its agent, on the review as a whole (its latest round, no file), with an
    /// optional message; never open. Who may poke is atm-lib's (a person). An ended review too (ATM-1111): a question
    /// after the decision still reaches its agent.
    ///
    /// # Errors
    /// The store's.
    pub fn poke(&mut self, reference: &ReviewRef, body: &str, by: &Actor) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        self.start_chain(
            &review,
            &on_the_review(&review),
            CommentKind::Poke,
            body,
            by,
        )
    }

    /// Reply to a comment. Anyone, on an ended review too (ATM-1111).
    ///
    /// # Errors
    /// An empty reply, or the store's.
    pub fn reply(
        &mut self,
        reference: &ReviewRef,
        to: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        published(&review, to)?;
        if body.trim().is_empty() {
            return Err(Error::Invalid("a reply needs some text".into()));
        }
        reply_to(self.store, &review, to, body, by)
    }

    /// Change one's own comment, on an ended review too (ATM-1111).
    ///
    /// # Errors
    /// Someone else's comment, a poke, or the store's.
    pub fn edit(
        &mut self,
        reference: &ReviewRef,
        comment: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        let found = match published(&review, comment) {
            Ok((_, found)) => found.clone(),
            Err(_) => own_draft(&review, comment, by)?,
        };
        may_edit(&found.id, &found.author, found.kind, by)?;
        if body.trim().is_empty() {
            return Err(Error::Invalid("a comment needs some text".into()));
        }
        let edited = CommentContent {
            body: Markdown::new(body.trim_end()),
            ..found
        };
        self.store.edit_comment(&review.identity().id, edited)
    }

    /// Start a chain with a draft of `by`'s: as [`Self::comment`], but theirs alone until they publish it.
    ///
    /// # Errors
    /// As [`Self::comment`].
    pub fn draft_comment(
        &mut self,
        reference: &ReviewRef,
        anchor: &Anchor,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        check_anchor(&review, anchor)?;
        if body.trim().is_empty() {
            return Err(Error::Invalid("a comment needs some text".into()));
        }
        let first = new_comment(&review, CommentKind::Remark, body, by, CommentState::Draft);
        self.store.add_chain(
            &review.identity().id,
            review.next_chain_id(),
            place_of(&review, anchor),
            first,
        )
    }

    /// A draft reply of `by`'s to a published comment: theirs alone until they publish it.
    ///
    /// # Errors
    /// No such published comment, an empty reply, or the store's.
    pub fn draft_reply(
        &mut self,
        reference: &ReviewRef,
        to: &CommentId,
        body: &str,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        let (chain, _) = published(&review, to)?;
        if body.trim().is_empty() {
            return Err(Error::Invalid("a reply needs some text".into()));
        }
        let reply = new_comment(&review, CommentKind::Remark, body, by, CommentState::Draft);
        self.store.reply(&review.identity().id, &chain.id, reply)
    }

    /// Publish `by`'s draft: shown to everyone from now.
    ///
    /// # Errors
    /// No such draft of theirs, or the store's.
    pub fn publish(
        &mut self,
        reference: &ReviewRef,
        comment: &CommentId,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        let draft = own_draft(&review, comment, by)?;
        let shown = CommentContent {
            state: CommentState::Published,
            ..draft
        };
        self.store.edit_comment(&review.identity().id, shown)
    }

    /// Throw away `by`'s draft.
    ///
    /// # Errors
    /// No such draft of theirs, or the store's.
    pub fn remove_draft(
        &mut self,
        reference: &ReviewRef,
        comment: &CommentId,
        by: &Actor,
    ) -> Result<ReviewRevision> {
        let review = self.open(reference)?;
        own_draft(&review, comment, by)?;
        self.store.remove_comment(&review.identity().id, comment)
    }

    /// Resolve (or reopen) a top-level comment, which covers its replies (§3.4): a reviewer's, or its own author's. On
    /// an ended review too (ATM-1111).
    ///
    /// # Errors
    /// A reply (resolve its top-level comment), someone who may not, or the store's.
    pub fn resolve(
        &mut self,
        reference: &ReviewRef,
        comment: &CommentId,
        resolved: bool,
        by: &Actor,
    ) -> Result<ChainRevision> {
        let review = self.open(reference)?;
        let (chain, found) = published(&review, comment)?;
        // A reply is resolved with its chain's first comment; a poke has nothing to resolve
        if chain.first.content.id != found.id || found.kind == CommentKind::Poke {
            return Err(Error::Invalid(format!(
                "{comment} is a reply: resolve the comment it belongs to ({})",
                chain.first.content.id
            )));
        }
        if &found.author != by && !decides(review.data(), by) {
            return Err(refused(format!(
                "{comment} is resolved by a reviewer of {} or by the comment's author",
                review.identity().reference
            )));
        }
        self.store.resolve(
            &review.identity().id,
            &chain.id,
            resolved.then(|| by.clone()),
        )
    }

    /// A reviewer submits: approve (only when every top-level comment is resolved, ATM-1135), request changes, or a
    /// comment on the review as a whole. A body becomes a chain about the whole review (§3.4's `(the review)`).
    ///
    /// `overriding`, a person's explicit override of who may decide, with why (feedback received elsewhere and entered
    /// by them, say): it lets someone decide who otherwise may not, the review's author among them, and is recorded
    /// in the review, a resolved chain about the whole review naming who and why. It lifts that rule only: an
    /// approval still needs every top-level comment resolved. Who may use it is the front end's to keep (the CLI:
    /// never pre-approved for an agent, so its harness asks the user each time).
    ///
    /// # Errors
    /// Not a reviewer (without an override), an override without a reason, a review not waiting on its reviewers, an
    /// open comment on approving, or the store's.
    pub fn submit(
        &mut self,
        reference: &ReviewRef,
        verdict: Verdict,
        body: Option<&str>,
        overriding: Option<&str>,
        by: &Actor,
    ) -> Result<()> {
        let review = self.open(reference)?;
        let event = ReviewEvent::Submit {
            verdict,
            overriding,
            also_open: &[],
        };
        let next = review_next(&review, &event, by)?;
        self.record_decision(&review, verdict, body, next.overridden, next.status, by)
    }

    /// Whether `by`'s decision would be taken, with `also_open` more top-level comments open by then (a reviewer's
    /// drafts, sent with it: ATM-612), without making it: what [`submit`](Self::submit) refuses, it refuses.
    ///
    /// # Errors
    /// As [`submit`](Self::submit)'s checks, `also_open` named among the open comments on approving.
    pub fn check_submit(
        &self,
        reference: &ReviewRef,
        verdict: Verdict,
        overriding: Option<&str>,
        by: &Actor,
        also_open: &[String],
    ) -> Result<()> {
        let review = self.open(reference)?;
        let event = ReviewEvent::Submit {
            verdict,
            overriding,
            also_open,
        };
        review_next(&review, &event, by).map(|_| ())
    }

    /// A decision taken: the override on the record, its words, the status.
    fn record_decision(
        &mut self,
        review: &ReviewModel,
        verdict: Verdict,
        body: Option<&str>,
        overridden: Option<&str>,
        next: Option<Status>,
        by: &Actor,
    ) -> Result<()> {
        // The override, on the record: who, why they may not decide otherwise, and their reason
        if let Some(reason) = overridden {
            let record = format!(
                "**The review's rules were overridden** to decide it: {} is {}. Why: {}",
                by,
                not_a_decider(review.data(), by),
                reason.trim()
            );
            self.record(review, &record, by)?;
        }
        if let Some(body) = body.filter(|b| !b.trim().is_empty()) {
            // An approval's words ask for nothing more; a request for changes stays open until the reviewer is
            // satisfied, like any other comment. Read again: the override's chain took the review's next IDs
            let review = &self.open(&ReviewRef(review.identity().id.0.clone()))?;
            if verdict == Verdict::Approve {
                self.record(review, body, by)?;
            } else {
                self.start_chain(
                    review,
                    &on_the_review(review),
                    CommentKind::Remark,
                    body,
                    by,
                )?;
            }
        }
        if let Some(status) = next {
            self.change_data(review, |data| data.status = status)?;
        }
        Ok(())
    }

    /// End a review without approval: its author's or a reviewer's.
    ///
    /// # Errors
    /// An ended review, someone who may not, or the store's.
    pub fn close(&mut self, reference: &ReviewRef, reason: &str, by: &Actor) -> Result<()> {
        let review = self.open(reference)?;
        let next = review_next(&review, &ReviewEvent::Close, by)?;
        if !reason.trim().is_empty() {
            self.record(&review, reason, by)?;
        }
        self.apply(&review, &next)
    }

    /// An approved or closed review waiting on its reviewers again, with no round (ATM-1111): its history and comments
    /// kept, its approval no longer counting, the reason a resolved chain about the whole review. Who may is the front
    /// end's to keep (a person); what it does to the review's tasks is atm-lib's.
    ///
    /// # Errors
    /// A review not ended, a reopening without a reason, or the store's.
    pub fn reopen(&mut self, reference: &ReviewRef, reason: &str, by: &Actor) -> Result<()> {
        let review = self.open(reference)?;
        let next = review_next(&review, &ReviewEvent::Reopen, by)?;
        if reason.trim().is_empty() {
            return Err(Error::Invalid(
                "reopening a review needs the reason why".into(),
            ));
        }
        self.record(&review, &format!("**Reopened**: {}", reason.trim()), by)?;
        self.apply(&review, &next)
    }

    /// Change the tasks a review names (§3.2 ③): its author's or a reviewer's.
    ///
    /// # Errors
    /// An ended review, someone who may not, or the store's.
    pub fn set_tasks(
        &mut self,
        reference: &ReviewRef,
        tasks: Vec<atm_common::TaskHandle>,
        by: &Actor,
    ) -> Result<()> {
        let review = self.open(reference)?;
        review_next(&review, &ReviewEvent::SetTasks, by)?;
        self.store
            .set_covers(&review.identity().id, tasks)
            .map(|_| ())
    }

    /// Compare a live review's working copy with another commit (ATM-1123): its author's or a reviewer's. Its chains
    /// stay as they are anchored: by their line's origin, or by their text while it isn't committed.
    ///
    /// # Errors
    /// A review that isn't live, someone who may not, or the store's.
    pub fn set_baseline(
        &mut self,
        reference: &ReviewRef,
        baseline: &atm_common::ObjectId,
        by: &Actor,
    ) -> Result<()> {
        let review = self.open(reference)?;
        review_next(&review, &ReviewEvent::SetBaseline, by)?;
        self.store
            .set_baseline(&review.identity().id, CommitId::new(baseline.clone()))
            .map(|_| ())
    }

    /// Change a review's summary (its Description), its author's: with a round, when the round changes what the
    /// reviewers should check (ATM-587's review: the steps named in it). The title stays.
    ///
    /// # Errors
    /// An ended review, someone who isn't its author, or the store's.
    pub fn edit_summary(&mut self, reference: &ReviewRef, summary: &str, by: &Actor) -> Result<()> {
        let review = self.open(reference)?;
        review_next(&review, &ReviewEvent::EditSummary, by)?;
        self.change_data(&review, |data| data.summary = Markdown::new(summary))
            .map(|_| ())
    }
}

mod table;

pub use table::*;

#[cfg(test)]
mod tests;
