//! A review record's changes, in memory: a review opened from each kind of first round, a live one, rounds added and
//! refused, a comment's anchor as the page placed it taken onto the model's for each case, the IDs comments and chains
//! are given, replies, edits, resolutions and blame origins, and what each refuses.

use std::num::NonZeroU32;

use atm_common::review::{
    Anchor as PlacedAnchor, BlameOrigin, ChainId, CommentId, NewLiveReview, NewReview, NewRound,
    Patch, ReviewId, RoundKind, Side, Status,
};
use atm_common::{Actor, Error, Instant, ObjectId, ProjectPath, TaskHandle};
use atm_vcs::{LineNumber, LineOrigin};

use super::ordinal;
use crate::code_review::ReviewModel;
use crate::code_review::{
    Anchor, CodeReview, CommentKind, CommitId, FileVersion, LivePosition, Markdown, Resolution,
    RoundNumber, Snippet,
};
use crate::folder::format::ReviewRecord;

const PATCH: &str = "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1 +1 @@\n-a\n+b\n";

fn sha(c: &str) -> String {
    c.repeat(40)
}

fn object(c: &str) -> ObjectId {
    ObjectId::parse(&sha(c)).unwrap()
}

fn commit(c: &str) -> CommitId {
    CommitId::new(object(c))
}

fn at() -> Instant {
    Instant::parse("2026-12-01T10:00:00Z").unwrap()
}

fn later() -> Instant {
    Instant::parse("2026-12-02T10:00:00Z").unwrap()
}

fn hakan() -> Actor {
    Actor::from("Hakan Serce")
}

fn agent() -> Actor {
    Actor::from("claude:a")
}

fn round(kind: RoundKind) -> NewRound {
    NewRound {
        kind,
        submodule: None,
        files: Vec::new(),
        patch: Patch(PATCH.into()),
        by: agent(),
        note: Some("What changed.".into()),
    }
}

fn commit_round(c: &str) -> RoundKind {
    RoundKind::Commit {
        commit: sha(c),
        version: NonZeroU32::MIN,
    }
}

fn new_review(kind: RoundKind, baseline: Option<&str>) -> NewReview {
    NewReview {
        title: "The change".into(),
        summary: "What it does.".into(),
        tasks: vec![TaskHandle::parse("T-1").unwrap()],
        author: Some(agent()),
        reviewers: vec![hakan()],
        baseline: baseline.map(object),
        status: Status::Waiting,
        first: round(kind),
    }
}

fn opened(kind: RoundKind, baseline: Option<&str>) -> ReviewRecord {
    ReviewRecord::opened(&new_review(kind, baseline), ReviewId("r1".into()), 7, at()).unwrap()
}

/// CR-7, the agent's review of commit `b` from `a`
fn of_commit() -> ReviewRecord {
    opened(commit_round("b"), Some("a"))
}

fn live() -> ReviewRecord {
    ReviewRecord::opened_live(
        &NewLiveReview {
            title: "As it is".into(),
            author: Some(agent()),
            reviewers: Vec::new(),
            baseline: object("a"),
        },
        ReviewId("r2".into()),
        8,
        at(),
    )
}

fn code(record: &ReviewRecord) -> &CodeReview {
    match &record.review {
        ReviewModel::Code(code) => code,
        ReviewModel::Live(_) => panic!("a live review"),
    }
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

/// The page's anchor on `file` in round `round`, its `side`, on `lines` quoting `quote`
fn placed(
    round: Option<u32>,
    file: Option<&str>,
    side: Side,
    lines: Option<(u32, u32)>,
    quote: Option<&str>,
) -> PlacedAnchor {
    PlacedAnchor {
        round,
        path: file.map(String::from),
        side,
        lines,
        quote: quote.map(String::from),
        origin: None,
    }
}

fn on_review() -> PlacedAnchor {
    placed(None, None, Side::New, None, None)
}

fn remark(record: &mut ReviewRecord, anchor: &PlacedAnchor, body: &str) -> CommentId {
    record
        .add_chain(anchor, CommentKind::Remark, body, (&hakan(), at()))
        .unwrap()
}

#[test]
fn a_review_opens_with_its_data_tasks_and_first_round() {
    let record = of_commit();
    let identity = record.review.identity();
    assert_eq!(
        (
            identity.id.0.as_str(),
            identity.number,
            identity.reference.0.as_str()
        ),
        ("r1", 7, "CR-7")
    );
    assert_eq!(record.unread.len(), 0);
    let data = record.data();
    assert_eq!(data.title.as_str(), "The change");
    assert_eq!(data.summary.as_str(), "What it does.");
    assert_eq!(data.status, Status::Waiting);
    assert_eq!(data.author, Some(agent()));
    assert_eq!(data.worker, None);
    assert_eq!(data.reviewers, [hakan()]);
    assert_eq!((data.created, data.updated), (at(), at()));
    let code = code(&record);
    assert_eq!(code.reference().to_string(), "CR-7");
    assert_eq!(code.covers, [TaskHandle::parse("T-1").unwrap()]);
    assert_eq!(code.submodule, None);
    let first = &code.rounds()[0];
    assert_eq!(code.rounds().len(), 1);
    assert_eq!(first.number, RoundNumber::FIRST);
    assert_eq!(first.note.as_str(), "What changed.");
    assert_eq!((&first.by, first.at), (&agent(), at()));
    assert_eq!(record.chains().len(), 0);
}

/// Each kind of first round is a version of the code, and the review starts where it names, else where the round
/// does: a commit or a range is its commit, the working tree or picked commits the change on their base, files the
/// change on no files
#[test]
fn each_kind_of_first_round_is_a_version_and_the_review_starts_where_it_does() {
    let range = RoundKind::Range {
        base: sha("a"),
        head: sha("b"),
    };
    let picked = RoundKind::Commits {
        base: sha("a"),
        head: sha("b"),
        commits: vec![sha("b")],
    };
    // (round, baseline named, the review's start, the round's commit, where it is in history, a change stored)
    for (kind, named, start, at_commit, point, stored) in [
        (
            commit_round("b"),
            Some("a"),
            Some("a"),
            Some("b"),
            Some("b"),
            false,
        ),
        (range.clone(), None, Some("a"), Some("b"), Some("b"), false),
        (range, Some("c"), Some("c"), Some("b"), Some("b"), false),
        (
            RoundKind::Working { base: sha("a") },
            None,
            Some("a"),
            None,
            Some("a"),
            true,
        ),
        (picked, None, Some("a"), None, Some("a"), true),
        (RoundKind::Files, None, None, None, None, true),
    ] {
        let label = format!("{kind:?} from {named:?}");
        let record = opened(kind, named);
        let code = code(&record);
        assert_eq!(
            code.baseline().commit().cloned(),
            start.map(commit),
            "{label}"
        );
        let version = &code.rounds()[0].version;
        assert_eq!(version.commit().cloned(), at_commit.map(commit), "{label}");
        assert_eq!(
            version.history_point().cloned(),
            point.map(commit),
            "{label}"
        );
        assert_eq!(
            stored_change(&record, 1),
            stored.then(|| Patch(PATCH.into())),
            "{label}"
        );
    }
}

#[test]
fn a_review_that_cant_start_is_refused() {
    let id = || ReviewId("r".into());
    // A commit with no baseline to start from
    let error =
        ReviewRecord::opened(&new_review(commit_round("b"), None), id(), 1, at()).unwrap_err();
    assert!(matches!(error, Error::Invalid(_)), "{error:?}");
    // A commit that isn't a full ID, as the round or as the base
    for kind in [
        RoundKind::Commit {
            commit: "b".into(),
            version: NonZeroU32::MIN,
        },
        RoundKind::Working {
            base: "HEAD".into(),
        },
    ] {
        let error = ReviewRecord::opened(&new_review(kind, Some("a")), id(), 1, at()).unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{error:?}");
    }
    // A submodule's path that isn't one
    let mut new = new_review(commit_round("b"), Some("a"));
    new.first.submodule = Some("../out".into());
    assert!(ReviewRecord::opened(&new, id(), 1, at()).is_err());
}

#[test]
fn a_rounds_after_the_first_are_numbered_on_in_the_reviews_repository() {
    let mut record = of_commit();
    assert_eq!(record.add_round(&round(commit_round("c")), later()), Ok(2));
    let second = &code(&record).rounds()[1];
    assert_eq!(second.version.commit(), Some(&commit("c")));
    assert_eq!(second.at, later());
    // A round with no note has an empty one
    let mut quiet = round(commit_round("d"));
    quiet.note = None;
    assert_eq!(record.add_round(&quiet, later()), Ok(3));
    assert_eq!(code(&record).rounds()[2].note.as_str(), "");
    // Another repository's round, or a commit that isn't one: refused, the rounds as they were
    let mut elsewhere = round(commit_round("e"));
    elsewhere.submodule = Some("lib".into());
    assert!(matches!(
        record.add_round(&elsewhere, later()),
        Err(Error::Refused(_))
    ));
    let bad = round(RoundKind::Commit {
        commit: "e".into(),
        version: NonZeroU32::MIN,
    });
    assert!(matches!(
        record.add_round(&bad, later()),
        Err(Error::Invalid(_))
    ));
    assert_eq!(code(&record).rounds().len(), 3);
    // A submodule's review takes its rounds in that submodule
    let mut new = new_review(commit_round("b"), Some("a"));
    new.first.submodule = Some("lib".into());
    let mut sub = ReviewRecord::opened(&new, ReviewId("r".into()), 1, at()).unwrap();
    assert_eq!(code(&sub).submodule, Some(path("lib")));
    assert_eq!(sub.add_round(&elsewhere, later()), Ok(2));
    assert!(matches!(
        sub.add_round(&round(commit_round("f")), later()),
        Err(Error::Refused(_))
    ));
}

/// A live review is the working copy against its baseline: no round, no task, its baseline the one to move
#[test]
fn a_live_review_has_no_round_or_task_and_its_baseline_moves() {
    let mut record = live();
    let ReviewModel::Live(review) = &record.review else {
        panic!("live")
    };
    assert_eq!(review.identity.reference.to_string(), "CR-8");
    assert_eq!(review.baseline, commit("a"));
    assert_eq!(record.data().status, Status::Live);
    assert_eq!(record.data().summary.as_str(), "");
    assert!(matches!(
        record.add_round(&round(commit_round("b")), at()),
        Err(Error::Refused(_))
    ));
    assert_eq!(stored_change(&record, 1), None);
    assert!(matches!(
        record.set_covers(vec![TaskHandle::parse("T-1").unwrap()]),
        Err(Error::Refused(_))
    ));
    assert_eq!(record.set_covers(Vec::new()), Ok(()));
    record.set_baseline(&object("c")).unwrap();
    let ReviewModel::Live(review) = &record.review else {
        panic!("live")
    };
    assert_eq!(review.baseline, commit("c"));
}

#[test]
fn a_reviews_tasks_change_but_its_baseline_doesnt() {
    let mut record = of_commit();
    record.set_covers(Vec::new()).unwrap();
    assert_eq!(code(&record).covers, [] as [TaskHandle; 0]);
    assert!(matches!(
        record.set_baseline(&object("c")),
        Err(Error::Refused(_))
    ));
    assert_eq!(code(&record).baseline().commit(), Some(&commit("a")));
    record.data_mut().title = crate::code_review::ReviewTitle::new("Renamed");
    assert_eq!(record.data().title.as_str(), "Renamed");
}

/// A comment's anchor as the page placed it: on its blame origin, on a line by its text, on a whole file as the side's
/// commit has it (the round's, or where it starts; the commit a stored change is on), on the review
#[test]
fn a_placed_anchor_is_the_models_by_what_it_names() {
    let origin = BlameOrigin {
        commit: object("9"),
        path: path("src/a.rs"),
        line: NonZeroU32::new(4).unwrap(),
    };
    let mut with_origin = placed(
        Some(1),
        Some("src/a.rs"),
        Side::New,
        Some((40, 41)),
        Some("x\ny"),
    );
    with_origin.origin = Some(origin);
    let file = |side: Side| placed(Some(1), Some("src/a.rs"), side, None, None);
    let file_at = |c: &str| {
        Anchor::File(FileVersion {
            commit: commit(c),
            path: path("src/a.rs"),
        })
    };
    let working = || opened(RoundKind::Working { base: sha("a") }, None);
    for (name, mut record, anchor, expected) in [
        ("the review", of_commit(), on_review(), Anchor::Review),
        (
            "an origin",
            of_commit(),
            with_origin,
            Anchor::Line(LineOrigin {
                commit: object("9"),
                path: path("src/a.rs"),
                line: LineNumber(4),
            }),
        ),
        (
            "lines",
            of_commit(),
            placed(
                Some(1),
                Some("src/a.rs"),
                Side::New,
                Some((40, 41)),
                Some("let a;\nlet b;"),
            ),
            Anchor::Live(LivePosition {
                path: path("src/a.rs"),
                line: LineNumber(40),
                content: "let a;".into(),
            }),
        ),
        ("a new file", of_commit(), file(Side::New), file_at("b")),
        ("an old file", of_commit(), file(Side::Old), file_at("a")),
        (
            "a stored change's file",
            working(),
            file(Side::New),
            file_at("a"),
        ),
        (
            "a file of files",
            opened(RoundKind::Files, None),
            file(Side::New),
            Anchor::Live(LivePosition {
                path: path("src/a.rs"),
                line: LineNumber(1),
                content: String::new(),
            }),
        ),
        (
            "a live review's file",
            live(),
            file(Side::New),
            file_at("a"),
        ),
    ] {
        remark(&mut record, &anchor, "A remark.");
        assert_eq!(record.chains()[0].anchor, expected, "{name}");
    }
}

/// The snippet is the quoted lines, none for a quote of no lines; the round it is made in is the anchor's, else the
/// first, and one the review hasn't is refused, adding nothing
#[test]
fn a_chain_keeps_its_lines_quote_and_the_round_it_was_made_in() {
    let mut record = of_commit();
    record
        .add_round(&round(commit_round("c")), later())
        .unwrap();
    let lines = placed(
        Some(2),
        Some("src/a.rs"),
        Side::New,
        Some((1, 1)),
        Some("let a;"),
    );
    remark(&mut record, &lines, "On a line.");
    let selection = placed(None, Some("src/a.rs"), Side::New, None, Some("a word"));
    remark(&mut record, &selection, "On a file.");
    let chains = record.chains();
    assert_eq!(chains[0].snippet, Some(Snippet::new("let a;")));
    assert_eq!(chains[0].made_in, RoundNumber::new(2).unwrap());
    assert_eq!(chains[1].snippet, None);
    assert_eq!(chains[1].made_in, RoundNumber::FIRST);
    let missing = placed(Some(5), None, Side::New, None, None);
    assert!(
        record
            .add_chain(&missing, CommentKind::Remark, "x", (&hakan(), at()))
            .is_err()
    );
    assert_eq!(record.chains().len(), 2);
}

#[test]
fn a_chains_first_comment_is_published_its_text_trimmed_and_a_poke_too() {
    let mut record = live();
    let id = record
        .add_chain(
            &on_review(),
            CommentKind::Poke,
            "Any news?\n\n",
            (&hakan(), later()),
        )
        .unwrap();
    let chain = &record.chains()[0];
    assert_eq!((id.0.as_str(), chain.id.0.as_str()), ("c1", "t1"));
    assert_eq!(chain.first.kind, CommentKind::Poke);
    assert_eq!(chain.first.body, Markdown::new("Any news?"));
    assert_eq!((&chain.first.author, chain.first.at), (&hakan(), later()));
    assert_eq!(
        chain.first.state,
        crate::code_review::CommentState::Published
    );
    assert_eq!(chain.made_in, RoundNumber::FIRST);
    assert_eq!(chain.resolution, None);
}

/// Comments are numbered on from the highest of any chain's, chains from the highest chain's
#[test]
fn comments_and_chains_are_numbered_on_from_the_highest() {
    let mut record = of_commit();
    let first = remark(&mut record, &on_review(), "One.");
    let reply = record.reply(&first, "Two.", (&agent(), at())).unwrap();
    let second = remark(&mut record, &on_review(), "Three.");
    assert_eq!(
        [first.0.as_str(), reply.0.as_str(), second.0.as_str()],
        ["c1", "c2", "c3"]
    );
    let chains: Vec<&str> = record.chains().iter().map(|c| c.id.0.as_str()).collect();
    assert_eq!(chains, ["t1", "t2"]);
    for (id, number) in [("c12", 12), ("t4-2", 4), ("t", 0), ("x9y", 9), ("", 0)] {
        assert_eq!(ordinal(id), number, "{id}");
    }
}

#[test]
fn a_reply_goes_in_its_comments_chain_and_any_comment_is_edited() {
    let mut record = of_commit();
    let first = remark(&mut record, &on_review(), "One.");
    let other = remark(&mut record, &on_review(), "Other.");
    let reply = record
        .reply(&first, "Done. \n", (&agent(), later()))
        .unwrap();
    // A reply to a reply goes in the same chain
    let again = record
        .reply(&reply, "Thanks.", (&hakan(), later()))
        .unwrap();
    let chain = &record.chains()[0];
    let replies: Vec<(&str, &str)> = chain
        .replies
        .iter()
        .map(|c| (c.id.0.as_str(), c.body.as_str()))
        .collect();
    assert_eq!(replies, [("c3", "Done."), ("c4", "Thanks.")]);
    assert_eq!(chain.replies[0].kind, CommentKind::Remark);
    assert_eq!(
        (&chain.replies[0].author, chain.replies[0].at),
        (&agent(), later())
    );
    assert_eq!(record.chains()[1].replies.len(), 0);
    record.edit(&other, "Other, again.\n").unwrap();
    record.edit(&again, "Thank you.").unwrap();
    assert_eq!(record.chains()[1].first.body.as_str(), "Other, again.");
    assert_eq!(record.chains()[0].replies[1].body.as_str(), "Thank you.");
    // No such comment
    let none = CommentId("c99".into());
    assert!(matches!(
        record.reply(&none, "x", (&agent(), at())),
        Err(Error::NotFound(_))
    ));
    assert!(matches!(record.edit(&none, "x"), Err(Error::NotFound(_))));
}

#[test]
fn a_chain_is_resolved_by_its_first_comment_and_opened_again() {
    let mut record = live();
    let first = remark(&mut record, &on_review(), "One.");
    let reply = record.reply(&first, "Done.", (&agent(), at())).unwrap();
    record.resolve(&first, true, (&hakan(), later())).unwrap();
    assert_eq!(
        record.chains()[0].resolution,
        Some(Resolution {
            by: hakan(),
            at: later()
        })
    );
    record.resolve(&first, false, (&hakan(), later())).unwrap();
    assert_eq!(record.chains()[0].resolution, None);
    // A reply begins no chain
    for id in [reply, CommentId("c9".into())] {
        assert!(matches!(
            record.resolve(&id, true, (&hakan(), at())),
            Err(Error::NotFound(_))
        ));
    }
}

/// ATM-1130: a chain anchored to its first line's blame origin, the comment it begins named
#[test]
fn a_chain_is_anchored_to_its_blame_origin() {
    let mut record = of_commit();
    let lines = placed(
        Some(1),
        Some("src/a.rs"),
        Side::New,
        Some((2, 2)),
        Some("b"),
    );
    let first = remark(&mut record, &lines, "On b.");
    let origin = BlameOrigin {
        commit: object("b"),
        path: path("src/a.rs"),
        line: NonZeroU32::new(2).unwrap(),
    };
    assert_eq!(record.set_origin(&ChainId("t1".into()), &origin), Ok(first));
    assert_eq!(
        record.chains()[0].anchor,
        Anchor::Line(LineOrigin {
            commit: object("b"),
            path: path("src/a.rs"),
            line: LineNumber(2),
        })
    );
    for mut other in [live(), of_commit()] {
        assert!(matches!(
            other.set_origin(&ChainId("t1".into()), &origin),
            Err(Error::NotFound(_))
        ));
    }
}

/// The change round `number` of `record`'s review stored, as comparing its rounds reads it
fn stored_change(record: &ReviewRecord, number: u32) -> Option<Patch> {
    crate::rounds::RoundDiffs::diff_of(&record.review, number).ok()
}

/// A stored change is a round's from before rounds were commits; a commit round's is derived, and a round the review
/// hasn't has none
#[test]
fn only_a_stored_rounds_change_is_kept() {
    let mut record = opened(RoundKind::Working { base: sha("a") }, None);
    record.add_round(&round(commit_round("b")), at()).unwrap();
    assert_eq!(stored_change(&record, 1), Some(Patch(PATCH.into())));
    for number in [0, 2, 3] {
        assert_eq!(stored_change(&record, number), None, "{number}");
    }
    assert_eq!(
        crate::rounds::RoundDiffs::diff_of(&record.review, 2),
        Err(Error::NotFound(
            "CR-7 has no stored change for round 2".into()
        ))
    );
}
