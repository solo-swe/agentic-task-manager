//! One view of a review: a round's files, or what changed since an earlier round, each chain placed in it.

use serde::Serialize;

use super::patches::FileChangeKind;
use super::{
    Anchor, Chain, Draft, Error, FilePatch, Place, Project, Result, Review, Round, RoundDiffs,
    RoundKind, file_patches, reviews, rounds, with_links,
};
use atm_common::review::{ChainId, Comment};
use atm_review::code_review::{self, CommentKind, CommitId};

use crate::reviews::{Actor, CommentId};

/// A submodule a view's change moved: the commits it was at and is at (none where it was added or removed), and its
/// repository's web address, when it has one, for links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct SubmoduleMove {
    pub from: Option<String>,
    pub to: Option<String>,
    pub repository: Option<String>,
}

/// A file a view changes, with its patch and the objects (a commit, or a tree) its two sides are read from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ViewFile {
    pub path: String,
    pub old_path: String,
    pub status: FileChangeKind,
    /// Binary: listed, no lines.
    pub binary: bool,
    pub submodule: Option<SubmoduleMove>,
    pub patch: String,
    /// Where its left side is read from; none for a file added, or a files round's whole change.
    pub before: Option<String>,
    /// Where its right side is read from; none for a file deleted.
    pub after: Option<String>,
    /// Its lines the review's tasks wrote (ATM-1129); none when that isn't known, so all of it is the review's.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = super::ReviewLines)]
    pub review_lines: Option<super::ReviewLines>,
}

/// One view of a review: round `round`'s whole change, or what changed since round `against`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewView {
    pub round: u32,
    pub against: Option<u32>,
    /// Every file the view changes, in the order git lists them, a moved submodule's own files after it.
    pub files: Vec<ViewFile>,
    /// Whether it is a live review's working copy now (§3.5, ATM-576).
    pub now: bool,
}

/// The round and lines a comment was made on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub struct CommentOrigin {
    pub round: u32,
    pub lines: Option<(u32, u32)>,
}

/// Where a comment shows in a view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ViewPlacement {
    /// Its lines in the round shown; none for the review's or a whole file's, or one drifted that can't be placed.
    pub placed: Option<(u32, u32)>,
    /// Where it was made, when its text is gone from the round shown (or that round can't be had here).
    pub drifted: Option<CommentOrigin>,
    /// Whether the view holds the increment of the round it was made on (ATM-725): one on another round is listed as
    /// such, not placed.
    pub in_view: bool,
    /// The file its line is in in the round shown, when a rename since moved it from its anchor's (ATM-1130).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub path: Option<String>,
    /// The commit that changed or deleted its line, when that is why it is drifted (ATM-1130: outdated); a drifted
    /// one without it is lost (its commit gone from the round's history, a rewrite) or placed by its text.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = String)]
    pub outdated_by: Option<String>,
}

/// A comment as the page shows it, and whether the reader may change its text (ATM-723).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ShownComment {
    pub id: CommentId,
    pub author: Actor,
    pub at: atm_common::Instant,
    pub body: String,
    pub resolved: Option<bool>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub poke: bool,
    pub replies: Vec<ShownComment>,
    /// The review's own rule ([`atm_review::rules::may_edit`]), so the page shows Edit only where an edit is taken.
    pub editable: bool,
}

impl ShownComment {
    /// `comment` and its replies, each saying whether `me` may change its text.
    pub(super) fn of(comment: &Comment, me: &Actor) -> Self {
        Self {
            id: comment.id.clone(),
            author: comment.author.clone(),
            at: comment.at,
            body: comment.body.clone(),
            resolved: comment.resolved,
            poke: comment.poke,
            replies: comment
                .replies
                .iter()
                .map(|reply| Self::of(reply, me))
                .collect(),
            editable: atm_review::rules::may_edit(
                &comment.id,
                &comment.author,
                if comment.poke {
                    CommentKind::Poke
                } else {
                    CommentKind::Remark
                },
                me,
            )
            .is_ok(),
        }
    }
}

/// A chain as the page shows it: placed in the view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ShownChain {
    pub id: ChainId,
    pub anchor: Anchor,
    pub comments: Vec<ShownComment>,
    #[serde(flatten)]
    pub placement: ViewPlacement,
}

/// One of the reader's drafts as the page shows it (ATM-612): a comment placed as a chain on its anchor would be, a
/// reply as it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ShownDraft {
    #[serde(flatten)]
    pub draft: Draft,
    #[serde(flatten)]
    pub placement: Option<ViewPlacement>,
}

pub(super) fn round_of(review: &Review, number: u32) -> Result<&Round> {
    review
        .rounds
        .iter()
        .find(|r| r.number == number)
        .ok_or_else(|| {
            Error::NotFound(format!("{} has no round {number}", review.header.reference))
        })
}

/// The files of one view (ATM-725, [`rounds::between`]): the whole change of round `shown`, from the review's base,
/// or what changed since round `against`, the increments between them added up; each file with its patch and the
/// objects (a commit, or a tree) its two sides are read from.
pub(super) fn view<S: RoundDiffs + ?Sized>(
    vcs: &atm_vcs::Vcs,
    store: &S,
    review: &Review,
    shown: u32,
    against: Option<u32>,
) -> Result<ReviewView> {
    let round = round_of(review, shown)?;
    if against == Some(shown) {
        return Err(Error::Invalid(format!(
            "round {shown} against itself: name an earlier round"
        )));
    }
    let since = against.map_or(rounds::RoundStart::Base, rounds::RoundStart::Round);
    let made = rounds::between(vcs, store, review, since, shown)?;
    // A files round's whole change starts from nothing: its files' left sides aren't read
    let first_is_files = review
        .rounds
        .iter()
        .min_by_key(|r| r.number)
        .is_some_and(|r| r.kind == RoundKind::Files);
    let before = (!(against.is_none() && first_is_files)).then(|| made.before.to_string());
    let after = made.after.to_string();
    let patch = reviews::Patch(made.diff.patch);
    let listed = rounds::file_changes(made.diff.files);
    let repo = rounds::repository(vcs, round).unwrap_or_else(|_| vcs.clone());
    let patches = with_links(&repo, file_patches(&patch.0), before.as_ref(), &after);
    // A moved submodule's entry: its two commits and its repository's web address, when it has one, for links
    let submodule = |file: &FilePatch| {
        file.submodule.as_ref().map(|(from, to)| {
            let repository = vcs
                .submodule_at(&file.path)
                .and_then(|sub| sub.remote_url())
                .and_then(|url| atm_common::repository::repository_url(&url));
            SubmoduleMove {
                from: from.clone(),
                to: to.clone(),
                repository,
            }
        })
    };
    let entry = |file: &FilePatch, before: Option<&String>, after: &String| ViewFile {
        path: file.path.clone(),
        old_path: file.old_path.clone(),
        status: file.status,
        binary: file.binary,
        submodule: submodule(file),
        patch: file.patch.clone(),
        before: if file.status == FileChangeKind::Added {
            None
        } else {
            before.cloned()
        },
        after: if file.status == FileChangeKind::Deleted {
            None
        } else {
            Some(after.clone())
        },
        review_lines: None,
    };
    // A submodule moved from one commit to another: its entry, then the files its own repository changed between
    // them, named as the project has them, their sides the submodule's commits (ATM-599, Hakan on CR-4); none when it
    // isn't checked out here, or a commit is gone from it
    let side = |file: &FilePatch| {
        let mut out = vec![entry(file, before.as_ref(), &after)];
        if let Some((Some(from), Some(to))) = &file.submodule
            && from != to
            && let Some(sub) = vcs.submodule_at(&file.path)
            && let (Ok(a), Ok(b)) = (atm_vcs::Rev::object_id(from), atm_vcs::Rev::object_id(to))
            && let Ok(diff) = sub.diff_range(&a, &b, &[])
        {
            out.extend(
                file_patches(&diff.patch)
                    .iter()
                    .map(|inner| entry(inner, Some(from), to)),
            );
        }
        out
    };
    // Every file the view changes (a binary one has no patch), in the order git lists them
    let files: Vec<ViewFile> = listed
        .iter()
        .flat_map(|f| {
            let found = patches.iter().find(|p| p.path == f.path).cloned();
            side(&found.unwrap_or_else(|| FilePatch {
                path: f.path.clone(),
                old_path: match &f.status {
                    reviews::FileStatus::Renamed { from } => from.clone(),
                    _ => f.path.clone(),
                },
                status: match &f.status {
                    reviews::FileStatus::Added => FileChangeKind::Added,
                    reviews::FileStatus::Deleted => FileChangeKind::Deleted,
                    reviews::FileStatus::Renamed { .. } => FileChangeKind::Renamed,
                    reviews::FileStatus::Modified => FileChangeKind::Modified,
                },
                binary: f.binary,
                submodule: None,
                patch: String::new(),
            }))
        })
        .collect();
    Ok(ReviewView {
        round: shown,
        against,
        files,
        now: false,
    })
}

/// `chain` placed in the view of round `shown` (since `against`), each comment saying whether `me` may edit it.
fn shown_chain<S: RoundDiffs + ?Sized>(
    vcs: &atm_vcs::Vcs,
    store: &S,
    review: &Review,
    chain: &Chain,
    view: (u32, Option<u32>),
    me: &Actor,
) -> ShownChain {
    ShownChain {
        id: chain.id.clone(),
        anchor: chain.anchor.clone(),
        comments: chain
            .comments
            .iter()
            .map(|c| ShownComment::of(c, me))
            .collect(),
        placement: placement(vcs, store, review, &chain.anchor, view),
    }
}

/// Where `anchor` shows in the view of round `shown` (since `against`), [`rounds::place`] and [`rounds::in_view`].
pub(super) fn placement<S: RoundDiffs + ?Sized>(
    vcs: &atm_vcs::Vcs,
    store: &S,
    review: &Review,
    anchor: &Anchor,
    (shown, against): (u32, Option<u32>),
) -> ViewPlacement {
    let since = against.map_or(rounds::RoundStart::Base, rounds::RoundStart::Round);
    // Every chain of a review with rounds was made on one (atm-review's rules); one written by hand as a live review's
    // is read as made on the round shown
    let made_on = anchor.round.unwrap_or(shown);
    let anchor = &Anchor {
        round: Some(made_on),
        ..anchor.clone()
    };
    let in_view = rounds::in_view(since, shown, made_on);
    if let Some(found) = by_origin(vcs, review, anchor, (shown, made_on)) {
        return of_origin(anchor, made_on, found, in_view);
    }
    let (placed, drifted) = match rounds::place(vcs, store, review, anchor, shown) {
        Ok(rounds::Placement::Whole) => (None, None),
        Ok(rounds::Placement::At(lines)) => (Some(lines), None),
        Ok(rounds::Placement::Drifted {
            last,
            made_on,
            lines,
        }) => (
            Some(last),
            Some(CommentOrigin {
                round: made_on,
                lines: Some(lines),
            }),
        ),
        // The round it was made on can't be had here (its base is gone from this clone): where it was made
        Err(_) => (
            None,
            Some(CommentOrigin {
                round: made_on,
                lines: anchor.lines,
            }),
        ),
    };
    ViewPlacement {
        placed,
        drifted,
        in_view,
        path: None,
        outdated_by: None,
    }
}

/// Where a comment with a blame origin is in round `shown` (ATM-1130, [`code_review::place`]): its line followed from
/// the commit that last changed it to the round's end commit. None to place it as before, by its round, lines and
/// quote: no origin (an older comment), one on a round's old side, a round shown before the one it was made on or not
/// ending at a commit (a live review's working copy), or version control failing.
fn by_origin(
    vcs: &atm_vcs::Vcs,
    review: &Review,
    anchor: &Anchor,
    (shown, made_on): (u32, u32),
) -> Option<code_review::Placement> {
    let origin = anchor.origin.as_ref()?;
    if anchor.side != reviews::Side::New || shown < made_on {
        return None;
    }
    let round = round_of(review, shown).ok()?;
    let head = CommitId::new(atm_common::ObjectId::parse(round.kind.end_commit()?).ok()?);
    let repo = rounds::repository(vcs, round).ok()?;
    let line = atm_vcs::LineOrigin {
        commit: origin.commit.clone(),
        path: origin.path.clone(),
        line: atm_vcs::LineNumber(origin.line.get()),
    };
    code_review::place(&line, &head, &*repo).ok()
}

/// [`by_origin`]'s placement in the view: on its line (its span kept), or drifted to where it was made, naming the
/// commit that changed its line when that is why.
fn of_origin(
    anchor: &Anchor,
    made_on: u32,
    found: code_review::Placement,
    in_view: bool,
) -> ViewPlacement {
    let made = Some(CommentOrigin {
        round: made_on,
        lines: anchor.lines,
    });
    let (placed, drifted, path, outdated_by) = match found {
        code_review::Placement::On { path, line } => {
            let span = anchor.lines.map_or(0, |(first, last)| last - first);
            let moved = anchor.path.as_deref() != Some(path.as_str());
            (
                Some((line.0, line.0 + span)),
                None,
                moved.then(|| path.to_string()),
                None,
            )
        }
        code_review::Placement::Outdated { by } => (None, made, None, Some(by.to_string())),
        code_review::Placement::Lost => (None, made, None, None),
    };
    ViewPlacement {
        placed,
        drifted,
        in_view,
        path,
        outdated_by,
    }
}

/// A view, its chains placed in it (each comment saying whether `me` may edit it), and the user's drafts (ATM-612): a
/// draft comment placed as a chain on its anchor is (one on what is there now, on the round shown, the newest).
pub(super) fn shown_with<S: RoundDiffs + ?Sized>(
    vcs: &atm_vcs::Vcs,
    diffs: &S,
    review: &Review,
    (shown, against): (u32, Option<u32>),
    drafts: &[Draft],
    me: &Actor,
) -> Result<(ReviewView, Vec<ShownChain>, Vec<ShownDraft>)> {
    // Each round's tree rebuilt once for the view and every chain and draft placed in it (ATM-1134)
    let diffs = &rounds::RoundTrees::new(diffs);
    let viewing = atm_common::timings::phase("review page: the round's diff");
    let view = view(vcs, diffs, review, shown, against)?;
    drop(viewing);
    let placing = atm_common::timings::phase("review page: each chain placed");
    let chains = review
        .chains
        .iter()
        .map(|c| shown_chain(vcs, diffs, review, c, (shown, against), me))
        .collect();
    drop(placing);
    let newest = review.rounds.last().map_or(shown, |r| r.number);
    let drafts = drafts
        .iter()
        .map(|d| ShownDraft {
            draft: d.clone(),
            placement: match &d.place {
                Place::Comment {
                    path,
                    lines,
                    side,
                    quote,
                    round,
                } => {
                    let anchor = Anchor {
                        round: Some(round.unwrap_or(newest)),
                        path: path.clone(),
                        side: *side,
                        lines: *lines,
                        quote: quote.clone(),
                        origin: None,
                    };
                    Some(placement(vcs, diffs, review, &anchor, (shown, against)))
                }
                Place::Reply { .. } => None,
            },
        })
        .collect();
    Ok((view, chains, drafts))
}

/// The user's drafts on `review` (ATM-612); none for an agent, or when they can't be read (the page shows the review
/// as it is either way).
pub(super) fn drafts_of(project: &Project, review: &Review) -> Vec<Draft> {
    crate::review_drafts::list_drafts(project, &review.header.reference).unwrap_or_default()
}
