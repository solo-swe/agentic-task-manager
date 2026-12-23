//! Where a comment shows in a view, on a repository in memory (atm-vcs's `FakeRepository`): drifted when its quote is
//! gone from the round shown, where it was made when its round can't be had, followed from its blame origin where the
//! round is a commit; a draft placed as its chain is.

use atm_common::ProjectPath;
use atm_common::review::{ChainId, CommentId};
use atm_common::review_draft::{Draft, Place};
use atm_review::code_review::{
    Anchor, Chain, ChainPlace, CodeReview, Comment, CommentContent, CommentKind, CommentState,
    Markdown, RoundNumber, Snippet,
};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{LineNumber, LineOrigin, Rev};

use super::super::view::{CommentOrigin, PageRounds, ViewPlacement, placement, shown_with};
use crate::reviews::Actor;
use crate::reviews::test_support::{at_commit, code_review, stored};

/// a.rs's second line changed in b and again in c
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\nTWO\n3\n"))]);
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"1\nzwei\n3\n"))]);
    repo
}

/// A review from `a`, its rounds at the commits `rounds`
fn commit_review(rounds: &[&str]) -> CodeReview {
    code_review(
        &[],
        at_commit(&id("a")),
        rounds.iter().map(|name| at_commit(&id(name))).collect(),
    )
}

/// The place of a chain made in round `made_in` on a.rs's line 2, "TWO" there, its blame origin `commit`'s line 2
fn on_line_two(made_in: u32, commit: &str) -> ChainPlace {
    ChainPlace {
        anchor: Anchor::Line(LineOrigin {
            commit: id(commit),
            path: ProjectPath::parse("a.rs").unwrap(),
            line: LineNumber(2),
        }),
        made_in: RoundNumber::new(made_in).unwrap(),
        snippet: Some(Snippet::new("TWO")),
    }
}

/// A view's placement of a chain made where it was, its lines not moved
fn made_there(round: u32) -> CommentOrigin {
    CommentOrigin {
        round,
        lines: Some((2, 2)),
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
    let me = Actor::from("Hakan");
    let mut review = commit_review(&["b", "c"]);
    let draft = Chain {
        id: ChainId("k5".into()),
        place: on_line_two(1, "b"),
        first: Comment {
            content: CommentContent {
                id: CommentId("c5".into()),
                kind: CommentKind::Remark,
                author: me.clone(),
                body: Markdown::new("Half a thought"),
                state: CommentState::Draft,
            },
            at: atm_common::Instant::EPOCH,
        },
        replies: Vec::new(),
        resolution: None,
    };
    review.add_chain(draft).unwrap();
    let listed = Draft {
        id: CommentId("c5".into()),
        at: atm_common::Instant::EPOCH,
        body: "Half a thought".into(),
        place: Place::Comment {
            path: Some("a.rs".into()),
            lines: Some((2, 2)),
            side: atm_common::review::Side::New,
            quote: Some("TWO".into()),
            round: Some(1),
        },
    };
    let rounds = PageRounds::stored(&review);
    let (_, chains, drafts) =
        shown_with(&repo.handle(), &rounds, (2, Some(1)), &[listed], &me).unwrap();
    assert!(chains.is_empty(), "a draft is no chain on the page");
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

/// A round that stored its change (from before rounds were commits) is placed by its quote: no commit to follow a
/// blame origin to
#[test]
fn a_comment_whose_quote_is_gone_drifts_and_one_on_a_round_not_had_is_where_it_was_made() {
    let repo = history();
    let vcs = repo.handle();
    let change = vcs
        .diff_range(&Rev::of(&id("b")), &Rev::of(&id("c")), &[])
        .unwrap();
    let review = code_review(
        &[],
        at_commit(&id("a")),
        vec![at_commit(&id("b")), stored(Some(&id("b")), &change.patch)],
    );
    let rounds = PageRounds::stored(&review);
    // Its line changed in round 2: shown where it was last, linked to where it was made
    assert_eq!(
        placement(&vcs, &rounds, &on_line_two(1, "b"), (2, None)),
        ViewPlacement {
            placed: Some((2, 2)),
            drifted: Some(made_there(1)),
            in_view: true,
            path: None,
            outdated_by: None,
        }
    );
    // Made on a round the review hasn't: not placed, where it says it was made
    assert_eq!(
        placement(&vcs, &rounds, &on_line_two(9, "b"), (2, None)),
        ViewPlacement {
            placed: None,
            drifted: Some(made_there(9)),
            in_view: false,
            path: None,
            outdated_by: None,
        }
    );
}

/// One placement case: the round shown, the origin's commit, and what the view says
struct OriginCase {
    shown: u32,
    origin: &'static str,
    placed: Option<(u32, u32)>,
    path: Option<&'static str>,
    outdated_by: Option<&'static str>,
}

/// ATM-1130: a comment with a blame origin is followed from it to the round shown: on its line where it is there (a
/// line added above it, its file renamed), outdated where a later commit changed or deleted it (naming that commit,
/// linked to where it was made), lost where its commit isn't in the round's history; placed as before where it can't
/// be followed (a round before its own)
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
    let review = commit_review(&["b", "c", "d", "e"]);
    let rounds = PageRounds::stored(&review);
    let case = |shown, origin, placed, path, outdated_by| OriginCase {
        shown,
        origin,
        placed,
        path,
        outdated_by,
    };
    let cases = [
        // Its own round: where it was made
        case(1, "b", Some((2, 2)), None, None),
        // A line added above it: one down
        case(2, "b", Some((3, 3)), None, None),
        // Its file renamed: on the new file
        case(3, "b", Some((3, 3)), Some("b.rs"), None),
        // Its line changed: outdated by that commit
        case(4, "b", None, None, Some("e")),
        // Its commit isn't in the round's history: lost, linked to where it was made
        case(2, "nowhere", None, None, None),
    ];
    let vcs = repo.handle();
    for case in cases {
        let got = placement(
            &vcs,
            &rounds,
            &on_line_two(1, case.origin),
            (case.shown, None),
        );
        assert_eq!(
            got,
            ViewPlacement {
                placed: case.placed,
                drifted: case.placed.is_none().then_some(made_there(1)),
                in_view: true,
                path: case.path.map(String::from),
                outdated_by: case.outdated_by.map(|c| id(c).to_string()),
            },
            "round {}",
            case.shown
        );
    }
    // Placed as before, by its quote, on a round before its own
    let earlier = placement(&vcs, &rounds, &on_line_two(3, "b"), (1, None));
    assert_eq!((earlier.path, earlier.outdated_by), (None, None));
}
