//! Where a comment shows in a view, on a repository in memory (atm-vcs's `FakeRepository`): drifted when its quote is
//! gone from the round shown, where it was made when its round can't be had.

use atm_common::Result;
use atm_review::rounds::RoundDiffs;
use atm_vcs::fake::{FakeRepository, id};

use super::super::view::{CommentOrigin, ViewPlacement, placement, shown_with};
use crate::reviews::{
    Actor, Anchor, Patch, Review, ReviewHeader, ReviewId, ReviewRef, Round, RoundKind, Side, Status,
};
use atm_common::review_draft::{Draft, DraftId, Place};

/// Every round's diff an empty patch: the rounds' trees are their heads'
struct NoDiffs;

impl RoundDiffs for NoDiffs {
    fn diff_of(&self, _: &ReviewId, _: u32) -> Result<Patch> {
        Ok(Patch::default())
    }
}

fn round(number: u32, base: &str, head: &str) -> Round {
    Round {
        number,
        kind: RoundKind::Range {
            base: id(base).to_string(),
            head: id(head).to_string(),
        },
        submodule: None,
        files: Vec::new(),
        by: Actor::from("claude:A"),
        at: atm_common::Instant::EPOCH,
        note: None,
    }
}

/// A review of rounds a..b and b..c, a.rs's second line changed in b and again in c
fn reviewed() -> (FakeRepository, Review) {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\nTWO\n3\n"))]);
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"1\nzwei\n3\n"))]);
    let review = Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef::numbered(1),
            number: 1,
            title: "T".into(),
            status: Status::Waiting,
            tasks: Vec::new(),
            author: None,
            worker: None,
            reviewers: Vec::new(),
            baseline: None,
            created: atm_common::Instant::EPOCH,
            updated: atm_common::Instant::EPOCH,
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds: vec![round(1, "a", "b"), round(2, "b", "c")],
    };
    (repo, review)
}

fn on_line_two(round: u32) -> Anchor {
    Anchor {
        round: Some(round),
        path: Some("a.rs".into()),
        lines: Some((2, 2)),
        quote: Some("TWO".into()),
        ..Anchor::default()
    }
}

/// ATM-979 (CR-443 c7, since 0.51.0): a reviewer's draft on round 1's line 2, round 2 then adding a line below it. The
/// page shows what round 2 changed since round 1, the view a new round opens on, with the file: the draft's line is
/// there as it was, so it is placed on it, the reviewer's own words where they wrote them
#[test]
#[ignore = "a draft made on an earlier round leaves the diff when a round arrives: a view since that round holds no \
            comment made on it (rounds::in_view), so the draft is listed as on another round, orphaned in the \
            Comments tab, though its lines are unchanged (CR-443 c7)"]
fn a_draft_on_the_round_before_stays_on_its_lines_in_the_view_since_it() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\nTWO\n3\n"))]);
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"1\nTWO\n3\nfour\n"))]);
    let (_, mut review) = reviewed();
    review.rounds = vec![round(1, "a", "b"), round(2, "b", "c")];
    let draft = Draft {
        id: DraftId("d1".into()),
        at: atm_common::Instant::EPOCH,
        body: "Half a thought".into(),
        place: Place::Comment {
            path: Some("a.rs".into()),
            lines: Some((2, 2)),
            side: Side::New,
            quote: Some("TWO".into()),
            round: Some(1),
        },
        unfinished: false,
        refusal: None,
    };
    let me = Actor::from("Hakan");
    let (_, _, drafts) = shown_with(
        &repo.handle(),
        &NoDiffs,
        &review,
        (2, Some(1)),
        &[draft],
        &me,
    )
    .unwrap();
    assert_eq!(
        drafts[0].placement,
        Some(ViewPlacement {
            placed: Some((2, 2)),
            drifted: None,
            in_view: true,
            path: None,
            outdated_by: None,
        })
    );
}

#[test]
fn a_comment_whose_quote_is_gone_drifts_and_one_on_a_round_not_had_is_where_it_was_made() {
    let (repo, review) = reviewed();
    let vcs = repo.handle();
    // Its line changed in round 2: shown where it was last, linked to where it was made
    assert_eq!(
        placement(&vcs, &NoDiffs, &review, &on_line_two(1), (2, None)),
        ViewPlacement {
            placed: Some((2, 2)),
            drifted: Some(CommentOrigin {
                round: 1,
                lines: Some((2, 2))
            }),
            in_view: true,
            path: None,
            outdated_by: None,
        }
    );
    // Made on a round the review hasn't: not placed, where it says it was made
    assert_eq!(
        placement(&vcs, &NoDiffs, &review, &on_line_two(9), (2, None)),
        ViewPlacement {
            placed: None,
            drifted: Some(CommentOrigin {
                round: 9,
                lines: Some((2, 2))
            }),
            in_view: false,
            path: None,
            outdated_by: None,
        }
    );
}

/// `anchor` with the blame origin `commit`'s `path`, line `line`
fn with_origin(anchor: Anchor, commit: &str, path: &str, line: u32) -> Anchor {
    Anchor {
        origin: Some(atm_common::review::BlameOrigin {
            commit: id(commit),
            path: atm_common::ProjectPath::parse(path).unwrap(),
            line: std::num::NonZeroU32::new(line).unwrap(),
        }),
        ..anchor
    }
}

/// One placement case: the anchor, the round shown, and what the view says
struct OriginCase {
    anchor: Anchor,
    shown: u32,
    placed: Option<(u32, u32)>,
    path: Option<&'static str>,
    outdated_by: Option<&'static str>,
}

/// ATM-1130: a comment with a blame origin is followed from it to the round shown: on its line where it is there (a
/// line added above it, its file renamed), outdated where a later commit changed or deleted it (naming that commit,
/// linked to where it was made), lost where its commit isn't in the round's history; placed as before where it can't
/// be followed (on the old side, a round before its own)
#[test]
fn a_comment_with_a_blame_origin_is_followed_to_the_round_shown() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\nTWO\n3\n"))]);
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"0\n1\nTWO\n3\n"))]);
    repo.commit_on_head(
        "d",
        "d",
        &[("a.rs", None), ("b.rs", Some(b"0\n1\nTWO\n3\n"))],
    );
    repo.commit_on_head("e", "e", &[("b.rs", Some(b"0\n1\nzwei\n3\n"))]);
    let (_, mut review) = reviewed();
    review.rounds = vec![
        round(1, "a", "b"),
        round(2, "b", "c"),
        round(3, "c", "d"),
        round(4, "d", "e"),
    ];
    let two = |round| with_origin(on_line_two(round), "b", "a.rs", 2);
    let old_side = Anchor {
        side: Side::Old,
        ..two(1)
    };
    let gone = with_origin(on_line_two(1), "nowhere", "a.rs", 2);
    let cases = [
        // Its own round: where it was made
        OriginCase {
            anchor: two(1),
            shown: 1,
            placed: Some((2, 2)),
            path: None,
            outdated_by: None,
        },
        // A line added above it: one down
        OriginCase {
            anchor: two(1),
            shown: 2,
            placed: Some((3, 3)),
            path: None,
            outdated_by: None,
        },
        // Its file renamed: on the new file
        OriginCase {
            anchor: two(1),
            shown: 3,
            placed: Some((3, 3)),
            path: Some("b.rs"),
            outdated_by: None,
        },
        // Its line changed: outdated by that commit
        OriginCase {
            anchor: two(1),
            shown: 4,
            placed: None,
            path: None,
            outdated_by: Some("e"),
        },
        // Its commit isn't in the round's history: lost, linked to where it was made
        OriginCase {
            anchor: gone,
            shown: 2,
            placed: None,
            path: None,
            outdated_by: None,
        },
    ];
    let vcs = repo.handle();
    for case in cases {
        let got = placement(&vcs, &NoDiffs, &review, &case.anchor, (case.shown, None));
        let drifted = case.placed.is_none().then_some(CommentOrigin {
            round: 1,
            lines: Some((2, 2)),
        });
        assert_eq!(
            got,
            ViewPlacement {
                placed: case.placed,
                drifted,
                in_view: true,
                path: case.path.map(String::from),
                outdated_by: case.outdated_by.map(|c| id(c).to_string()),
            },
            "round {}",
            case.shown
        );
    }
    // Placed as before, by its quote: on the old side, and on a round before its own
    let before = placement(&vcs, &NoDiffs, &review, &old_side, (4, None));
    assert_eq!((before.path, before.outdated_by), (None, None));
    let earlier = placement(&vcs, &NoDiffs, &review, &two(3), (1, None));
    assert_eq!((earlier.path, earlier.outdated_by), (None, None));
}
