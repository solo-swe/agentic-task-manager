//! A review as sidedb items, and back (ADR-018 §3, §7): the review, each round, each chain (with its first comment) and
//! each reply an item of its kind ([`super::schema`]), each naming its review by its ID, a reply its chain by the
//! chain's item. Each item's fields are its type's here, serialized as sidedb's scalars, so every commit ID read back is
//! checked as a full object ID before it can reach the VCS (ATM-659): an item whose fields don't read is none.
//!
//! Two replicas apart may each take a review's next round, chain or comment: their items are two, under one number or
//! ID. The review is read with them settled as the folders settle them (CR-520 c25): the rounds numbered in the order
//! they were added, and of two chains or comments under one ID the later takes the next free one ([`HeldReview`]); the
//! next write keeps them so ([`HeldReview::plan`]). Two reviews of one number keep it, as `CR-8.1` and `CR-8.2`.

use std::collections::{BTreeMap, BTreeSet};

use atm_common::review::{ChainId, CommentId, ReviewId, Status, Takeover};
use atm_common::{Actor, Error, Instant, ProjectPath, Result, TaskHandle};
use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget, field_ops};
use atm_fs::sidedb::scalar::{from_fields, to_scalar};
use atm_vcs::{LineNumber, LineOrigin};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sidedb::{ItemId, Scalar};

use super::schema::{CHAIN, COMMENT, REVIEW, REWRITE, ROUND, is_text};
use crate::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, CodeVersion, Comment, CommentContent, CommentKind,
    CommentState, CommitCodeVersion, CommitId, DiffCodeVersion, FileVersion, LivePosition,
    LiveReview, Markdown, Resolution, ReviewData, ReviewIdentity, ReviewModel, ReviewTitle,
    Rewrite, RewriteId, Round, RoundContent, RoundNumber, Snippet, ordinal,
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

/// What a round is: a commit, or a change it stored (a working copy's, on its base commit, or on none).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "snake_case")]
pub enum RoundVersion {
    Commit {
        commit: CommitId,
    },
    Change {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<CommitId>,
        patch: Patch,
    },
}

/// A round's item: what it is, and its author's note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundFields {
    pub review: ReviewId,
    pub number: RoundNumber,
    pub version: RoundVersion,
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

/// A chain's item: where it is, its resolution, and its first comment, which begins it and goes with it. Its replies
/// are items of their own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChainFields {
    pub review: ReviewId,
    pub id: ChainId,
    pub anchor: AnchorFields,
    pub made_in: RoundNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolution: Option<ResolutionFields>,
    /// Its first comment's ID
    pub comment: CommentId,
    pub kind: CommentKindFields,
    pub author: Actor,
    pub body: String,
    pub state: CommentStateFields,
    pub at: Instant,
}

/// The item of a chain, as a reply names it: two replicas' chains under one ID are two items, so a reply is never
/// another chain's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChainItem(pub ItemId);

impl Serialize for ChainItem {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ChainItem {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map(Self)
            .map_err(|_| serde::de::Error::custom(format!("{text:?} is no item's ID")))
    }
}

/// A reply's item: its chain's item, who wrote it, its text, whether it is shown yet, and when it was kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentFields {
    pub review: ReviewId,
    pub chain: ChainItem,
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

/// An item of the reviews' database, as what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewItem {
    Review(ReviewFields),
    Round(RoundFields),
    Chain(ChainFields),
    Comment(CommentFields),
    Rewrite(RewriteFields),
}

/// What tells one part of a review from its others, the review's ID aside: a write finds the item it changes by it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartKey {
    Review,
    Round(RoundNumber),
    Chain(ChainId),
    /// A reply (a chain's first comment is its chain's)
    Comment(CommentId),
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

    /// Which part of its review it is; none for a rewrite.
    #[must_use]
    pub fn key(&self) -> Option<PartKey> {
        match self {
            Self::Review(_) => Some(PartKey::Review),
            Self::Round(round) => Some(PartKey::Round(round.number)),
            Self::Chain(chain) => Some(PartKey::Chain(chain.id.clone())),
            Self::Comment(comment) => Some(PartKey::Comment(comment.id.clone())),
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
    let version = &*round.version;
    let version = if let Some(diff) = version.as_any().downcast_ref::<DiffCodeVersion>() {
        RoundVersion::Change {
            base: diff.base.clone(),
            patch: diff.patch.clone(),
        }
    } else {
        let commit = version.commit().cloned().ok_or_else(|| {
            Error::failed(format!("round {}'s version can't be kept", round.number))
        })?;
        RoundVersion::Commit { commit }
    };
    Ok(RoundFields {
        review: review.clone(),
        number: round.number,
        version,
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

fn kind_fields(kind: CommentKind) -> CommentKindFields {
    match kind {
        CommentKind::Remark => CommentKindFields::Remark,
        CommentKind::Poke => CommentKindFields::Poke,
    }
}

fn state_fields(state: CommentState) -> CommentStateFields {
    match state {
        CommentState::Draft => CommentStateFields::Draft,
        CommentState::Published => CommentStateFields::Published,
    }
}

fn chain_fields(review: &ReviewId, chain: &Chain) -> ChainFields {
    let place = &chain.place;
    let first = &chain.first;
    ChainFields {
        review: review.clone(),
        id: chain.id.clone(),
        anchor: anchor_fields(&place.anchor),
        made_in: place.made_in,
        snippet: place.snippet.as_ref().map(|s| s.text().to_owned()),
        resolution: chain.resolution.as_ref().map(|r| ResolutionFields {
            by: r.by.clone(),
            at: r.at,
        }),
        comment: first.content.id.clone(),
        kind: kind_fields(first.content.kind),
        author: first.content.author.clone(),
        body: first.content.body.as_str().to_owned(),
        state: state_fields(first.content.state),
        at: first.at,
    }
}

fn reply_fields(review: &ReviewId, chain: ChainItem, reply: &Comment) -> CommentFields {
    let content = &reply.content;
    CommentFields {
        review: review.clone(),
        chain,
        id: content.id.clone(),
        kind: kind_fields(content.kind),
        author: content.author.clone(),
        body: content.body.as_str().to_owned(),
        state: state_fields(content.state),
        at: reply.at,
    }
}

/// `review` as its items: the review, then each round, each chain and its replies, a reply naming its chain's item in
/// `chain_items`.
///
/// # Errors
/// `Refused` for a baseline that is a stored change (an older atm's review, converted); a reply in a chain that has no
/// item yet (`chain_items` hasn't it), or a round whose version can't be kept.
pub fn items_of(
    review: &ReviewModel,
    chain_items: &BTreeMap<ChainId, ItemId>,
) -> Result<Vec<ReviewItem>> {
    let id = &review.identity().id;
    let mut items = vec![ReviewItem::Review(review_fields(review)?)];
    for round in review.rounds() {
        items.push(ReviewItem::Round(round_fields(id, round)?));
    }
    for chain in review.chains() {
        items.push(ReviewItem::Chain(chain_fields(id, chain)));
        if chain.replies.is_empty() {
            continue;
        }
        let item = chain_items.get(&chain.id).ok_or_else(|| {
            Error::failed(format!(
                "{}: chain {} has no item yet to reply in",
                review.identity().reference,
                chain.id.0
            ))
        })?;
        items.extend(
            chain
                .replies
                .iter()
                .map(|reply| ReviewItem::Comment(reply_fields(id, ChainItem(*item), reply))),
        );
    }
    Ok(items)
}

/// A review as the database holds it: its item, and its parts' items, each with its ID, as they were read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldReview {
    pub item: ItemId,
    pub review: ReviewFields,
    pub parts: Vec<(ItemId, ReviewItem)>,
}

/// A review read from its items, its numbers and IDs settled: the review, and which item holds each of its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettledReview {
    pub review: ReviewModel,
    pub items: BTreeMap<PartKey, ItemId>,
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

fn comment_kind(kind: CommentKindFields) -> CommentKind {
    match kind {
        CommentKindFields::Remark => CommentKind::Remark,
        CommentKindFields::Poke => CommentKind::Poke,
    }
}

fn comment_state(state: CommentStateFields) -> CommentState {
    match state {
        CommentStateFields::Draft => CommentState::Draft,
        CommentStateFields::Published => CommentState::Published,
    }
}

fn reply_of(fields: CommentFields) -> Comment {
    Comment {
        content: CommentContent {
            id: fields.id,
            kind: comment_kind(fields.kind),
            author: fields.author,
            body: Markdown::new(fields.body),
            state: comment_state(fields.state),
        },
        at: fields.at,
    }
}

fn chain_of(fields: ChainFields, replies: Vec<Comment>) -> Chain {
    Chain {
        id: fields.id,
        place: ChainPlace {
            anchor: anchor_of(fields.anchor),
            made_in: fields.made_in,
            snippet: fields.snippet.as_deref().map(Snippet::new),
        },
        first: Comment {
            content: CommentContent {
                id: fields.comment,
                kind: comment_kind(fields.kind),
                author: fields.author,
                body: Markdown::new(fields.body),
                state: comment_state(fields.state),
            },
            at: fields.at,
        },
        replies,
        resolution: fields.resolution.map(|r| Resolution { by: r.by, at: r.at }),
    }
}

/// The IDs `ids` (in the order their items were kept) with each one an earlier item has already given the next free
/// one of `letter`: one past the highest of them all.
fn settle_ids<'a>(letter: char, ids: impl IntoIterator<Item = &'a mut String>) {
    let mut ids: Vec<&mut String> = ids.into_iter().collect();
    let mut highest = ids.iter().map(|id| ordinal(id)).max().unwrap_or(0);
    let mut seen = BTreeSet::new();
    for id in &mut ids {
        if !seen.insert(id.clone()) {
            highest += 1;
            **id = format!("{letter}{highest}");
            seen.insert(id.clone());
        }
    }
}

impl HeldReview {
    /// The fields of each of its items, as they were read.
    fn stored_fields(&self) -> Result<BTreeMap<ItemId, BTreeMap<String, Scalar>>> {
        let mut stored =
            BTreeMap::from([(self.item, ReviewItem::Review(self.review.clone()).fields()?)]);
        for (id, part) in &self.parts {
            stored.insert(*id, part.fields()?);
        }
        Ok(stored)
    }

    /// The review its items make, its numbers and IDs taken apart settled: its rounds numbered in the order they were
    /// added, its chains in the order they were begun, each with its replies by when they were kept; of two chains or
    /// comments under one ID, the later takes the next free one. A part of another review is left out, and so is a
    /// reply whose chain isn't there (removed on another replica).
    ///
    /// # Errors
    /// `Invalid` when the review can't be known: a task key that isn't one, a live review without its baseline, or a
    /// chain made in a round the review hasn't.
    pub fn settled(&self) -> Result<SettledReview> {
        let review = &self.review;
        let mut rounds = Vec::new();
        let mut chains = Vec::new();
        let mut replies = Vec::new();
        for (item, part) in &self.parts {
            match part {
                ReviewItem::Round(r) if r.review == review.id => rounds.push((*item, r.clone())),
                ReviewItem::Chain(c) if c.review == review.id => chains.push((*item, c.clone())),
                ReviewItem::Comment(c) if c.review == review.id => replies.push((*item, c.clone())),
                _ => {}
            }
        }
        rounds.sort_by(|(a, x), (b, y)| (x.number, x.at, a).cmp(&(y.number, y.at, b)));
        chains.sort_by(|(a, x), (b, y)| (x.at, a).cmp(&(y.at, b)));
        replies.retain(|(_, reply)| {
            chains
                .iter()
                .any(|(item, _)| ChainItem(*item) == reply.chain)
        });
        replies.sort_by(|(a, x), (b, y)| (x.at, a).cmp(&(y.at, b)));
        let mut items = BTreeMap::from([(PartKey::Review, self.item)]);
        for (n, (item, round)) in (1..).zip(&mut rounds) {
            round.number = RoundNumber::new(n).unwrap_or(round.number);
            items.insert(PartKey::Round(round.number), *item);
        }
        settle_ids('t', chains.iter_mut().map(|(_, c)| &mut c.id.0));
        let mut comments: Vec<(Instant, ItemId, &mut String)> = chains
            .iter_mut()
            .map(|(item, c)| (c.at, *item, &mut c.comment.0))
            .chain(
                replies
                    .iter_mut()
                    .map(|(item, r)| (r.at, *item, &mut r.id.0)),
            )
            .collect();
        comments.sort_by_key(|(at, item, _)| (*at, *item));
        settle_ids('c', comments.into_iter().map(|(_, _, id)| id));
        let mut model_chains = Vec::new();
        for (item, chain) in chains {
            items.insert(PartKey::Chain(chain.id.clone()), item);
            let mut own = Vec::new();
            for (reply_item, reply) in replies.iter().filter(|(_, r)| r.chain == ChainItem(item)) {
                items.insert(PartKey::Comment(reply.id.clone()), *reply_item);
                own.push(reply_of(reply.clone()));
            }
            model_chains.push(chain_of(chain, own));
        }
        let review = model_of(review, rounds, model_chains)?;
        Ok(SettledReview { review, items })
    }

    /// The lines of the one import that make its items hold `after`, read as `settled` (which item holds each part):
    /// an item whose fields changed gets those set and the ones it shouldn't hold unset, a part it hasn't is created,
    /// and an item it holds that `after` hasn't (a part removed, a reply whose chain is gone) is deleted. Numbers and
    /// IDs settled are written so.
    ///
    /// # Errors
    /// As [`items_of`].
    pub fn plan(&self, settled: &SettledReview, after: &ReviewModel) -> Result<Vec<ImportLine>> {
        plan(&self.stored_fields()?, &settled.items, after)
    }
}

/// The review of `review`'s item, with its settled `rounds` and chains.
///
/// # Errors
/// As [`HeldReview::settled`].
fn model_of(
    review: &ReviewFields,
    rounds: Vec<(ItemId, RoundFields)>,
    model_chains: Vec<Chain>,
) -> Result<ReviewModel> {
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
            chains: model_chains,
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
    for (_, round) in rounds {
        let version: Box<dyn CodeVersion> = match round.version {
            RoundVersion::Commit { commit } => Box::new(CommitCodeVersion { commit }),
            RoundVersion::Change { base, patch } => Box::new(DiffCodeVersion { base, patch }),
        };
        code.restore_round(Round {
            content: RoundContent {
                number: round.number,
                version,
                note: round.note,
                by: round.by,
            },
            at: round.at,
        })?;
    }
    for chain in model_chains {
        code.add_chain(chain)
            .map_err(|e| invalid(review, &e.to_string()))?;
    }
    Ok(ReviewModel::Code(code))
}

/// The lines of the one import that keep the new review `review`.
///
/// # Errors
/// As [`items_of`].
pub fn new_review_lines(review: &ReviewModel) -> Result<Vec<ImportLine>> {
    plan(&BTreeMap::new(), &BTreeMap::new(), review)
}

fn plan(
    stored: &BTreeMap<ItemId, BTreeMap<String, Scalar>>,
    items: &BTreeMap<PartKey, ItemId>,
    after: &ReviewModel,
) -> Result<Vec<ImportLine>> {
    let chain_items: BTreeMap<ChainId, ItemId> = items
        .iter()
        .filter_map(|(key, item)| match key {
            PartKey::Chain(id) => Some((id.clone(), *item)),
            _ => None,
        })
        .collect();
    let mut lines = Vec::new();
    let mut kept = BTreeSet::new();
    let none = BTreeMap::new();
    for wanted in items_of(after, &chain_items)? {
        let kind = wanted.kind();
        let fields = wanted.fields()?;
        let held = wanted.key().and_then(|key| items.get(&key));
        let before = held.and_then(|item| stored.get(item)).unwrap_or(&none);
        let ops = field_ops(before, &fields, |field| is_text(kind, field));
        match held {
            Some(item) => {
                kept.insert(*item);
                if !ops.is_empty() {
                    lines.push(ImportLine {
                        target: LineTarget::Update(*item),
                        ops,
                    });
                }
            }
            None => lines.push(ImportLine {
                target: LineTarget::Create(kind),
                ops,
            }),
        }
    }
    for item in stored.keys().filter(|item| !kept.contains(item)) {
        lines.push(ImportLine {
            target: LineTarget::Update(*item),
            ops: vec![ItemOp::Delete],
        });
    }
    Ok(lines)
}

#[cfg(test)]
mod tests;
