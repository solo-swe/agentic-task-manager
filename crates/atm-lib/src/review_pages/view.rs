use serde::Serialize;

use super::patches::{FileChangeKind, fingerprint, line_counts};
use super::{
    Anchor, Draft, Error, FilePatch, Project, Result, file_patches, reviews, rounds, with_links,
};
use atm_common::review::{ChainId, Comment};
use atm_review::code_review::{
    self, Chain, ChainPlace, CodeReview, CommentKind, CommentState, Round as CodeRound,
};
use atm_review::rounds::RoundTrees;

use crate::reviews::{Actor, CommentId};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RoundSource {
    Stored,
    WorkingCopy,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BlameSpan {
    from: String,
    to: String,
    path: String,
}

pub(super) struct PageRounds<'a> {
    trees: RoundTrees<'a>,
    source: RoundSource,
    blames: std::sync::Mutex<
        std::collections::HashMap<BlameSpan, std::sync::Arc<Vec<atm_vcs::ReverseBlameLine>>>,
    >,
}

impl<'a> PageRounds<'a> {
    pub(super) fn stored(review: &'a CodeReview) -> Self {
        Self::of(review, RoundSource::Stored)
    }

    pub(super) fn working_copy(review: &'a CodeReview) -> Self {
        Self::of(review, RoundSource::WorkingCopy)
    }

    fn of(review: &'a CodeReview, source: RoundSource) -> Self {
        Self {
            trees: RoundTrees::new(review),
            source,
            blames: std::sync::Mutex::default(),
        }
    }

    fn blame_reverse(
        &self,
        repo: &dyn atm_vcs::VersionControl,
        (from, to): (&atm_vcs::Rev, &atm_vcs::Rev),
        path: &atm_common::ProjectPath,
    ) -> Result<std::sync::Arc<Vec<atm_vcs::ReverseBlameLine>>> {
        let key = BlameSpan {
            from: from.to_string(),
            to: to.to_string(),
            path: path.to_string(),
        };
        let lock = || {
            self.blames
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some(found) = lock().get(&key) {
            return Ok(found.clone());
        }
        let fates = std::sync::Arc::new(repo.blame_reverse(from, to, path)?);
        lock().insert(key, fates.clone());
        Ok(fates)
    }

    pub(super) fn review(&self) -> &'a CodeReview {
        self.trees.review()
    }

    fn round(&self, number: u32) -> Result<&'a CodeRound> {
        self.trees.round(number)
    }

    fn live(&self) -> bool {
        self.source == RoundSource::WorkingCopy
    }
}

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
    /// Its part of the patch; none until the page asks for it ([`super::review_files`]), for a file past the first
    /// ones a page holds.
    #[specta(type = Option<String>)]
    pub patch: Option<String>,
    /// The lines its patch adds.
    pub added: u32,
    /// The lines its patch removes.
    pub removed: u32,
    /// Its patch's fingerprint: what a reader's *viewed* mark is kept with, so it doesn't carry over to a file that
    /// changed.
    pub change: String,
    /// Where its left side is read from; none for a file added, or a files round's whole change.
    pub before: Option<String>,
    /// Where its right side is read from; none for a file deleted.
    pub after: Option<String>,
    /// The commit its right side's lines are annotated at (their tasks, reviews and comments): the round's own commit,
    /// or a moved submodule's commit for the submodule's files; none for a round that named no commit (the working
    /// tree, files) or a file deleted. `after` may be a tree, which has no history to annotate.
    pub annotated_at: Option<String>,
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

pub(super) fn view(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    shown: u32,
    against: Option<u32>,
) -> Result<ReviewView> {
    view_of(vcs, trees, (shown, against), &[])
}

fn unpatched(f: &atm_common::review::FileChange) -> FilePatch {
    FilePatch {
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
    }
}

pub(super) fn view_of(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    (shown, against): (u32, Option<u32>),
    paths: &[String],
) -> Result<ReviewView> {
    let round_commit = trees
        .round(shown)?
        .content
        .version
        .commit()
        .map(ToString::to_string);
    if against == Some(shown) {
        return Err(Error::Invalid(format!(
            "round {shown} against itself: name an earlier round"
        )));
    }
    let since = against.map_or(rounds::RoundStart::Base, rounds::RoundStart::Round);
    let diffing = atm_common::timings::phase("review page: the diff from git");
    let made = rounds::between_paths(vcs, &trees.trees, since, shown, paths)?;
    drop(diffing);
    let from_nothing = trees.review().baseline().history_point().is_none();
    let before = (!(against.is_none() && from_nothing)).then(|| made.before.to_string());
    let after = made.after.to_string();
    let patch = reviews::Patch(made.diff.patch);
    let listed = rounds::file_changes(made.diff.files);
    let repo = rounds::review_repository(vcs, trees.review()).unwrap_or_else(|_| vcs.clone());
    let patches = with_links(&repo, file_patches(&patch.0), before.as_ref(), &after);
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
    let entry = |file: &FilePatch, before: Option<&String>, after: &String, annotated: Option<&String>| {
        let (added, removed) = line_counts(&file.patch);
        let deleted = file.status == FileChangeKind::Deleted;
        ViewFile {
            path: file.path.clone(),
            old_path: file.old_path.clone(),
            status: file.status,
            binary: file.binary,
            submodule: submodule(file),
            added,
            removed,
            change: fingerprint(&file.patch),
            patch: Some(file.patch.clone()),
            before: if file.status == FileChangeKind::Added {
                None
            } else {
                before.cloned()
            },
            after: (!deleted).then(|| after.clone()),
            annotated_at: annotated.filter(|_| !deleted).cloned(),
            review_lines: None,
        }
    };
    let side = |file: &FilePatch| {
        let mut out = vec![entry(file, before.as_ref(), &after, round_commit.as_ref())];
        if let Some((Some(from), Some(to))) = &file.submodule
            && from != to
            && let Some(sub) = vcs.submodule_at(&file.path)
            && let (Ok(a), Ok(b)) = (atm_vcs::Rev::object_id(from), atm_vcs::Rev::object_id(to))
            && let Ok(diff) = sub.diff_range(&a, &b, &[])
        {
            out.extend(
                file_patches(&diff.patch)
                    .iter()
                    .map(|inner| entry(inner, Some(from), to, Some(to))),
            );
        }
        out
    };
    let files: Vec<ViewFile> = listed
        .iter()
        .flat_map(|f| {
            let found = patches.iter().find(|p| p.path == f.path).cloned();
            side(&found.unwrap_or_else(|| unpatched(f)))
        })
        .collect();
    Ok(ReviewView {
        round: shown,
        against,
        files,
        now: false,
    })
}

pub(super) const FIRST_PATCH_BYTES: usize = 64 * 1024;

pub(super) fn keep_first_patches(view: &mut ReviewView, budget: usize) {
    let mut order: Vec<usize> = (0..view.files.len()).collect();
    order.sort_by(|&a, &b| tree_order(&view.files[a], &view.files[b]));
    let mut kept = 0;
    for index in order {
        let file = &mut view.files[index];
        let own = file
            .review_lines
            .as_ref()
            .is_none_or(|lines| lines.in_review);
        let size = file.patch.as_ref().map_or(0, String::len);
        if own && (kept == 0 || kept + size <= budget) {
            kept += size.max(1);
        } else {
            file.patch = None;
        }
    }
}

fn tree_order(a: &ViewFile, b: &ViewFile) -> std::cmp::Ordering {
    let (da, db): (Vec<&str>, Vec<&str>) =
        (a.path.split('/').collect(), b.path.split('/').collect());
    for i in 0..da.len().min(db.len()) {
        let last_a = i == da.len() - 1 && a.submodule.is_none();
        let last_b = i == db.len() - 1 && b.submodule.is_none();
        if last_a != last_b {
            return last_a.cmp(&last_b);
        }
        if da[i] != db[i] {
            return da[i].cmp(db[i]);
        }
    }
    da.len().cmp(&db.len())
}

fn shown_chain(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    chain: &Chain,
    view: (u32, Option<u32>),
    me: &Actor,
) -> Option<ShownChain> {
    let live = trees.live();
    let served = atm_review::wire::chain(chain, live)?;
    Some(ShownChain {
        id: served.id,
        anchor: served.anchor,
        comments: served
            .comments
            .iter()
            .map(|c| ShownComment::of(c, me))
            .collect(),
        placement: placement(vcs, trees, &chain.place, view),
    })
}

pub(super) fn placement(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    place: &ChainPlace,
    (shown, against): (u32, Option<u32>),
) -> ViewPlacement {
    let since = against.map_or(rounds::RoundStart::Base, rounds::RoundStart::Round);
    let made_on = if trees.live() {
        shown
    } else {
        place.made_in.get()
    };
    let mut found = placed_in(vcs, trees, place, (shown, made_on));
    let in_round = found.placed.is_some() || found.drifted.is_some();
    found.in_view = rounds::in_view(since, shown, made_on) || (made_on <= shown && in_round);
    found
}

fn placed_in(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    place: &ChainPlace,
    (shown, made_on): (u32, u32),
) -> ViewPlacement {
    let at_shown = if shown >= made_on {
        by_origin(vcs, trees, place, shown)
    } else {
        None
    };
    if let Some(code_review::Placement::On { path, line }) = at_shown {
        return on_line(place, &path, line);
    }
    let at_made = if shown == made_on {
        at_shown.clone()
    } else if written_by_round(trees, place, made_on) {
        None
    } else {
        by_origin(vcs, trees, place, made_on)
    };
    let where_made = match at_made {
        Some(code_review::Placement::On { path, line }) => {
            place.lines().map(|at| code_review::ChainLines {
                path,
                lines: (line.0, line.0 + (at.lines.1 - at.lines.0)),
                quote: at.quote,
            })
        }
        Some(code_review::Placement::Outdated { by }) => {
            return removed_where_made(place, made_on, by.to_string());
        }
        Some(code_review::Placement::Lost) | None => place.lines(),
    };
    let lines = where_made.as_ref().map(|at| at.lines);
    let outdated_by = match at_shown {
        Some(code_review::Placement::Outdated { by }) => Some(by.to_string()),
        _ => None,
    };
    let (placed, drifted) = match rounds::place(vcs, &trees.trees, where_made, made_on, shown) {
        Ok(rounds::Placement::Whole) => (None, None),
        Ok(rounds::Placement::At(now)) => (
            Some(now),
            outdated_by.as_ref().map(|_| CommentOrigin {
                round: made_on,
                lines,
            }),
        ),
        Ok(rounds::Placement::Drifted {
            last,
            made_on,
            lines,
        }) => (
            last,
            Some(CommentOrigin {
                round: made_on,
                lines: Some(lines),
            }),
        ),
        Err(_) => (
            None,
            Some(CommentOrigin {
                round: made_on,
                lines,
            }),
        ),
    };
    ViewPlacement {
        in_view: false,
        placed,
        drifted,
        path: None,
        outdated_by,
    }
}

fn removed_where_made(place: &ChainPlace, made_on: u32, outdated_by: String) -> ViewPlacement {
    ViewPlacement {
        in_view: false,
        placed: None,
        drifted: Some(CommentOrigin {
            round: made_on,
            lines: place.lines().map(|at| at.lines),
        }),
        path: None,
        outdated_by: Some(outdated_by),
    }
}

fn written_by_round(trees: &PageRounds, place: &ChainPlace, round: u32) -> bool {
    let code_review::Anchor::Line(origin) = &place.anchor else {
        return false;
    };
    trees
        .round(round)
        .ok()
        .and_then(|r| r.content.version.commit())
        .is_some_and(|commit| *commit == code_review::CommitId::new(origin.commit.clone()))
}

fn by_origin(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    place: &ChainPlace,
    round: u32,
) -> Option<code_review::Placement> {
    let code_review::Anchor::Line(origin) = &place.anchor else {
        return None;
    };
    if origin.line.0 == 0 {
        return None;
    }
    let head = trees.round(round).ok()?.content.version.commit()?.clone();
    let repo = rounds::review_repository(vcs, trees.review()).ok()?;
    code_review::place_with(origin, &head, &*repo, |from, to| {
        trees.blame_reverse(&*repo, (from, to), &origin.path)
    })
    .ok()
}

fn on_line(
    place: &ChainPlace,
    path: &atm_common::ProjectPath,
    line: atm_vcs::LineNumber,
) -> ViewPlacement {
    let span = place.lines().map_or(0, |at| at.lines.1 - at.lines.0);
    let moved = place.anchor.path() != Some(path);
    ViewPlacement {
        in_view: false,
        placed: Some((line.0, line.0 + span)),
        drifted: None,
        path: moved.then(|| path.to_string()),
        outdated_by: None,
    }
}

pub(super) fn shown_with(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    (shown, against): (u32, Option<u32>),
    drafts: &[Draft],
    me: &Actor,
) -> Result<(ReviewView, Vec<ShownChain>, Vec<ShownDraft>)> {
    let made = view(vcs, trees, shown, against)?;
    Ok(placed_with(vcs, trees, made, drafts, me))
}

/// The views of stored review rounds a long-running atm has made (ATM-1403): a stored round's commits never change,
/// so its view is made once and served again, its patches and all.
#[derive(Debug, Default)]
pub struct ReviewViews(std::sync::Mutex<Vec<(ViewKey, std::sync::Arc<ReviewView>)>>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ViewKey {
    pub(super) folder: Option<std::path::PathBuf>,
    pub(super) review: String,
    pub(super) rounds: usize,
    pub(super) shown: u32,
    pub(super) against: Option<u32>,
}

const KEPT_VIEWS: usize = 4;

impl ReviewViews {
    pub(super) fn view(
        &self,
        key: ViewKey,
        make: impl FnOnce() -> Result<ReviewView>,
    ) -> Result<ReviewView> {
        let kept = |views: &mut Vec<(ViewKey, std::sync::Arc<ReviewView>)>| {
            let at = views.iter().position(|(k, _)| *k == key)?;
            let found = views.remove(at);
            let view = found.1.clone();
            views.push(found);
            Some(view)
        };
        if let Some(view) = kept(&mut self.lock()) {
            return Ok((*view).clone());
        }
        let fresh = make()?;
        let mut views = self.lock();
        views.push((key, std::sync::Arc::new(fresh.clone())));
        let over = views.len().saturating_sub(KEPT_VIEWS);
        views.drain(..over);
        Ok(fresh)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<(ViewKey, std::sync::Arc<ReviewView>)>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub(super) fn placed_with(
    vcs: &atm_vcs::Vcs,
    trees: &PageRounds,
    view: ReviewView,
    drafts: &[Draft],
    me: &Actor,
) -> (ReviewView, Vec<ShownChain>, Vec<ShownDraft>) {
    let (shown, against) = (view.round, view.against);
    let placing = atm_common::timings::phase("review page: each chain placed");
    let all = trees.review().chains();
    let threads = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    let chains = std::thread::scope(|scope| {
        let placing: Vec<_> = all
            .chunks(all.len().div_ceil(threads).max(1))
            .map(|some| {
                scope.spawn(move || {
                    some.iter()
                        .filter_map(|c| shown_chain(vcs, trees, c, (shown, against), me))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        placing
            .into_iter()
            .flat_map(|part| part.join().unwrap_or_default())
            .collect()
    });
    drop(placing);
    let drafts = drafts
        .iter()
        .map(|d| ShownDraft {
            draft: d.clone(),
            placement: all
                .iter()
                .find(|c| {
                    c.first.content.id == d.id && c.first.content.state == CommentState::Draft
                })
                .map(|c| placement(vcs, trees, &c.place, (shown, against))),
        })
        .collect();
    (view, chains, drafts)
}

pub(super) fn drafts_of(project: &Project, reference: &reviews::ReviewRef) -> Vec<Draft> {
    crate::review_drafts::list_drafts(project, reference).unwrap_or_default()
}
