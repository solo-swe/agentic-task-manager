use std::collections::BTreeMap;

use atm_common::Revision;
use atm_common::review::{ChainId, CommentId, ReviewVersion};
use atm_review::code_review::{
    CodeReview, CommentState, CommitId, LiveReview, Markdown, ReviewData, ReviewIdentity,
    ReviewModel, ReviewTitle,
};
use serde::Serialize;

use super::{
    Actor, Anchor, Draft, Error, FIRST_PATCH_BYTES, PageRounds, Project, Result, ReviewHeader,
    ReviewId, ReviewRef, ReviewStore, ReviewView, Round, ShownChain, ShownComment, ShownDraft,
    ViewFile, ViewKey, drafts_of, keep_first_patches, me, needs, placed_with, reviews,
    reviews_stamp, rounds, shown_with, view, view_of,
};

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
    let Some(working_copy) = reviews::vcs(project)?.working_state() else {
        return Ok(None);
    };
    Ok(Some(LivePageStamp {
        drafts: drafts_of(project, reference),
        review: model.identity().id.0.clone(),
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
    /// The review's version this page shows (ATM-1358): what the page waits on a change from; none for an unsaved
    /// live view, which isn't stored.
    pub version: Option<ReviewVersion>,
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

/// A review's version now (ATM-1358): what `…/reviews/<CR>/changes` answers once the review is at another version
/// than its page shows, so the page reads it again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewVersionAnswer {
    pub review: ReviewRef,
    pub version: ReviewVersion,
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
    let review = atm_review::wire::review(&model);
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
    let drafts = drafts_of(project, reference);
    permissions(project, &review.header.reference, &me, &drafts).map(|can| ReviewChange {
        needs_you: needs(model.data(), &me),
        version: model.version(),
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
    let no_rounds = || Error::NotFound(format!("{} has no rounds", model.identity().reference));
    let ReviewModel::Code(code) = &model else {
        return Err(no_rounds());
    };
    let latest = code
        .rounds()
        .last()
        .map(|r| r.content.number.get())
        .ok_or_else(no_rounds)?;
    let vcs = reviews::vcs(project)?;
    let trees = PageRounds::stored(code);
    let published: Vec<_> = code
        .chains()
        .iter()
        .filter(|chain| chain.first.content.state == CommentState::Published)
        .collect();
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    let (vcs, trees) = (&vcs, &trees);
    std::thread::scope(|scope| {
        let placing: Vec<_> = published
            .chunks(published.len().div_ceil(threads).max(1))
            .map(|some| {
                scope.spawn(move || {
                    some.iter()
                        .map(|chain| ChainStanding {
                            chain: chain.id.clone(),
                            round: latest,
                            placement: super::view::placement(
                                vcs,
                                trees,
                                &chain.place,
                                (latest, None),
                            ),
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        let mut standings = Vec::with_capacity(published.len());
        for part in placing {
            let placed = part
                .join()
                .map_err(|_| Error::failed("placing the review's comments panicked"))?;
            standings.extend(placed);
        }
        Ok(standings)
    })
}

fn with_working_copy(
    project: &Project,
    vcs: &atm_vcs::Vcs,
    live: &LiveReview,
) -> Result<CodeReview> {
    let working = rounds::from_working(vcs, &live.baseline.to_string(), &project.review_actor())?;
    Ok(rounds::with_working_copy(live, working, project.now()))
}

/// What an unsaved live view is served at (ATM-628): `reviews/live`, never a review's reference (those are `CR-N`).
pub const UNSAVED_LIVE: &str = "live";

/// The title a live review is saved with by its first comment (ATM-628).
pub const LIVE_TITLE: &str = "Live review";

fn unsaved_live_review(project: &Project, base: Option<&str>) -> Result<LiveReview> {
    let baseline = rounds::baseline(&reviews::vcs(project)?, base.unwrap_or("HEAD"))?;
    let now = project.now();
    Ok(LiveReview {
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
    })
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
    let live = unsaved_live_review(project, base)?;
    let vcs = reviews::vcs(project)?;
    let me = me(project);
    let code = with_working_copy(project, &vcs, &live)?;
    let trees = PageRounds::working_copy(&code);
    let (mut view, chains, drafts) = shown_with(&vcs, &trees, (1, None), &[], &me)?;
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
        version: None,
        needs_you: false,
        listener: None,
        delivery: DecisionDelivery::of(project),
        summary: live.data.summary.as_str().to_owned(),
        review: reviews::served_header(&ReviewModel::Live(live)),
        branch: project.here().branch,
        rounds: Vec::new(),
        chains,
        drafts,
        view,
        you: me,
        can,
    })
}

/// Files of a review's view with their patches: those a page's first answer left without one, asked as they near the
/// view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewFiles {
    pub files: Vec<ViewFile>,
}

/// How many paths one ask for a review's files may name.
pub const MAX_ASKED_FILES: usize = 200;

/// The files at `paths` (a renamed file by its path and its old one) of the review's view (`round`, the latest when
/// none; `against`, an earlier round), each with its patch and its review's lines.
///
/// # Errors
/// No paths or more than [`MAX_ASKED_FILES`]; as [`review_page`].
pub fn review_files(
    project: &Project,
    reference: &ReviewRef,
    (round, against): (Option<u32>, Option<u32>),
    paths: &[String],
) -> Result<ReviewFiles> {
    if paths.is_empty() || paths.len() > MAX_ASKED_FILES {
        return Err(Error::Invalid(format!(
            "name between 1 and {MAX_ASKED_FILES} files"
        )));
    }
    let model = reviews::store(project)?.review(reference)?;
    let vcs = reviews::vcs(project)?;
    let working;
    let (trees, shown) = match &model {
        ReviewModel::Live(live) => {
            working = with_working_copy(project, &vcs, live)?;
            (PageRounds::working_copy(&working), 1)
        }
        ReviewModel::Code(code) => {
            let latest = code.rounds().last().map(|r| r.content.number.get());
            let latest = latest.ok_or_else(|| {
                Error::NotFound(format!("{} has no rounds", model.identity().reference))
            })?;
            (PageRounds::stored(code), round.unwrap_or(latest))
        }
    };
    let mut view = view_of(&vcs, &trees, (shown, against), paths)?;
    if matches!(model, ReviewModel::Code(_))
        && let Some(lines) =
            super::review_lines(project, &vcs, trees.review(), (view.round, against))
    {
        for file in &mut view.files {
            file.review_lines = lines.get(&file.path).cloned();
        }
    }
    Ok(ReviewFiles {
        files: view
            .files
            .into_iter()
            .filter(|f| paths.contains(&f.path))
            .collect(),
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
    let store = reviews::store(project)?;
    if let Some(why) = store.unreached() {
        return Err(atm_common::Error::failed(why));
    }
    let model = store.review(reference)?;
    drop(reading);
    let vcs = reviews::vcs(project)?;
    let drafts = drafts_of(project, reference);
    let me = me(project);
    let showing = atm_common::timings::phase("review page: the round shown");
    let working;
    let (trees, shown) = match &model {
        ReviewModel::Live(live) => {
            working = with_working_copy(project, &vcs, live)?;
            (PageRounds::working_copy(&working), 1)
        }
        ReviewModel::Code(code) => {
            let latest = code.rounds().last().map(|r| r.content.number.get());
            let latest = latest.ok_or_else(|| {
                Error::NotFound(format!("{} has no rounds", model.identity().reference))
            })?;
            (PageRounds::stored(code), round.unwrap_or(latest))
        }
    };
    let now = matches!(model, ReviewModel::Live(_));
    let viewing = atm_common::timings::phase("review page: the round's diff");
    let made = match &model {
        ReviewModel::Code(code) => project.runtime().review_views().view(
            ViewKey {
                folder: project.root().map(std::path::Path::to_path_buf),
                review: model.identity().id.0.clone(),
                rounds: code.rounds().len(),
                shown,
                against,
            },
            || view(&vcs, &trees, shown, against),
        )?,
        ReviewModel::Live(_) => view(&vcs, &trees, shown, against)?,
    };
    drop(viewing);
    let (lines, placed) = std::thread::scope(|scope| {
        let placing = scope.spawn(|| placed_with(&vcs, &trees, made, &drafts, &me));
        let owning = atm_common::timings::phase("review page: whose each line is");
        let lines = if now {
            None
        } else {
            super::review_lines(project, &vcs, trees.review(), (shown, against))
        };
        drop(owning);
        (lines, placing.join())
    });
    let (mut view, chains, shown_drafts) =
        placed.map_err(|_| Error::failed("placing the review's comments panicked"))?;
    view.now = now;
    drop(showing);
    if let Some(lines) = lines {
        for file in &mut view.files {
            file.review_lines = lines.get(&file.path).cloned();
        }
    }
    keep_first_patches(&mut view, FIRST_PATCH_BYTES);
    let served = reviews::served(project, &model);
    let branching = atm_common::timings::phase("review page: its branch");
    let branch = store.branch_of(&model.identity().id).ok().flatten();
    drop(branching);
    let _permitting = atm_common::timings::phase("review page: what the reader may do");
    let can = permissions(project, &served.header.reference, &me, &drafts)?;
    Ok(ReviewPage {
        version: Some(model.version()),
        needs_you: needs(model.data(), &me),
        listener: crate::review_listen::open_listener(project, model.data()),
        delivery: DecisionDelivery::of(project),
        review: served.header,
        summary: served.summary,
        branch,
        rounds: served.rounds,
        chains,
        drafts: shown_drafts,
        view,
        you: me,
        can,
    })
}
