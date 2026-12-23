//! A review as sidedb items, and back (ADR-018 §3, §7, without diffs): the review, each round, each chain and each
//! comment an item of its kind ([`super::schema`]), each part naming its review by its ID. A round is its commit and
//! its author's note, nothing about its diff (where it starts is the round before, or the baseline); a draft is a
//! comment like any other, in the `draft` state. Each item's fields are its type's here, serialized as sidedb's
//! scalars, so every commit ID read back is checked as a full object ID before it can reach the VCS (ATM-659): an item
//! whose fields don't read is none, and listed as such by the store.

use std::collections::BTreeMap;

use atm_common::review::{ChainId, CommentId, ReviewId, Status, Takeover};
use atm_common::{Actor, Error, Instant, ProjectPath, Result, TaskHandle};
use atm_fs::sidedb_scalar::{from_fields, to_scalar};
use atm_vcs::{LineNumber, LineOrigin};
use serde::{Deserialize, Serialize};
use sidedb::Scalar;

use super::schema::{CHAIN, COMMENT, REVIEW, REWRITE, ROUND};
use crate::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, CodeVersion, Comment, CommentContent, CommentKind,
    CommentState, CommitCodeVersion, CommitId, DiffCodeVersion, FileVersion, LivePosition,
    LiveReview, Markdown, Resolution, ReviewData, ReviewIdentity, ReviewModel, ReviewTitle,
    Rewrite, RewriteId, Round, RoundContent, RoundNumber, Snippet,
};
use crate::model::Patch;

/// What kind of review an item holds: told by the item, never by its status (a live review closed is still live).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewKind {
    #[default]
    Code,
    Live,
}

/// A review's item: what it says about itself, its tasks by their keys, and where its work starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewFields {
    pub id: ReviewId,
    pub number: u32,
    pub kind: ReviewKind,
    pub title: String,
    pub summary: String,
    pub status: Status,
    /// The tasks it decides, by their keys (or IDs, in a project without keys).
    #[serde(default)]
    pub covers: Vec<String>,
    /// The tasks it names without deciding them.
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<Actor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker: Option<Takeover>,
    #[serde(default)]
    pub reviewers: Vec<Actor>,
    /// The submodule a code review's commits are in; none for the project's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submodule: Option<ProjectPath>,
    /// The commit its work starts from; none for a code review of files reviewed whole, which starts from no files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline: Option<CommitId>,
    pub created: Instant,
    pub updated: Instant,
}

/// A round's item: its commit and its author's note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundFields {
    pub review: ReviewId,
    pub number: RoundNumber,
    pub commit: CommitId,
    pub note: Markdown,
    pub by: Actor,
    pub at: Instant,
}

/// Where a chain points, as its item keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "on", rename_all = "snake_case")]
pub enum AnchorFields {
    /// Lines of a committed file: the first one's blame origin.
    Line(LineOrigin),
    /// Lines of a file not committed yet: the first one, in the working copy.
    Live {
        path: ProjectPath,
        line: LineNumber,
        content: String,
    },
    /// A whole file, as one commit has it.
    File { commit: CommitId, path: ProjectPath },
    /// The whole review.
    Review,
}

/// Who resolved a chain, and when.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolutionFields {
    pub by: Actor,
    pub at: Instant,
}

/// A chain's item: where it is, its first comment, and its resolution. Its comments are items of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainFields {
    pub review: ReviewId,
    pub id: ChainId,
    pub anchor: AnchorFields,
    pub made_in: RoundNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    /// Its first comment: who began it.
    pub first: CommentId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<ResolutionFields>,
}

/// What a comment is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentKindFields {
    Remark,
    Poke,
}

/// Whether a comment is shown to everyone or, a draft, to its author only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommentStateFields {
    Draft,
    Published,
}

/// A comment's item: its chain, who wrote it, its text, whether it is shown yet, and when it was kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentFields {
    pub review: ReviewId,
    pub chain: ChainId,
    pub id: CommentId,
    pub kind: CommentKindFields,
    pub author: Actor,
    pub body: String,
    pub state: CommentStateFields,
    pub at: Instant,
}

/// A rewrite's item: the rewrite, by the name it is recorded by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RewriteFields {
    pub id: RewriteId,
    pub rewrite: Rewrite,
}

/// An item of the reviews' database, as what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewItem {
    Review(ReviewFields),
    Round(RoundFields),
    Chain(ChainFields),
    Comment(CommentFields),
    Rewrite(RewriteFields),
}

impl ReviewItem {
    /// Its kind's name in the schema.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Review(_) => REVIEW,
            Self::Round(_) => ROUND,
            Self::Chain(_) => CHAIN,
            Self::Comment(_) => COMMENT,
            Self::Rewrite(_) => REWRITE,
        }
    }

    /// The review it is of; none for a rewrite, which is the project's.
    #[must_use]
    pub fn review(&self) -> Option<&ReviewId> {
        match self {
            Self::Review(review) => Some(&review.id),
            Self::Round(round) => Some(&round.review),
            Self::Chain(chain) => Some(&chain.review),
            Self::Comment(comment) => Some(&comment.review),
            Self::Rewrite(_) => None,
        }
    }

    /// Its fields as its item holds them.
    ///
    /// # Errors
    /// A value sidedb can't keep (a map keyed by something but text or a number).
    pub fn fields(&self) -> Result<BTreeMap<String, Scalar>> {
        match self {
            Self::Review(fields) => fields_of(REVIEW, fields),
            Self::Round(fields) => fields_of(ROUND, fields),
            Self::Chain(fields) => fields_of(CHAIN, fields),
            Self::Comment(fields) => fields_of(COMMENT, fields),
            Self::Rewrite(fields) => fields_of(REWRITE, fields),
        }
    }

    /// The item of `kind` whose fields are `fields`; none for a kind the schema hasn't, or fields that don't read as
    /// its kind's (a commit ID that isn't a full object ID among them).
    #[must_use]
    pub fn decode(kind: &str, fields: &BTreeMap<String, Scalar>) -> Option<Self> {
        let fields = fields.iter().map(|(name, value)| (name.as_str(), value));
        match kind {
            REVIEW => from_fields(fields).ok().map(Self::Review),
            ROUND => from_fields(fields).ok().map(Self::Round),
            CHAIN => from_fields(fields).ok().map(Self::Chain),
            COMMENT => from_fields(fields).ok().map(Self::Comment),
            REWRITE => from_fields(fields).ok().map(Self::Rewrite),
            _ => None,
        }
    }
}

/// The fields of a `kind` item holding `value`, which serializes as an object.
fn fields_of<T: Serialize>(kind: &str, value: &T) -> Result<BTreeMap<String, Scalar>> {
    match to_scalar(value) {
        Ok(Scalar::Map(fields)) => Ok(fields),
        Ok(_) => Err(Error::failed(format!(
            "a review's {kind} item isn't an object"
        ))),
        Err(e) => Err(Error::failed(format!("a review's {kind} item: {e}"))),
    }
}

impl RewriteFields {
    /// The item of `rewrite`, by its name.
    #[must_use]
    pub fn of(rewrite: &Rewrite) -> Self {
        Self {
            id: rewrite.id(),
            rewrite: rewrite.clone(),
        }
    }
}

/// A code review's baseline as its item keeps it: a commit, or none for no files.
fn baseline_kept(baseline: &dyn CodeVersion) -> Result<Option<CommitId>> {
    if let Some(commit) = baseline.commit() {
        return Ok(Some(commit.clone()));
    }
    if baseline.same_as(&no_files()) {
        return Ok(None);
    }
    Err(Error::Refused(
        "a review that starts from a stored change can't be kept on sidedb".into(),
    ))
}

/// What a code review of files reviewed whole starts from.
fn no_files() -> DiffCodeVersion {
    DiffCodeVersion {
        base: None,
        patch: Patch::default(),
    }
}

fn review_fields(review: &ReviewModel) -> Result<ReviewFields> {
    let identity = review.identity();
    let (kind, data, covers, references, submodule, baseline) = match review {
        ReviewModel::Code(code) => (
            ReviewKind::Code,
            &code.data,
            keys(&code.covers),
            keys(&code.references),
            code.submodule.clone(),
            baseline_kept(code.baseline())?,
        ),
        ReviewModel::Live(live) => (
            ReviewKind::Live,
            &live.data,
            Vec::new(),
            Vec::new(),
            None,
            Some(live.baseline.clone()),
        ),
    };
    Ok(ReviewFields {
        id: identity.id.clone(),
        number: identity.number,
        kind,
        title: data.title.as_str().to_owned(),
        summary: data.summary.as_str().to_owned(),
        status: data.status,
        covers,
        references,
        author: data.author.clone(),
        worker: data.worker.clone(),
        reviewers: data.reviewers.clone(),
        submodule,
        baseline,
        created: data.created,
        updated: data.updated,
    })
}

fn keys(handles: &[TaskHandle]) -> Vec<String> {
    handles.iter().map(ToString::to_string).collect()
}

fn round_fields(review: &ReviewId, kept: &Round) -> Result<RoundFields> {
    let round = &kept.content;
    let commit = round.version.commit().cloned().ok_or_else(|| {
        Error::Refused(format!(
            "round {} stored its change, which a review on sidedb can't keep",
            round.number
        ))
    })?;
    Ok(RoundFields {
        review: review.clone(),
        number: round.number,
        commit,
        note: round.note.clone(),
        by: round.by.clone(),
        at: kept.at,
    })
}

fn anchor_fields(anchor: &Anchor) -> AnchorFields {
    match anchor {
        Anchor::Line(origin) => AnchorFields::Line(origin.clone()),
        Anchor::Live(position) => AnchorFields::Live {
            path: position.path.clone(),
            line: position.line,
            content: position.content.clone(),
        },
        Anchor::File(file) => AnchorFields::File {
            commit: file.commit.clone(),
            path: file.path.clone(),
        },
        Anchor::Review => AnchorFields::Review,
    }
}

fn comment_fields(review: &ReviewId, chain: &ChainId, comment: &Comment) -> CommentFields {
    let content = &comment.content;
    CommentFields {
        review: review.clone(),
        chain: chain.clone(),
        id: content.id.clone(),
        kind: match content.kind {
            CommentKind::Remark => CommentKindFields::Remark,
            CommentKind::Poke => CommentKindFields::Poke,
        },
        author: content.author.clone(),
        body: content.body.as_str().to_owned(),
        state: match content.state {
            CommentState::Draft => CommentStateFields::Draft,
            CommentState::Published => CommentStateFields::Published,
        },
        at: comment.at,
    }
}

fn chain_items(review: &ReviewId, chain: &Chain) -> Vec<ReviewItem> {
    let place = &chain.place;
    let mut items = vec![ReviewItem::Chain(ChainFields {
        review: review.clone(),
        id: chain.id.clone(),
        anchor: anchor_fields(&place.anchor),
        made_in: place.made_in,
        snippet: place.snippet.as_ref().map(|s| s.text().to_owned()),
        first: chain.first.content.id.clone(),
        resolution: chain.resolution.as_ref().map(|r| ResolutionFields {
            by: r.by.clone(),
            at: r.at,
        }),
    })];
    items.extend(
        chain
            .comments()
            .map(|comment| ReviewItem::Comment(comment_fields(review, &chain.id, comment))),
    );
    items
}

/// `review` as its items: the review, then each round, each chain and its comments.
///
/// # Errors
/// `Refused` for what a review on sidedb can't keep: a round, or a baseline, that stored its change (a review an older
/// atm made, converted).
pub fn items_of(review: &ReviewModel) -> Result<Vec<ReviewItem>> {
    let id = &review.identity().id;
    let mut items = vec![ReviewItem::Review(review_fields(review)?)];
    let chains = match review {
        ReviewModel::Code(code) => {
            for round in code.rounds() {
                items.push(ReviewItem::Round(round_fields(id, round)?));
            }
            code.chains()
        }
        ReviewModel::Live(live) => live.chains.as_slice(),
    };
    for chain in chains {
        items.extend(chain_items(id, chain));
    }
    Ok(items)
}

fn invalid(review: &ReviewFields, what: &str) -> Error {
    Error::Invalid(format!("review {} can't be read: {what}", review.id.0))
}

fn handles(review: &ReviewFields, keys: &[String], what: &str) -> Result<Vec<TaskHandle>> {
    keys.iter()
        .map(|key| {
            TaskHandle::parse(key)
                .map_err(|_| invalid(review, &format!("{what} {key:?} is no task's key or ID")))
        })
        .collect()
}

fn anchor_of(anchor: AnchorFields) -> Anchor {
    match anchor {
        AnchorFields::Line(origin) => Anchor::Line(origin),
        AnchorFields::Live {
            path,
            line,
            content,
        } => Anchor::Live(LivePosition {
            path,
            line,
            content,
        }),
        AnchorFields::File { commit, path } => Anchor::File(FileVersion { commit, path }),
        AnchorFields::Review => Anchor::Review,
    }
}

fn comment_of(fields: CommentFields) -> Comment {
    Comment {
        content: CommentContent {
            id: fields.id,
            kind: match fields.kind {
                CommentKindFields::Remark => CommentKind::Remark,
                CommentKindFields::Poke => CommentKind::Poke,
            },
            author: fields.author,
            body: Markdown::new(fields.body),
            state: match fields.state {
                CommentStateFields::Draft => CommentState::Draft,
                CommentStateFields::Published => CommentState::Published,
            },
        },
        at: fields.at,
    }
}

/// A comment's place among its chain's: by when it was kept, then by its ID's number (`c9` before `c10`).
fn comment_order(comment: &Comment) -> (Instant, u64, String) {
    let id = &comment.content.id.0;
    let number = id
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .unwrap_or(u64::MAX);
    (comment.at, number, id.clone())
}

/// The chain `fields` keeps, with its comments among `comments`; none without its first comment (not synced yet,
/// or removed on another machine).
fn chain_of(fields: ChainFields, comments: &mut Vec<CommentFields>) -> Option<Chain> {
    let (mine, others): (Vec<CommentFields>, Vec<CommentFields>) = std::mem::take(comments)
        .into_iter()
        .partition(|c| c.chain == fields.id);
    *comments = others;
    let mut replies = Vec::new();
    let mut first = None;
    for comment in mine {
        if comment.id == fields.first {
            first = Some(comment_of(comment));
        } else {
            replies.push(comment_of(comment));
        }
    }
    replies.sort_by_key(comment_order);
    Some(Chain {
        id: fields.id,
        place: ChainPlace {
            anchor: anchor_of(fields.anchor),
            made_in: fields.made_in,
            snippet: fields.snippet.as_deref().map(Snippet::new),
        },
        first: first?,
        replies,
        resolution: fields.resolution.map(|r| Resolution { by: r.by, at: r.at }),
    })
}

/// The review `review`'s item and its parts' items make: its rounds in their order, its chains in the order they were
/// begun (by their first comment), each with its comments. A part of another review is left out, and so is a chain
/// whose first comment isn't there.
///
/// # Errors
/// `Invalid` when the review can't be known: a task key that isn't one, a live review without its baseline, rounds
/// that aren't 1, 2, … in order, or a chain made in a round the review hasn't.
pub fn review_of(review: &ReviewFields, parts: Vec<ReviewItem>) -> Result<ReviewModel> {
    let mut rounds = Vec::new();
    let mut chains = Vec::new();
    let mut comments = Vec::new();
    for part in parts {
        match part {
            ReviewItem::Round(round) if round.review == review.id => rounds.push(round),
            ReviewItem::Chain(chain) if chain.review == review.id => chains.push(chain),
            ReviewItem::Comment(comment) if comment.review == review.id => comments.push(comment),
            _ => {}
        }
    }
    let mut chains: Vec<Chain> = chains
        .into_iter()
        .filter_map(|chain| chain_of(chain, &mut comments))
        .collect();
    chains.sort_by_key(|chain| (comment_order(&chain.first), chain.id.0.clone()));
    let identity = ReviewIdentity::numbered(review.id.clone(), review.number);
    let data = ReviewData {
        title: ReviewTitle::new(review.title.clone()),
        summary: Markdown::new(review.summary.clone()),
        status: review.status,
        author: review.author.clone(),
        worker: review.worker.clone(),
        reviewers: review.reviewers.clone(),
        created: review.created,
        updated: review.updated,
    };
    if review.kind == ReviewKind::Live {
        let baseline = review
            .baseline
            .clone()
            .ok_or_else(|| invalid(review, "a live review needs its baseline"))?;
        return Ok(ReviewModel::Live(LiveReview {
            identity,
            data,
            baseline,
            chains,
        }));
    }
    let start: Box<dyn CodeVersion> = match &review.baseline {
        Some(commit) => Box::new(CommitCodeVersion {
            commit: commit.clone(),
        }),
        None => Box::new(no_files()),
    };
    let covers = handles(review, &review.covers, "its covered task")?;
    let mut code = CodeReview::starting_at(identity, data, covers, start);
    code.references = handles(review, &review.references, "its referenced task")?;
    code.submodule.clone_from(&review.submodule);
    rounds.sort_by_key(|round| round.number);
    for round in rounds {
        code.restore_round(Round {
            content: RoundContent {
                number: round.number,
                version: Box::new(CommitCodeVersion {
                    commit: round.commit,
                }),
                note: round.note,
                by: round.by,
            },
            at: round.at,
        })
        .map_err(|e| invalid(review, &e.to_string()))?;
    }
    for chain in chains {
        code.add_chain(chain)
            .map_err(|e| invalid(review, &e.to_string()))?;
    }
    Ok(ReviewModel::Code(code))
}

#[cfg(test)]
mod tests;
