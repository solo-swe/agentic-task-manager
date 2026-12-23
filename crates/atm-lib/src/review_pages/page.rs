//! A review's page, and a live review's working copy against its baseline, shown as a round it never stores
//! (ATM-1123).

use std::collections::BTreeMap;

use atm_common::Revision;
use atm_common::review::{ChainId, CommentId, ReviewVersion};
use atm_review::code_review::{
    CommitId, LiveReview, Markdown, ReviewData, ReviewIdentity, ReviewModel, ReviewTitle,
};
use serde::Serialize;

use super::{
    Actor, Anchor, Draft, Error, Patch, Project, Result, ReviewFilter, ReviewHeader, ReviewId,
    ReviewRef, ReviewStore, ReviewView, Round, RoundDiffs, ShownChain, ShownComment, ShownDraft,
    drafts_of, me, needs, reviews, reviews_stamp, rounds, shown_with,
};

/// A review's rounds, and a live review's working copy now as the round after them, not stored (ATM-1123)
pub(super) struct RoundSequence<'a> {
    review: &'a ReviewModel,
    number: u32,
    patch: Patch,
}

impl RoundDiffs for RoundSequence<'_> {
    fn diff_of(&self, round: u32) -> Result<Patch> {
        if round == self.number {
            Ok(self.patch.clone())
        } else {
            self.review.diff_of(round)
        }
    }
}

/// What a live review's page of its working copy now is made from, cheap to read (ATM-607): the same while the page
/// would be, so a browser's poll gets a 304 from it without a diff being made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LivePageStamp {
    /// The review's ID
    pub review: String,
    /// The round the page compares with, none for the round before
    pub against: Option<u32>,
    pub reviews: Option<Revision>,
    /// The working copy's state: `git status`, the changed files' sizes and times
    pub working_copy: String,
    /// Who asks: what they may do and edit is on the page
    pub reader: Option<Actor>,
    /// The reader's drafts, which the page shows (ATM-612)
    pub drafts: Vec<Draft>,
}

/// What a live review's page of its working copy now (`round` none) is made from. None for any other page, which
/// isn't tagged, and for a working copy whose state can't be read.
///
/// # Errors
/// No such review; the project isn't in git.
pub fn live_page_stamp(
    project: &Project,
    reference: &ReviewRef,
    round: Option<u32>,
    against: Option<u32>,
) -> Result<Option<LivePageStamp>> {
    if round.is_some() {
        return Ok(None);
    }
    let model = reviews::store(project)?.review(reference)?;
    if !reviews::is_live_review(&model) {
        return Ok(None);
    }
    let review = atm_review::wire::review(&model);
    let Some(working_copy) = reviews::vcs(project)?.working_state() else {
        return Ok(None);
    };
    Ok(Some(LivePageStamp {
        drafts: drafts_of(project, &review),
        review: review.header.id.0,
        against,
        reviews: reviews_stamp(project),
        working_copy,
        reader: project.actor().cloned(),
    }))
}

/// Whether the reader may take an action, and why not (ATM-633).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ActionPermission {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub why: Option<String>,
}

/// A review's page for one view, served in this order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewPage {
    pub review: ReviewHeader,
    pub summary: String,
    /// The branch it was found on.
    pub branch: Option<atm_common::BranchName>,
    /// The stored rounds only: a live review's working copy now isn't one.
    pub rounds: Vec<Round>,
    pub chains: Vec<ShownChain>,
    /// The reader's drafts (ATM-612).
    pub drafts: Vec<ShownDraft>,
    pub view: ReviewView,
    pub needs_you: bool,
    pub you: Actor,
    /// Who answers it and whether they listen, as this machine knows (ATM-1157); none for a live or ended review.
    pub listener: Option<crate::review_listen::ReviewListener>,
    /// How a decision made here reaches the other clones (ATM-1159).
    pub delivery: DecisionDelivery,
    /// What the reader may do, and why not (ATM-633, docs/task-review-state-machine.md §5.2), by action: the
    /// machine's answer, so the page shows a button for what the server allows and never repeats the rules.
    pub can: BTreeMap<&'static str, ActionPermission>,
}

/// How a decision made on a review page reaches the project's other clones (ATM-1159, design §2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum DecisionDelivery {
    /// Where everyone reads it: no clone of a shared branch waits on it.
    Here,
    /// On a shared branch: it goes out with the reader's next pull and push.
    NextPush,
}

impl DecisionDelivery {
    /// The project's: [`DecisionDelivery::NextPush`] when its workflow shares its branch (`meta.workflow.shared`) and
    /// its reviews are in git.
    #[must_use]
    pub fn of(project: &Project) -> Self {
        let shared = crate::settings::get_workflow(project)
            .ok()
            .flatten()
            .is_some_and(|w| w.shared() == Some(true));
        if shared && project.vcs().is_some_and(|v| v.in_repository()) {
            Self::NextPush
        } else {
            Self::Here
        }
    }
}

/// What `me` may do on the review, by action, with `drafts`, the reader's own: those sent with a decision count as
/// open, as `submit_decision` counts them (ATM-1135).
///
/// # Errors
/// No such review, or the task file can't be read.
fn permissions(
    project: &Project,
    reference: &ReviewRef,
    me: &Actor,
    drafts: &[Draft],
) -> Result<BTreeMap<&'static str, ActionPermission>> {
    let open_drafts: Vec<String> = drafts
        .iter()
        .filter(|d| d.is_top_level())
        .map(|d| format!("{} (your draft)", d.id))
        .collect();
    Ok(crate::lifecycle::can(project, reference, me, &open_drafts)?
        .into_iter()
        .map(|(action, answer)| {
            let permission = ActionPermission {
                ok: answer.is_ok(),
                why: answer.err().map(|why| why.to_string()),
            };
            (action, permission)
        })
        .collect())
}

/// A chain's comments as a page shows them, without its place in a view: a page applying a change keeps the place it
/// has (a reply, a resolve or an edit never moves a chain); a new one made on the round shown it places at its lines,
/// as [`rounds::place`] does; any other, it reads the page for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ChainComments {
    pub id: ChainId,
    pub anchor: Anchor,
    pub comments: Vec<ShownComment>,
}

/// What a change to a review leaves a page showing it to apply (ATM-982), so it shows the change without reading the
/// review again: the review's header (its status, its time), the chain the change was in, and what the reader may do
/// now (resolving the last open comment lets them approve).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewChange {
    pub review: ReviewHeader,
    /// The review's version after the change (ATM-1147), the same one its page is read at.
    pub version: ReviewVersion,
    /// The chain holding `comment`; none for a change to the review as a whole.
    pub chain: Option<ChainComments>,
    pub needs_you: bool,
    pub can: BTreeMap<&'static str, ActionPermission>,
}

/// The review `reference` as a change to it, in the chain holding `comment` (a top-level comment or a reply), left it.
///
/// # Errors
/// No such review, or no such comment in it.
pub fn review_change(
    project: &Project,
    reference: &ReviewRef,
    comment: Option<&CommentId>,
) -> Result<ReviewChange> {
    let model = reviews::store(project)?.review(reference)?;
    let review = reviews::served(project, &model);
    let me = me(project);
    let chain = comment
        .map(|id| {
            review
                .chain_of(id)
                .map(|c| ChainComments {
                    id: c.id.clone(),
                    anchor: c.anchor.clone(),
                    comments: c
                        .comments
                        .iter()
                        .map(|t| ShownComment::of(t, &me))
                        .collect(),
                })
                .ok_or_else(|| {
                    Error::NotFound(format!("{}: no comment {id}", review.header.reference))
                })
        })
        .transpose()?;
    let drafts = drafts_of(project, &review);
    permissions(project, &review.header.reference, &me, &drafts).map(|can| ReviewChange {
        needs_you: needs(model.data(), &me),
        version: review.version(),
        review: review.header,
        chain,
        can,
    })
}

/// Where a chain stands in its review's latest round (ATM-1130), as `atm review comments` lists it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, specta::Type)]
pub struct ChainStanding {
    pub chain: atm_common::review::ChainId,
    pub round: u32,
    #[serde(flatten)]
    pub placement: super::ViewPlacement,
}

/// Where each chain of `reference` stands in its latest round stored: on its lines (followed from its blame origin, or
/// by its quote as before), or drifted to where it was made, outdated by the commit that changed its line.
///
/// # Errors
/// No such review, or one with no rounds; the project isn't in git.
pub fn chain_standings(project: &Project, reference: &ReviewRef) -> Result<Vec<ChainStanding>> {
    let model = reviews::store(project)?.review(reference)?;
    let review = reviews::served(project, &model);
    let latest = review
        .rounds
        .last()
        .map(|r| r.number)
        .ok_or_else(|| Error::NotFound(format!("{} has no rounds", review.header.reference)))?;
    let vcs = reviews::vcs(project)?;
    let diffs = rounds::RoundTrees::new(&model);
    Ok(review
        .chains
        .iter()
        .map(|chain| ChainStanding {
            chain: chain.id.clone(),
            round: latest,
            placement: super::view::placement(&vcs, &diffs, &review, &chain.anchor, (latest, None)),
        })
        .collect())
}

/// A live review's working copy now (ADR-018 §4.7, ATM-1123): the working tree against its baseline, the one view it
/// has, shown as its round 1 and never stored.
///
/// # Errors
/// It has no baseline, the baseline is gone from this clone, or git fails.
fn working_copy(
    project: &Project,
    vcs: &atm_vcs::Vcs,
    review: &atm_common::review::Review,
) -> Result<atm_review::NewRound> {
    let baseline =
        review.header.baseline.as_ref().ok_or_else(|| {
            Error::NotFound(format!("{} has no baseline", review.header.reference))
        })?;
    rounds::from_working(vcs, baseline.as_str(), &project.review_actor())
}

/// What an unsaved live view is served at (ATM-628): `reviews/live`, never a review's reference (those are `CR-N`).
pub const UNSAVED_LIVE: &str = "live";

/// The title a live review is saved with by its first comment (ATM-628).
pub const LIVE_TITLE: &str = "Live review";

/// An unsaved live view as a review (ATM-628): the working copy against `base` (else `HEAD`), the reader its reviewer,
/// no comments, nothing stored. What its page shows, and what its first comment is checked on before it is saved.
///
/// # Errors
/// The project isn't in git, or `base` isn't a commit here.
pub(crate) fn unsaved_live_review(project: &Project, base: Option<&str>) -> Result<ReviewModel> {
    let baseline = rounds::baseline(&reviews::vcs(project)?, base.unwrap_or("HEAD"))?;
    let now = project.now();
    Ok(ReviewModel::Live(LiveReview {
        identity: ReviewIdentity {
            id: ReviewId(UNSAVED_LIVE.into()),
            number: 0,
            reference: ReviewRef(UNSAVED_LIVE.into()),
        },
        data: ReviewData {
            title: ReviewTitle::new(LIVE_TITLE),
            summary: Markdown::new(""),
            status: atm_common::review::Status::Live,
            author: None,
            worker: None,
            reviewers: vec![me(project)],
            created: now,
            updated: now,
        },
        baseline: CommitId::new(baseline),
        chains: Vec::new(),
    }))
}

/// What an unsaved view's page is made from (ATM-628): the working copy's state, as a live review's, so the page's
/// poll costs nothing while it is the same. None when the working copy's state can't be read.
///
/// # Errors
/// The project isn't in git.
pub fn unsaved_live_stamp(project: &Project, base: Option<&str>) -> Result<Option<LivePageStamp>> {
    let Some(working_copy) = reviews::vcs(project)?.working_state() else {
        return Ok(None);
    };
    Ok(Some(LivePageStamp {
        review: format!("{UNSAVED_LIVE}:{}", base.unwrap_or("HEAD")),
        against: None,
        reviews: None,
        working_copy,
        reader: project.actor().cloned(),
        drafts: Vec::new(),
    }))
}

/// An unsaved live view's page (ATM-628): the working copy against `base` (else `HEAD`) as a live review's page shows
/// it, with no CR number and nothing stored. The reader may comment (the first comment saves it) and set its baseline
/// (the page's own address); nothing else until it is saved.
///
/// # Errors
/// The project isn't in git, `base` isn't a commit here, or git fails.
pub fn unsaved_live_page(project: &Project, base: Option<&str>) -> Result<ReviewPage> {
    let model = unsaved_live_review(project, base)?;
    let mut review = atm_review::wire::review(&model);
    let vcs = reviews::vcs(project)?;
    let me = me(project);
    let new = working_copy(project, &vcs, &review)?;
    let (unstored, patch) = rounds::unstored(1, new, project.now());
    review.rounds.push(unstored);
    let diffs = RoundSequence {
        review: &model,
        number: 1,
        patch,
    };
    let (mut view, chains, drafts) = shown_with(&vcs, &diffs, &review, (1, None), &[], &me)?;
    view.now = true;
    let not_saved = || ActionPermission {
        ok: false,
        why: Some("This live view isn't saved: your first comment saves it as a review".into()),
    };
    let allowed = || ActionPermission {
        ok: true,
        why: None,
    };
    let can = [
        ("approve", not_saved()),
        ("request_changes", not_saved()),
        ("comment", allowed()),
        ("round", not_saved()),
        ("close", allowed()),
        ("reopen", not_saved()),
        ("skip", not_saved()),
        ("baseline", allowed()),
    ]
    .into_iter()
    .collect();
    Ok(ReviewPage {
        needs_you: false,
        listener: None,
        delivery: DecisionDelivery::of(project),
        review: review.header,
        summary: review.summary,
        branch: project.store().branch(),
        rounds: Vec::new(),
        chains,
        drafts,
        view,
        you: me,
        can,
    })
}

/// A review's page for one view (`round`, the latest when none; `against`, an earlier round). A live review is its
/// working copy against its baseline (`view.now`, ADR-018 §4.7, ATM-1123), shown as round 1, which it never stores.
///
/// # Errors
/// No such review, round, or the round against itself; the project isn't in git; a round's tree can't be had here.
pub fn review_page(
    project: &Project,
    reference: &ReviewRef,
    round: Option<u32>,
    against: Option<u32>,
) -> Result<ReviewPage> {
    let reading = atm_common::timings::phase("review page: read the review");
    let model = reviews::store(project)?.review(reference)?;
    let mut review = reviews::served(project, &model);
    drop(reading);
    let stored = review.rounds.clone();
    let vcs = reviews::vcs(project)?;
    // A live review is served with no rounds
    let now = review.rounds.is_empty();
    let working = if now {
        Some(working_copy(project, &vcs, &review)?)
    } else {
        None
    };
    let latest = match review.rounds.last() {
        Some(last) => last.number,
        None if now => 0,
        None => {
            return Err(Error::NotFound(format!(
                "{} has no rounds",
                review.header.reference
            )));
        }
    };
    let drafts = drafts_of(project, &review);
    let me = me(project);
    let showing = atm_common::timings::phase("review page: the round shown");
    let marked = working.is_none();
    let (mut view, chains, shown_drafts) = match working {
        Some(new) => {
            let number = latest + 1;
            let (unstored, patch) = rounds::unstored(number, new, project.now());
            review.rounds.push(unstored);
            let diffs = RoundSequence {
                review: &model,
                number,
                patch,
            };
            shown_with(&vcs, &diffs, &review, (number, against), &drafts, &me)?
        }
        None => shown_with(
            &vcs,
            &model,
            &review,
            (round.unwrap_or(latest), against),
            &drafts,
            &me,
        )?,
    };
    view.now = now;
    drop(showing);
    // Each file's lines the review's tasks wrote (ATM-1129); a working copy has no commits to blame
    let owning = atm_common::timings::phase("review page: whose each line is");
    if marked
        && let Some(lines) = super::review_lines(project, &vcs, &review, (view.round, against))
    {
        for file in &mut view.files {
            file.review_lines = lines.get(&file.path).cloned();
        }
    }
    drop(owning);
    let branching = atm_common::timings::phase("review page: its branch");
    let branch = reviews::list_naming(project, &ReviewFilter::default())
        .ok()
        .and_then(|all| {
            all.into_iter()
                .find(|f| f.review.identity().id == model.identity().id)
        })
        .and_then(|f| f.branch);
    drop(branching);
    let _permitting = atm_common::timings::phase("review page: what the reader may do");
    let can = permissions(project, &review.header.reference, &me, &drafts)?;
    Ok(ReviewPage {
        needs_you: needs(model.data(), &me),
        listener: crate::review_listen::open_listener(project, model.data()),
        delivery: DecisionDelivery::of(project),
        review: review.header,
        summary: review.summary,
        branch,
        rounds: stored,
        chains,
        drafts: shown_drafts,
        view,
        you: me,
        can,
    })
}
