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

fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("b", "b", &[("a.rs", Some(b"1\nTWO\n3\n"))]);
    repo.commit_on_head("c", "c", &[("a.rs", Some(b"1\nzwei\n3\n"))]);
    repo
}

fn commit_review(rounds: &[&str]) -> CodeReview {
    code_review(
        &[],
        at_commit(&id("a")),
        rounds.iter().map(|name| at_commit(&id(name))).collect(),
    )
}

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

fn made_there(round: u32) -> CommentOrigin {
    CommentOrigin {
        round,
        lines: Some((2, 2)),
    }
}

#[test]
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

#[test]
fn a_comment_whose_line_is_rewritten_stays_on_it_saying_so_and_one_on_a_round_not_had_is_where_it_was_made()
 {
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

#[test]
fn a_comment_made_before_the_views_start_should_be_in_view_where_it_has_a_place_in_the_round_shown()
{
    let repo = history();
    let vcs = repo.handle();
    let review = commit_review(&["b", "c"]);
    let rounds = PageRounds::stored(&review);
    let since_round_one = (2, Some(1));
    assert_eq!(
        placement(&vcs, &rounds, &on_line_two(1, "b"), since_round_one),
        ViewPlacement {
            placed: Some((2, 2)),
            drifted: Some(made_there(1)),
            in_view: true,
            path: None,
            outdated_by: Some(id("c").to_string()),
        },
        "its line rewritten by round 2: on the line in its place, saying so, in the view"
    );
    let mut kept = FakeRepository::default();
    kept.commit_on_head("a", "a", &[("a.rs", Some(b"1\n2\n3\n"))]);
    kept.commit_on_head("b", "b", &[("a.rs", Some(b"1\nTWO\n3\n"))]);
    kept.commit_on_head("c", "c", &[("a.rs", Some(b"0\n1\nTWO\n3\n"))]);
    let kept_vcs = kept.handle();
    let rounds = PageRounds::stored(&review);
    assert_eq!(
        placement(&kept_vcs, &rounds, &on_line_two(1, "b"), since_round_one),
        ViewPlacement {
            placed: Some((3, 3)),
            drifted: None,
            in_view: true,
            path: None,
            outdated_by: None,
        },
        "its line moved down by round 2: on it, in the view"
    );
    assert!(
        !placement(&kept_vcs, &rounds, &on_line_two(3, "b"), since_round_one).in_view,
        "made on a round after the one shown: not in the view"
    );
}

fn on_base_line(line: u32, text: &str) -> ChainPlace {
    ChainPlace {
        anchor: Anchor::Line(LineOrigin {
            commit: id("a"),
            path: ProjectPath::parse("a.rs").unwrap(),
            line: LineNumber(line),
        }),
        made_in: RoundNumber::new(1).unwrap(),
        snippet: Some(Snippet::new(text)),
    }
}

#[test]
fn a_comment_on_a_line_moved_by_its_own_round_should_be_followed_from_where_that_round_has_it() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "a",
        "a",
        &[(
            "a.rs",
            Some(b"one\ntwo\nthree\nfour\nfive\nsix\nseven\neight\nnine\nten\n"),
        )],
    );
    repo.commit_on_head(
        "b",
        "b",
        &[(
            "a.rs",
            Some(b"A\nB\none\ntwo\nfour\nfive\nsix\nseven\neight\nnine\nten\n"),
        )],
    );
    repo.commit_on_head(
        "c",
        "c",
        &[(
            "a.rs",
            Some(b"A\nB\none\ntwo\nfour\nfive\nSIX\nseven\neight\nnine\nten\n"),
        )],
    );
    let vcs = repo.handle();
    let review = commit_review(&["b", "c"]);
    let rounds = PageRounds::stored(&review);
    for view in [(2, Some(1)), (2, None)] {
        assert_eq!(
            placement(&vcs, &rounds, &on_base_line(6, "six"), view),
            ViewPlacement {
                placed: Some((7, 7)),
                drifted: Some(CommentOrigin {
                    round: 1,
                    lines: Some((7, 7)),
                }),
                in_view: true,
                path: None,
                outdated_by: Some(id("c").to_string()),
            },
            "rewritten by round 2, in the view {view:?}: on its line, made on line 7 of round 1"
        );
    }
    for view in [(1, None), (2, Some(1)), (2, None)] {
        assert_eq!(
            placement(&vcs, &rounds, &on_base_line(3, "three"), view),
            ViewPlacement {
                placed: None,
                drifted: Some(CommentOrigin {
                    round: 1,
                    lines: Some((3, 3)),
                }),
                in_view: true,
                path: None,
                outdated_by: Some(id("b").to_string()),
            },
            "removed by the round it was made on, in the view {view:?}: where it was made, on no line"
        );
    }
}

#[test]
fn chains_on_one_file_from_one_commit_should_share_its_reverse_blame() {
    let mut git = atm_vcs::MockVersionControl::new();
    git.expect_resolve()
        .returning(|rev| atm_common::ObjectId::parse(rev.as_str()).ok());
    git.expect_is_ancestor().returning(|_, _| Ok(true));
    git.expect_blame_reverse()
        .times(1)
        .returning(|from, _, path| {
            let commit = atm_common::ObjectId::parse(from.as_str())?;
            Ok((1..=3)
                .map(|n| atm_vcs::ReverseBlameLine {
                    line: LineNumber(n),
                    last: LineOrigin {
                        commit: commit.clone(),
                        path: path.clone(),
                        line: LineNumber(n + 1),
                    },
                    deleted_by: None,
                })
                .collect())
        });
    let vcs = atm_vcs::Vcs::new(std::sync::Arc::new(git));
    let review = commit_review(&["b"]);
    let rounds = PageRounds::stored(&review);
    let on = |line| ChainPlace {
        anchor: Anchor::Line(LineOrigin {
            commit: id("a"),
            path: ProjectPath::parse("a.rs").unwrap(),
            line: LineNumber(line),
        }),
        made_in: RoundNumber::new(1).unwrap(),
        snippet: Some(Snippet::new("x")),
    };
    let placed: Vec<_> = [1, 2]
        .map(|line| placement(&vcs, &rounds, &on(line), (1, None)).placed)
        .into();
    assert_eq!(placed, [Some((2, 2)), Some((3, 3))]);
}

struct OriginCase {
    shown: u32,
    origin: &'static str,
    placed: Option<(u32, u32)>,
    path: Option<&'static str>,
    outdated_by: Option<&'static str>,
}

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
        case(1, "b", Some((2, 2)), None, None),
        case(2, "b", Some((3, 3)), None, None),
        case(3, "b", Some((3, 3)), Some("b.rs"), None),
        case(4, "b", None, None, Some("e")),
        case(2, "nowhere", Some((3, 3)), None, None),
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
    let earlier = placement(&vcs, &rounds, &on_line_two(3, "b"), (1, None));
    assert_eq!((earlier.path, earlier.outdated_by), (None, None));
}
