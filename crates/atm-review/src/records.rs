//! A review's changes in ADR-018's model, the same for every store: a store finds the review, applies one of these
//! with its clock's time, and keeps the result its own way (CR-520 c31: the store stamps the time). What atm-lib asks
//! for in the shapes atm serves (a comment's anchor as the page placed it) is taken onto the model here too, by
//! [`crate::rules`], which decides who may ask, before a store is given it; a new review and its rounds are the
//! model's already (ATM-1177).
//!
//! A comment's anchor as the page placed it becomes the model's: on its line's blame origin when it has one (the page
//! blames a line of a commit as it lands), on a line of a version no commit holds by the line's text, on a whole file
//! as the round's side's commit has it, on the review otherwise.

use atm_common::review::{
    Anchor as PlacedAnchor, ChainId, CommentId, Patch, ReviewHeader, ReviewId, Side, Status,
};
use atm_common::{Actor, Error, Instant, ObjectId, Result, TaskHandle};
use atm_vcs::LineNumber;

use crate::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, CodeVersion, Comment, CommentContent, CommentKind,
    CommentState, CommitCodeVersion, CommitId, DiffCodeVersion, FileVersion, Increment,
    LivePosition, LiveReview, Markdown, Resolution, ReviewData, ReviewIdentity, ReviewModel,
    ReviewTitle, Round, RoundContent, RoundNumber, Snippet,
};
use crate::folder::convert;
use crate::folder::format::ReviewRecord;
use crate::store::{ChainRevision, ReviewRevision, ReviewStore};

/// Where a new review's work starts (ATM-1177): `commit`, or no files, for files reviewed whole.
#[must_use]
pub fn baseline_at(commit: Option<&ObjectId>) -> Box<dyn CodeVersion> {
    match commit {
        Some(commit) => Box::new(CommitCodeVersion {
            commit: CommitId::new(commit.clone()),
        }),
        None => Box::new(DiffCodeVersion {
            base: None,
            patch: Patch::default(),
        }),
    }
}

/// What a new review says about itself (ATM-1177: what it is opened with); its times are its store's to give.
#[must_use]
pub fn review_data(
    title: &str,
    summary: &str,
    status: Status,
    author: Option<Actor>,
    reviewers: Vec<Actor>,
) -> ReviewData {
    ReviewData {
        title: ReviewTitle::new(title),
        summary: Markdown::new(summary),
        status,
        author,
        worker: None,
        reviewers,
        created: Instant::EPOCH,
        updated: Instant::EPOCH,
    }
}

/// A new code review (ATM-1177: what one is opened with), under a new ID its store numbers: what it says about itself,
/// the tasks it reviews and where their work starts ([`baseline_at`]). Its repository is its first round's.
#[must_use]
pub fn new_code_review(
    data: ReviewData,
    tasks: Vec<TaskHandle>,
    baseline: Box<dyn CodeVersion>,
) -> CodeReview {
    CodeReview::starting_at(
        ReviewIdentity::to_number(ReviewId::new()),
        data,
        tasks,
        baseline,
    )
}

/// A new live review (ADR-018 §3, C12; ATM-1123), under a new ID its store numbers: the working copy against
/// `baseline`, with no round, no task and no summary. It is commented on and closed, never approved.
#[must_use]
pub fn new_live_review(
    title: &str,
    author: Option<Actor>,
    reviewers: Vec<Actor>,
    baseline: ObjectId,
) -> LiveReview {
    LiveReview {
        identity: ReviewIdentity::to_number(ReviewId::new()),
        data: review_data(title, "", Status::Live, author, reviewers),
        baseline: CommitId::new(baseline),
        chains: Vec::new(),
    }
}

/// Keeps `review` with its `first` round in `store`, as given: no rule is asked (the rules' [`crate::Reviews::create`]
/// asks them first). The review is of its first round's repository. Its header, as kept.
///
/// # Errors
/// The store's.
pub fn keep_opened<S: ReviewStore + ?Sized>(
    store: &mut S,
    mut review: CodeReview,
    first: &Increment,
) -> Result<ReviewHeader> {
    review.submodule.clone_from(&first.submodule);
    let first = round_content(&review, first)?;
    Ok(crate::wire::review(&store.create_code(review, first)?).header)
}

/// Keeps the live review `review` in `store`, as given, as [`keep_opened`] does. Its header, as kept.
///
/// # Errors
/// The store's.
pub fn keep_opened_live<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: LiveReview,
) -> Result<ReviewHeader> {
    Ok(crate::wire::review(&store.create_live(review)?).header)
}

/// `increment` as `review`'s next round.
///
/// # Errors
/// `Refused` for a round in another repository than the review's.
pub fn round_content(review: &CodeReview, increment: &Increment) -> Result<RoundContent> {
    if increment.submodule != review.submodule {
        return Err(Error::Refused(format!(
            "{}: a round in another repository than its others' can't be compared with them",
            review.reference()
        )));
    }
    Ok(RoundContent {
        number: review.next_round(),
        version: increment.version.clone(),
        note: increment.note.clone(),
        by: increment.by.clone(),
    })
}

/// Where a chain begun on `placed` in `review` is ([module docs](self)): made in the round `placed` names (a live
/// review's in none of its own: its one, the working copy, by convention), with the lines it quoted.
#[must_use]
pub fn place_of(review: &ReviewModel, placed: &PlacedAnchor) -> ChainPlace {
    let made_in = placed
        .round
        .and_then(RoundNumber::new)
        .unwrap_or(RoundNumber::FIRST);
    ChainPlace {
        anchor: anchor_of(review, placed, made_in),
        made_in,
        snippet: placed
            .quote
            .as_deref()
            .filter(|_| placed.lines.is_some())
            .map(Snippet::new),
    }
}

/// `placed` as the model anchors it in round `made_in` of `review`.
fn anchor_of(review: &ReviewModel, placed: &PlacedAnchor, made_in: RoundNumber) -> Anchor {
    let Some(path) = convert::path_of(placed) else {
        return Anchor::Review;
    };
    if let Some(origin) = convert::origin_of(placed) {
        return Anchor::Line(origin);
    }
    if let Some((first, _)) = placed.lines {
        return Anchor::Live(LivePosition {
            content: convert::quoted_line(placed),
            path,
            line: LineNumber(first),
        });
    }
    // A whole file, as the side's commit has it; on a version no commit holds, the one it was taken against
    let commit = match review {
        ReviewModel::Live(live) => Some(live.baseline.clone()),
        ReviewModel::Code(code) => {
            let side = if placed.side == Side::Old {
                code.start_of(made_in).ok()
            } else {
                code.round(made_in).ok().map(|r| &*r.content.version)
            };
            side.and_then(|v| v.commit().or_else(|| v.history_point()).cloned())
        }
    };
    match commit {
        Some(commit) => Anchor::File(FileVersion { commit, path }),
        None => Anchor::Live(LivePosition {
            path,
            line: LineNumber(1),
            content: String::new(),
        }),
    }
}

/// Starts a chain on `review` at `placed`, in `store`, with a published comment of `kind` by `by`: its ID and the
/// chain's the review's next ones. Who may is the caller's to decide. The comment, its chain and the review's version.
///
/// # Errors
/// The store's.
pub fn start_chain<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: &ReviewModel,
    placed: &PlacedAnchor,
    kind: CommentKind,
    body: &str,
    by: &Actor,
) -> Result<ChainRevision> {
    let first = new_comment(review, kind, body, by, CommentState::Published);
    store.add_chain(
        &review.identity().id,
        review.next_chain_id(),
        place_of(review, placed),
        first,
    )
}

/// `by`'s reply to comment `to` of `review`, in `store`, in the chain holding it: its ID the review's next one. Who may
/// is the caller's to decide.
///
/// # Errors
/// No such comment, or the store's.
pub fn reply_to<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: &ReviewModel,
    to: &CommentId,
    body: &str,
    by: &Actor,
) -> Result<ChainRevision> {
    let chain = chain_holding(review, to)?;
    let reply = new_comment(
        review,
        CommentKind::Remark,
        body,
        by,
        CommentState::Published,
    );
    store.reply(&review.identity().id, &chain, reply)
}

/// The chain holding comment `id` of `review`.
///
/// # Errors
/// `NotFound` without such a comment.
pub fn chain_holding(review: &ReviewModel, id: &CommentId) -> Result<ChainId> {
    review
        .chains()
        .iter()
        .find(|chain| chain.comments().any(|c| &c.content.id == id))
        .map(|chain| chain.id.clone())
        .ok_or_else(|| no_comment(id))
}

/// A new comment of `kind` by `by` on `review`, in `state`: its ID the review's next one.
#[must_use]
pub fn new_comment(
    review: &ReviewModel,
    kind: CommentKind,
    body: &str,
    by: &Actor,
    state: CommentState,
) -> CommentContent {
    CommentContent {
        id: review.next_comment_id(),
        kind,
        author: by.clone(),
        body: Markdown::new(body.trim_end()),
        state,
    }
}

/// `review`'s data, changed by `change`, given to `store` whole (CR-520 c19): what a change to a review's status,
/// author, worker or summary writes. Who may is the caller's to decide.
///
/// # Errors
/// The store's.
pub fn change_data<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: &ReviewModel,
    change: impl FnOnce(&mut ReviewData),
) -> Result<ReviewRevision> {
    let mut data = review.data().clone();
    change(&mut data);
    store.set_data(&review.identity().id, data)
}

/// A chain about the whole of `review`, in `store`, resolved at once by `by`: a record of what was decided, with
/// nothing left to answer (a decision's words, a reason, an override). Who may is the caller's to decide.
///
/// # Errors
/// The store's.
pub fn record<S: ReviewStore + ?Sized>(
    store: &mut S,
    review: &ReviewModel,
    body: &str,
    by: &Actor,
) -> Result<ChainRevision> {
    let placed = crate::rules::on_the_review(review);
    let started = start_chain(store, review, &placed, CommentKind::Remark, body, by)?;
    store.resolve(&review.identity().id, &started.chain.id, Some(by.clone()))
}

fn no_comment(id: &CommentId) -> Error {
    Error::NotFound(format!("no comment {id}"))
}

impl ReviewRecord {
    /// The code review `review` keeps, numbered `number`, at `at`, with `first` its first round.
    ///
    /// # Errors
    /// `Refused` for a review given with rounds or chains, or a first round that isn't round 1.
    pub fn opened(
        mut review: CodeReview,
        first: RoundContent,
        number: u32,
        at: Instant,
    ) -> Result<Self> {
        if !review.rounds().is_empty() || !review.chains().is_empty() {
            return Err(Error::Refused(
                "a new review is kept with no round and no chain of its own".into(),
            ));
        }
        review.renumber(number);
        review.data.created = at;
        review.data.updated = at;
        review.restore_round(Round { content: first, at })?;
        Ok(Self {
            review: ReviewModel::Code(review),
            unread: Vec::new(),
        })
    }

    /// The live review `review` keeps, numbered `number`, at `at`.
    ///
    /// # Errors
    /// `Refused` for a review given with chains.
    pub fn opened_live(mut review: LiveReview, number: u32, at: Instant) -> Result<Self> {
        if !review.chains.is_empty() {
            return Err(Error::Refused(
                "a new review is kept with no chain of its own".into(),
            ));
        }
        review.identity = ReviewIdentity::numbered(review.identity.id, number);
        review.data.created = at;
        review.data.updated = at;
        Ok(Self {
            review: ReviewModel::Live(review),
            unread: Vec::new(),
        })
    }

    /// What it says about itself.
    #[must_use]
    pub fn data(&self) -> &ReviewData {
        self.review.data()
    }

    /// What it says about itself, to change.
    pub fn data_mut(&mut self) -> &mut ReviewData {
        self.review.data_mut()
    }

    /// Its chains, oldest first, drafts included.
    #[must_use]
    pub fn chains(&self) -> &[Chain] {
        self.review.chains()
    }

    fn chain_mut(&mut self, id: &ChainId) -> Result<&mut Chain> {
        match &mut self.review {
            ReviewModel::Code(code) => code.chain_mut(id),
            ReviewModel::Live(live) => live
                .chains
                .iter_mut()
                .find(|c| &c.id == id)
                .ok_or_else(|| Error::NotFound(format!("no comment chain {}", id.0))),
        }
    }

    /// `content`'s ID, or the next free one when the review has a comment of it (another writer took it meanwhile).
    fn free_comment(&self, mut content: CommentContent) -> CommentContent {
        if self
            .chains()
            .iter()
            .flat_map(Chain::comments)
            .any(|c| c.content.id == content.id)
        {
            content.id = self.review.next_comment_id();
        }
        content
    }

    /// What it says about itself from now, its creation kept.
    pub fn set_data(&mut self, data: ReviewData) {
        let created = self.data().created;
        *self.data_mut() = ReviewData { created, ..data };
    }

    /// Adds `round` at `at`, numbered after the last (its own number, unless another writer took it); its number.
    ///
    /// # Errors
    /// `Refused` for a live review: it has no rounds.
    pub fn add_round(&mut self, mut round: RoundContent, at: Instant) -> Result<RoundNumber> {
        let ReviewModel::Code(code) = &mut self.review else {
            return Err(Error::Refused("a live review has no rounds".into()));
        };
        round.number = code.next_round();
        let number = round.number;
        code.restore_round(Round { content: round, at })?;
        Ok(number)
    }

    /// Starts chain `id` at `place` with `first`, at `at` (each under the next free ID if another writer took it); the
    /// first comment's ID.
    ///
    /// # Errors
    /// `Refused` when the review hasn't the round it is made in.
    pub fn add_chain(
        &mut self,
        id: ChainId,
        place: ChainPlace,
        first: CommentContent,
        at: Instant,
    ) -> Result<CommentId> {
        let id = if self.chains().iter().any(|c| c.id == id) {
            self.review.next_chain_id()
        } else {
            id
        };
        let first = self.free_comment(first);
        let comment = first.id.clone();
        let chain = Chain {
            id,
            place,
            first: Comment { content: first, at },
            replies: Vec::new(),
            resolution: None,
        };
        match &mut self.review {
            ReviewModel::Code(code) => code.add_chain(chain)?,
            ReviewModel::Live(live) => live.chains.push(chain),
        }
        Ok(comment)
    }

    /// Replies in chain `chain` with `reply`, at `at`; the reply's ID.
    ///
    /// # Errors
    /// `NotFound` without such a chain.
    pub fn reply(
        &mut self,
        chain: &ChainId,
        reply: CommentContent,
        at: Instant,
    ) -> Result<CommentId> {
        let reply = self.free_comment(reply);
        let id = reply.id.clone();
        self.chain_mut(chain)?
            .replies
            .push(Comment { content: reply, at });
        Ok(id)
    }

    /// Replaces the comment `content` names (by its ID) with `content`; its ID.
    ///
    /// # Errors
    /// `NotFound` without such a comment.
    pub fn edit(&mut self, content: CommentContent) -> Result<CommentId> {
        let id = content.id.clone();
        let comment = self
            .chains_mut()
            .iter_mut()
            .flat_map(|chain| std::iter::once(&mut chain.first).chain(chain.replies.iter_mut()))
            .find(|c| c.content.id == id)
            .ok_or_else(|| no_comment(&id))?;
        comment.content = content;
        Ok(id)
    }

    /// Removes comment `id`: a reply, or a chain's first comment with its chain.
    ///
    /// # Errors
    /// `NotFound` without such a comment.
    pub fn remove(&mut self, id: &CommentId) -> Result<()> {
        let chains = self.chains_mut();
        if let Some(at) = chains.iter().position(|c| &c.first.content.id == id) {
            chains.remove(at);
            return Ok(());
        }
        let chain = chains
            .iter_mut()
            .find(|c| c.replies.iter().any(|r| &r.content.id == id))
            .ok_or_else(|| no_comment(id))?;
        chain.replies.retain(|r| &r.content.id != id);
        Ok(())
    }

    /// The review with no replies in its chains: what a store that keeps a chain's replies only once it holds the chain
    /// keeps first.
    #[must_use]
    pub fn without_replies(&self) -> ReviewModel {
        let mut bare = self.clone();
        for chain in bare.chains_mut() {
            chain.replies.clear();
        }
        bare.review
    }

    fn chains_mut(&mut self) -> &mut Vec<Chain> {
        match &mut self.review {
            ReviewModel::Code(code) => code.chains_mut(),
            ReviewModel::Live(live) => &mut live.chains,
        }
    }

    /// Resolves chain `chain` by `by` at `at`, or opens it again with none; its first comment's ID.
    ///
    /// # Errors
    /// `NotFound` without such a chain.
    pub fn resolve(
        &mut self,
        chain: &ChainId,
        by: Option<Actor>,
        at: Instant,
    ) -> Result<CommentId> {
        let found = self.chain_mut(chain)?;
        found.resolution = by.map(|by| Resolution { by, at });
        Ok(found.first.content.id.clone())
    }

    /// Anchors chain `chain` at `anchor` (ATM-1130); its first comment's ID.
    ///
    /// # Errors
    /// `NotFound` without such a chain.
    pub fn set_anchor(&mut self, chain: &ChainId, anchor: Anchor) -> Result<CommentId> {
        let found = self.chain_mut(chain)?;
        found.place.anchor = anchor;
        Ok(found.first.content.id.clone())
    }

    /// The tasks it decides from now.
    ///
    /// # Errors
    /// `Refused` for tasks of a live review, which decides none.
    pub fn set_covers(&mut self, tasks: Vec<TaskHandle>) -> Result<()> {
        match &mut self.review {
            ReviewModel::Code(code) => {
                code.covers = tasks;
                Ok(())
            }
            ReviewModel::Live(_) if tasks.is_empty() => Ok(()),
            ReviewModel::Live(live) => Err(Error::Refused(format!(
                "{} is a live review: it decides no task",
                live.identity.reference
            ))),
        }
    }

    /// Compares a live review's working copy with `baseline` from now (ATM-1123).
    ///
    /// # Errors
    /// `Refused` for a review that isn't live.
    pub fn set_baseline(&mut self, baseline: CommitId) -> Result<()> {
        match &mut self.review {
            ReviewModel::Live(live) => {
                live.rebase_on(baseline);
                Ok(())
            }
            ReviewModel::Code(code) => Err(Error::Refused(format!(
                "{}: only a live review's baseline moves",
                code.reference()
            ))),
        }
    }
}

#[cfg(test)]
mod tests;
