//! A review in ADR-018's model as the shapes atm serves it (CR-520): the REST routes, the app's commands and the CLI's
//! JSON keep the shapes they had (atm-common's `review` types), each made from the model here and nowhere else.
//!
//! - A round is a commit round, or for a round that stored its change, the working copy's against its base, or files
//!   reviewed whole; a stored change's files are read from its patch (a commit round's are derived, never listed).
//! - A chain has its one first comment, with its replies under it; a draft is its author's alone, never shown here.
//! - An anchor is its round and the path and lines it is on: a line by its blame origin, the lines its snippet has.

use atm_common::review::{
    Anchor as WireAnchor, BlameOrigin, Chain as WireChain, Comment as WireComment, FileChange,
    FileStatus, Review, ReviewHeader, Round as WireRound, RoundKind, Side,
};

use crate::code_review::{
    Anchor, Chain, CodeVersion, Comment, CommentKind, CommentState, DiffCodeVersion, ReviewModel,
    Round,
};
use crate::rounds::COMMIT_ROUND_FORMAT;

/// `model` as atm serves it, under the reference its store gives it (`CR-8.1` where two reviews share a number).
#[must_use]
pub fn review(model: &ReviewModel) -> Review {
    let rounds = match model {
        ReviewModel::Code(code) => code
            .rounds()
            .iter()
            .map(|r| round(r, code.submodule.as_ref().map(ToString::to_string)))
            .collect(),
        ReviewModel::Live(_) => Vec::new(),
    };
    let live = matches!(model, ReviewModel::Live(_));
    Review {
        header: header(model),
        summary: model.data().summary.as_str().to_owned(),
        chains: model
            .chains()
            .iter()
            .filter_map(|c| chain(c, live))
            .collect(),
        rounds,
    }
}

/// What `model` says about itself, as atm serves it in a list of reviews.
#[must_use]
pub fn header(model: &ReviewModel) -> ReviewHeader {
    let identity = model.identity();
    let data = model.data();
    let (covers, baseline) = match model {
        ReviewModel::Code(code) => (
            code.covers.clone(),
            code.baseline().commit().map(|c| c.object().clone()),
        ),
        ReviewModel::Live(live) => (Vec::new(), Some(live.baseline.object().clone())),
    };
    ReviewHeader {
        id: identity.id.clone(),
        reference: identity.reference.clone(),
        number: identity.number,
        title: data.title.as_str().to_owned(),
        status: data.status,
        tasks: covers,
        author: data.author.clone(),
        worker: data.worker.clone(),
        reviewers: data.reviewers.clone(),
        baseline,
        created: data.created,
        updated: data.updated,
    }
}

/// A round as served: its kind from its version, a stored change's files from its patch.
#[must_use]
pub fn round(kept: &Round, submodule: Option<String>) -> WireRound {
    let round = &kept.content;
    let version: &dyn CodeVersion = &*round.version;
    let (kind, files) = match version.as_any().downcast_ref::<DiffCodeVersion>() {
        Some(diff) => (
            match &diff.base {
                Some(base) => RoundKind::Working {
                    base: base.to_string(),
                },
                None => RoundKind::Files,
            },
            files_of(&diff.patch.0),
        ),
        None => (
            RoundKind::Commit {
                commit: version
                    .commit()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                version: COMMIT_ROUND_FORMAT,
            },
            Vec::new(),
        ),
    };
    WireRound {
        number: round.number.get(),
        kind,
        submodule,
        files,
        by: round.by.clone(),
        at: kept.at,
        note: Some(round.note.as_str().to_owned()).filter(|n| !n.is_empty()),
    }
}

/// The files a patch changes, in its order: each `diff --git` section's, added, deleted, renamed or modified, binary
/// where git listed it without its bytes (`Binary files … differ`); one whose bytes it carries (`GIT binary patch`, a
/// converted round's) is rebuilt from it like any other.
#[must_use]
pub fn files_of(patch: &str) -> Vec<FileChange> {
    let mut files: Vec<FileChange> = Vec::new();
    for line in patch.lines() {
        if let Some(names) = line.strip_prefix("diff --git ") {
            // `a/<path> b/<path>`: the new path, until a line below names it exactly
            let new_path = names
                .split_once(" b/")
                .map_or(names, |(_, new)| new)
                .to_owned();
            files.push(FileChange {
                path: new_path,
                status: FileStatus::Modified,
                binary: false,
            });
            continue;
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        if line.starts_with("new file mode") {
            file.status = FileStatus::Added;
        } else if line.starts_with("deleted file mode") {
            file.status = FileStatus::Deleted;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            file.status = FileStatus::Renamed {
                from: from.to_owned(),
            };
        } else if let Some(to) = line.strip_prefix("rename to ") {
            to.clone_into(&mut file.path);
        } else if let Some(named) = line.strip_prefix("+++ b/") {
            named.clone_into(&mut file.path);
        } else if line.starts_with("Binary files ") {
            file.binary = true;
        }
    }
    files
}

fn comment(kept: &Comment, top: Option<bool>) -> WireComment {
    let comment = &kept.content;
    let poke = comment.kind == CommentKind::Poke;
    WireComment {
        id: comment.id.clone(),
        author: comment.author.clone(),
        at: kept.at,
        body: comment.body.as_str().to_owned(),
        // A first comment's box (a poke has none), a reply none
        resolved: top.filter(|_| !poke),
        poke,
        replies: Vec::new(),
    }
}

/// A chain as served; none for one begun by a draft (its author's alone).
fn chain(chain: &Chain, live: bool) -> Option<WireChain> {
    if chain.first.content.state == CommentState::Draft {
        return None;
    }
    let mut first = comment(&chain.first, Some(chain.resolution.is_some()));
    first.replies = chain
        .replies
        .iter()
        .filter(|r| r.content.state == CommentState::Published)
        .map(|r| comment(r, None))
        .collect();
    Some(WireChain {
        id: chain.id.clone(),
        anchor: anchor(chain, live),
        comments: vec![first],
    })
}

/// A chain's anchor as served: the round it was made in (none in a live review), and where it points.
#[must_use]
pub fn anchor(chain: &Chain, live: bool) -> WireAnchor {
    let round = (!live).then(|| chain.place.made_in.get());
    let snippet = chain.place.snippet.as_ref().map(|s| s.text().to_owned());
    let spans = |first: u32| {
        let count = snippet.as_deref().map_or(1, |s| s.lines().count().max(1));
        (first, first + u32::try_from(count - 1).unwrap_or(0))
    };
    let on = WireAnchor {
        round,
        side: Side::New,
        ..WireAnchor::default()
    };
    match &chain.place.anchor {
        Anchor::Line(origin) => WireAnchor {
            path: Some(origin.path.to_string()),
            lines: Some(spans(origin.line.0)),
            quote: snippet.clone(),
            origin: std::num::NonZeroU32::new(origin.line.0).map(|line| BlameOrigin {
                commit: origin.commit.clone(),
                path: origin.path.clone(),
                line,
            }),
            ..on
        },
        Anchor::Live(position) => WireAnchor {
            path: Some(position.path.to_string()),
            lines: Some(spans(position.line.0)),
            quote: snippet
                .clone()
                .or_else(|| Some(position.content.clone()).filter(|c| !c.is_empty())),
            ..on
        },
        Anchor::File(file) => WireAnchor {
            path: Some(file.path.to_string()),
            ..on
        },
        Anchor::Review => on,
    }
}

#[cfg(test)]
mod tests;
