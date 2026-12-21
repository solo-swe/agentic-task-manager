//! The changes a store makes to a review it holds, in ADR-018's model, the same for every store: a store finds the
//! review, applies one of these, and keeps the result its own way. What the store is asked in the shapes atm serves
//! (a new review, a round, a comment's anchor as the page placed it) is taken onto the model here; who may ask is
//! [`crate::rules`]'.
//!
//! A comment's anchor as the page placed it becomes the model's: on its line's blame origin when it has one (the page
//! blames a line of a commit as it lands), on a line of a version no commit holds by the line's text, on a whole file
//! as the round's side's commit has it, on the review otherwise.

use atm_common::review::{
    Anchor as PlacedAnchor, BlameOrigin, ChainId, CommentId, NewLiveReview, NewReview, NewRound,
    Patch, ReviewId, ReviewRef, RoundKind, Side, Status,
};
use atm_common::{Actor, Error, Instant, ObjectId, Result, TaskHandle};
use atm_vcs::{LineNumber, LineOrigin};

use crate::code_review::{
    Anchor, Chain, CodeReview, CodeVersion, Comment, CommentKind, CommentState, CommitCodeVersion,
    CommitId, DiffCodeVersion, FileVersion, LivePosition, LiveReview, Markdown, Resolution,
    ReviewData, ReviewTitle, Round, RoundNumber, Snippet,
};
use crate::folder::convert::{self, ReviewModel};
use crate::folder::format::ReviewRecord;

/// The number after an ID's letter, up to the first character that isn't a digit (`t4` and `t4-2` are 4); 0 for none.
fn ordinal(id: &str) -> u32 {
    let digits: String = id
        .chars()
        .skip(1)
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap_or(0)
}

fn commit_named(text: &str) -> Result<CommitId> {
    ObjectId::parse(text)
        .map(CommitId::new)
        .map_err(|_| Error::Invalid(format!("{text:?} isn't a commit's full ID")))
}

/// The version of the code a new round names: its commit, or the change it stored, against its base or against no
/// files.
fn version_of(round: &NewRound) -> Result<Box<dyn CodeVersion>> {
    let stored = |base: Option<CommitId>| -> Box<dyn CodeVersion> {
        Box::new(DiffCodeVersion {
            base,
            patch: round.patch.clone(),
        })
    };
    Ok(match &round.kind {
        RoundKind::Commit { commit, .. } | RoundKind::Range { head: commit, .. } => {
            Box::new(CommitCodeVersion {
                commit: commit_named(commit)?,
            })
        }
        // An older atm's picked commits (ATM-786): their change, on where the round before ended
        RoundKind::Working { base } | RoundKind::Commits { base, .. } => {
            stored(Some(commit_named(base)?))
        }
        RoundKind::Files => stored(None),
    })
}

/// Where a new review's work starts: the commit it names, else where its first round starts; no files for files
/// reviewed whole.
fn baseline_of(new: &NewReview) -> Result<Box<dyn CodeVersion>> {
    let commit = match (&new.baseline, &new.first.kind) {
        (Some(baseline), _) => CommitId::new(baseline.clone()),
        (
            None,
            RoundKind::Working { base }
            | RoundKind::Range { base, .. }
            | RoundKind::Commits { base, .. },
        ) => commit_named(base)?,
        (None, RoundKind::Files) => {
            return Ok(Box::new(DiffCodeVersion {
                base: None,
                patch: Patch::default(),
            }));
        }
        (None, RoundKind::Commit { .. }) => {
            return Err(Error::Invalid(
                "a review of a commit starts from its baseline: none was given".into(),
            ));
        }
    };
    Ok(Box::new(CommitCodeVersion { commit }))
}

fn data(
    title: &str,
    summary: &str,
    status: Status,
    author: Option<Actor>,
    reviewers: Vec<Actor>,
    at: Instant,
) -> ReviewData {
    ReviewData {
        title: ReviewTitle::new(title),
        summary: Markdown::new(summary),
        status,
        author,
        worker: None,
        reviewers,
        created: at,
        updated: at,
    }
}

fn no_comment(id: &CommentId) -> Error {
    Error::NotFound(format!("no comment {id}"))
}

impl ReviewRecord {
    /// The review `new` opens, `id` and `number`, at `at`, with its first round.
    ///
    /// # Errors
    /// `Invalid` for a commit that isn't one, or a review of a commit with no baseline to start from.
    pub fn opened(new: &NewReview, id: ReviewId, number: u32, at: Instant) -> Result<Self> {
        let mut code = CodeReview::starting_at(
            ReviewRef::numbered(number),
            data(
                &new.title,
                &new.summary,
                new.status,
                new.author.clone(),
                new.reviewers.clone(),
                at,
            ),
            new.tasks.clone(),
            baseline_of(new)?,
        );
        code.submodule = new
            .first
            .submodule
            .as_deref()
            .map(atm_common::ProjectPath::parse)
            .transpose()?;
        let mut record = Self {
            id,
            number,
            review: ReviewModel::Code(code),
            unread: Vec::new(),
        };
        record.add_round(&new.first, at)?;
        Ok(record)
    }

    /// The live review `new` opens, `id` and `number`, at `at`: the working copy against its baseline, live.
    #[must_use]
    pub fn opened_live(new: &NewLiveReview, id: ReviewId, number: u32, at: Instant) -> Self {
        Self {
            id,
            number,
            review: ReviewModel::Live(LiveReview {
                reference: ReviewRef::numbered(number),
                data: data(
                    &new.title,
                    "",
                    Status::Live,
                    new.author.clone(),
                    new.reviewers.clone(),
                    at,
                ),
                baseline: CommitId::new(new.baseline.clone()),
                chains: Vec::new(),
            }),
            unread: Vec::new(),
        }
    }

    /// What it says about itself.
    #[must_use]
    pub fn data(&self) -> &ReviewData {
        match &self.review {
            ReviewModel::Code(code) => &code.data,
            ReviewModel::Live(live) => &live.data,
        }
    }

    /// What it says about itself, to change.
    pub fn data_mut(&mut self) -> &mut ReviewData {
        match &mut self.review {
            ReviewModel::Code(code) => &mut code.data,
            ReviewModel::Live(live) => &mut live.data,
        }
    }

    /// Its chains, oldest first, drafts included.
    #[must_use]
    pub fn chains(&self) -> &[Chain] {
        match &self.review {
            ReviewModel::Code(code) => code.chains(),
            ReviewModel::Live(live) => &live.chains,
        }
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

    /// The chain holding comment `id`, its first or a reply.
    fn chain_holding(&self, id: &CommentId) -> Option<ChainId> {
        self.chains()
            .iter()
            .find(|chain| chain.comments().any(|c| &c.id == id))
            .map(|chain| chain.id.clone())
    }

    fn next_comment_id(&self) -> CommentId {
        let last = self
            .chains()
            .iter()
            .flat_map(Chain::comments)
            .map(|c| ordinal(&c.id.0))
            .max()
            .unwrap_or(0);
        CommentId(format!("c{}", last + 1))
    }

    fn next_chain_id(&self) -> ChainId {
        let last = self
            .chains()
            .iter()
            .map(|c| ordinal(&c.id.0))
            .max()
            .unwrap_or(0);
        ChainId(format!("t{}", last + 1))
    }

    /// Adds `round`, numbered after the last, made at `at`; its number.
    ///
    /// # Errors
    /// `Refused` for a live review (it has no rounds), or a round in another repository than the review's; `Invalid`
    /// for a commit that isn't one.
    pub fn add_round(&mut self, round: &NewRound, at: Instant) -> Result<u32> {
        let ReviewModel::Code(code) = &mut self.review else {
            return Err(Error::Refused("a live review has no rounds".into()));
        };
        if round.submodule.as_deref()
            != code.submodule.as_ref().map(atm_common::ProjectPath::as_str)
        {
            return Err(Error::Refused(format!(
                "{}: a round in another repository than its others' can't be compared with them",
                code.reference()
            )));
        }
        let number = code
            .rounds()
            .last()
            .map_or(RoundNumber::FIRST, |r| r.number.next());
        code.restore_round(Round {
            number,
            version: version_of(round)?,
            note: Markdown::new(round.note.clone().unwrap_or_default()),
            by: round.by.clone(),
            at,
        })?;
        Ok(number.get())
    }

    /// `placed` as the model anchors it in round `made_in` ([module docs](self)).
    fn anchor_of(&self, placed: &PlacedAnchor, made_in: RoundNumber) -> Anchor {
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
        let commit = match &self.review {
            ReviewModel::Live(live) => Some(live.baseline.clone()),
            ReviewModel::Code(code) => {
                let side = if placed.side == Side::Old {
                    code.start_of(made_in).ok()
                } else {
                    code.round(made_in).ok().map(|r| &*r.version)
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

    /// Starts a chain with a comment of `kind` on `placed`, by `by` at `at`: a remark open, a poke never; the
    /// comment's ID.
    ///
    /// # Errors
    /// `Refused` when the review hasn't the round it is made in.
    pub fn add_chain(
        &mut self,
        placed: &PlacedAnchor,
        kind: CommentKind,
        body: &str,
        (by, at): (&Actor, Instant),
    ) -> Result<CommentId> {
        // A live review's comments are made in no round of its own: its one, the working copy, by convention
        let made_in = placed
            .round
            .and_then(RoundNumber::new)
            .unwrap_or(RoundNumber::FIRST);
        let anchor = self.anchor_of(placed, made_in);
        let id = self.next_comment_id();
        let chain = Chain {
            id: self.next_chain_id(),
            snippet: placed
                .quote
                .as_deref()
                .filter(|_| placed.lines.is_some())
                .map(Snippet::new),
            anchor,
            made_in,
            first: Comment {
                id: id.clone(),
                kind,
                author: by.clone(),
                at,
                body: Markdown::new(body.trim_end()),
                state: CommentState::Published,
            },
            replies: Vec::new(),
            resolution: None,
        };
        match &mut self.review {
            ReviewModel::Code(code) => code.add_chain(chain)?,
            ReviewModel::Live(live) => live.chains.push(chain),
        }
        Ok(id)
    }

    /// Replies to comment `to`, in its chain; the reply's ID.
    ///
    /// # Errors
    /// `NotFound` without such a comment.
    pub fn reply(
        &mut self,
        to: &CommentId,
        body: &str,
        (by, at): (&Actor, Instant),
    ) -> Result<CommentId> {
        let chain = self.chain_holding(to).ok_or_else(|| no_comment(to))?;
        let id = self.next_comment_id();
        self.chain_mut(&chain)?.replies.push(Comment {
            id: id.clone(),
            kind: CommentKind::Remark,
            author: by.clone(),
            at,
            body: Markdown::new(body.trim_end()),
            state: CommentState::Published,
        });
        Ok(id)
    }

    /// Changes comment `id`'s text.
    ///
    /// # Errors
    /// `NotFound` without such a comment.
    pub fn edit(&mut self, id: &CommentId, body: &str) -> Result<()> {
        let chain = self.chain_holding(id).ok_or_else(|| no_comment(id))?;
        let chain = self.chain_mut(&chain)?;
        let comment = std::iter::once(&mut chain.first)
            .chain(chain.replies.iter_mut())
            .find(|c| &c.id == id)
            .ok_or_else(|| no_comment(id))?;
        comment.body = Markdown::new(body.trim_end());
        Ok(())
    }

    /// Resolves the chain `first` begins, by `by` at `at`, or opens it again.
    ///
    /// # Errors
    /// `NotFound` when no chain begins with that comment.
    pub fn resolve(
        &mut self,
        first: &CommentId,
        resolved: bool,
        (by, at): (&Actor, Instant),
    ) -> Result<()> {
        let chain = self
            .chains()
            .iter()
            .find(|c| &c.first.id == first)
            .map(|c| c.id.clone())
            .ok_or_else(|| Error::NotFound(format!("no top-level comment {first}")))?;
        self.chain_mut(&chain)?.resolution = resolved.then(|| Resolution { by: by.clone(), at });
        Ok(())
    }

    /// Anchors chain `chain` to `origin`, its first line's blame origin (ATM-1130); its first comment's ID.
    ///
    /// # Errors
    /// `NotFound` without such a chain.
    pub fn set_origin(&mut self, chain: &ChainId, origin: &BlameOrigin) -> Result<CommentId> {
        let found = self.chain_mut(chain)?;
        found.anchor = Anchor::Line(LineOrigin {
            commit: origin.commit.clone(),
            path: origin.path.clone(),
            line: LineNumber(origin.line.get()),
        });
        Ok(found.first.id.clone())
    }

    /// The change round `number` stored, for a round from before rounds were commits; none for a commit round (its
    /// change is derived) or a round it hasn't.
    #[must_use]
    pub fn stored_change(&self, number: u32) -> Option<Patch> {
        let ReviewModel::Code(code) = &self.review else {
            return None;
        };
        let round = code.round(RoundNumber::new(number)?).ok()?;
        round
            .version
            .as_any()
            .downcast_ref::<DiffCodeVersion>()
            .map(|diff| diff.patch.clone())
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
                live.reference
            ))),
        }
    }

    /// Compares a live review's working copy with `baseline` from now (ATM-1123).
    ///
    /// # Errors
    /// `Refused` for a review that isn't live.
    pub fn set_baseline(&mut self, baseline: &ObjectId) -> Result<()> {
        match &mut self.review {
            ReviewModel::Live(live) => {
                live.baseline = CommitId::new(baseline.clone());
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
