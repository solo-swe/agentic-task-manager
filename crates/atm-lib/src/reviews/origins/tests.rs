use std::num::NonZeroU32;

use atm_common::review::{ReviewHeader, ReviewId, ReviewRef, Status};
use atm_common::{Actor, Instant};
use atm_vcs::fake::{FakeRepository, id};

use super::*;
use crate::reviews::test_support::{at_commit, stored};
use crate::reviews::{Increment, baseline_at, new_code_review, review_data};

fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("c1", "c1", &[("a.md", Some(b"1\ntwo\n3\n"))]);
    repo.commit_on_head("c2", "c2", &[("a.md", Some(b"1\ntwo\n"))]);
    repo
}

fn sha(name: &str) -> String {
    id(name).to_string()
}

fn by_hakan() -> crate::reviews::Increment {
    crate::reviews::test_support::round("Hakan")
}

fn round(number: u32, kind: RoundKind) -> Round {
    Round {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: Actor::named("claude:1234abcd"),
        at: Instant::parse("2026-12-19T10:00:00Z").unwrap(),
        note: None,
    }
}

fn commit_round(number: u32, name: &str) -> Round {
    round(
        number,
        RoundKind::Commit {
            commit: sha(name),
            version: NonZeroU32::MIN,
        },
    )
}

fn review(rounds: Vec<Round>) -> Review {
    let at = Instant::parse("2026-12-19T10:00:00Z").unwrap();
    Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef("CR-1".into()),
            number: 1,
            title: "t".into(),
            status: Status::Waiting,
            tasks: Vec::new(),
            author: None,
            worker: None,
            reviewers: Vec::new(),
            baseline: Some(id("base")),
            created: at,
            updated: at,
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds,
    }
}

fn anchor(round: u32, side: Side, path: Option<&str>, lines: Option<(u32, u32)>) -> Anchor {
    Anchor {
        round: Some(round),
        path: path.map(str::to_owned),
        side,
        lines,
        quote: None,
        origin: None,
    }
}

fn row(origin: Option<BlameOrigin>) -> String {
    let names = ["base", "c1", "c2"];
    origin.map_or_else(
        || "-".to_owned(),
        |o| {
            let name = names.iter().find(|n| id(n) == o.commit).unwrap();
            format!("{name}:{}:{}", o.path, o.line)
        },
    )
}

#[test]
fn a_comment_is_anchored_at_the_commit_its_round_shows_its_side_at() {
    use Side::{New, Old};
    let vcs = history().handle();
    let rounds = || {
        vec![
            commit_round(1, "c1"),
            commit_round(2, "c2"),
            round(
                3,
                RoundKind::Range {
                    base: sha("base"),
                    head: sha("c2"),
                },
            ),
            round(
                4,
                RoundKind::Commits {
                    base: sha("c1"),
                    head: sha("c2"),
                    commits: vec![sha("c2")],
                },
            ),
            round(5, RoundKind::Working { base: sha("c1") }),
            round(6, RoundKind::Files),
        ]
    };
    let a = Some("a.md");
    let cases = [
        (anchor(1, New, a, Some((2, 2))), "c1:a.md:2"),
        (anchor(2, New, a, Some((1, 2))), "base:a.md:1"),
        (anchor(1, Old, a, Some((2, 2))), "base:a.md:2"),
        (anchor(2, Old, a, Some((3, 3))), "base:a.md:3"),
        (anchor(3, New, a, Some((2, 2))), "c1:a.md:2"),
        (anchor(3, Old, a, Some((2, 2))), "base:a.md:2"),
        (anchor(4, Old, a, Some((2, 2))), "c1:a.md:2"),
        (anchor(5, New, a, Some((2, 2))), "-"),
        (anchor(5, Old, a, Some((1, 1))), "base:a.md:1"),
        (anchor(6, New, a, Some((1, 1))), "-"),
        (anchor(1, New, a, None), "-"),
        (anchor(1, New, None, None), "-"),
        (anchor(9, New, a, Some((1, 1))), "-"),
    ];
    for (anchor, expected) in cases {
        let got = blame_origin(&review(rounds()), &anchor, &*vcs).unwrap();
        assert_eq!(row(got), expected, "{anchor:?}");
    }
}

#[test]
fn a_quote_not_on_the_lines_named_leaves_the_comment_placed_as_before() {
    let vcs = history().handle();
    let rounds = vec![commit_round(1, "c1")];
    let quoted = |quote: &str| Anchor {
        quote: Some(quote.to_owned()),
        ..anchor(1, Side::New, Some("a.md"), Some((2, 3)))
    };
    let cases = [
        ("two", "c1:a.md:2"),
        ("  two  \n3", "c1:a.md:2"),
        ("w", "c1:a.md:2"),
        ("\n\n", "c1:a.md:2"),
        ("something else", "-"),
    ];
    for (quote, expected) in cases {
        let got = blame_origin(&review(rounds.clone()), &quoted(quote), &*vcs).unwrap();
        assert_eq!(row(got), expected, "{quote:?}");
    }
}

#[test]
fn a_commit_atm_cant_read_or_hasnt_or_a_first_round_with_no_baseline_has_no_origin() {
    let vcs = history().handle();
    let unreadable = vec![round(
        1,
        RoundKind::Range {
            base: "a1".into(),
            head: "b2".into(),
        },
    )];
    let got = blame_origin(
        &review(unreadable),
        &anchor(1, Side::New, Some("a.md"), Some((1, 1))),
        &*vcs,
    )
    .unwrap();
    assert_eq!(row(got), "-");
    let elsewhere = vec![commit_round(1, "fetched-nowhere")];
    let got = blame_origin(
        &review(elsewhere),
        &anchor(1, Side::New, Some("a.md"), Some((1, 1))),
        &*vcs,
    )
    .unwrap();
    assert_eq!(row(got), "-");
    let mut no_baseline = review(vec![commit_round(1, "c1")]);
    no_baseline.header.baseline = None;
    let got = blame_origin(
        &no_baseline,
        &anchor(1, Side::Old, Some("a.md"), Some((1, 1))),
        &*vcs,
    )
    .unwrap();
    assert_eq!(row(got), "-");
}

#[test]
fn a_file_the_commit_hasnt_or_lines_past_its_end_are_refused() {
    let vcs = history().handle();
    let rounds = vec![commit_round(1, "c1"), commit_round(2, "c2")];
    let cases = [
        (
            anchor(1, Side::New, Some("b.md"), Some((1, 1))),
            "b.md isn't in",
        ),
        (
            anchor(2, Side::New, Some("a.md"), Some((3, 3))),
            "lines 3 to 3 aren't in a.md",
        ),
        (
            anchor(1, Side::New, Some("a.md"), Some((0, 1))),
            "don't run from line 1",
        ),
    ];
    for (anchor, says) in cases {
        let refused = blame_origin(&review(rounds.clone()), &anchor, &*vcs).unwrap_err();
        assert!(refused.to_string().contains(says), "{anchor:?}: {refused}");
    }
}

#[test]
fn a_submodules_round_is_blamed_in_its_own_repository() {
    let mut project = FakeRepository::default();
    project.submodules = vec![
        ("lib".to_owned(), Some(history())),
        ("gone".to_owned(), None),
    ];
    let vcs = project.handle();
    let in_lib = |folder: &str| {
        let mut round = commit_round(1, "c1");
        round.submodule = Some(folder.to_owned());
        review(vec![round])
    };
    let got = blame_origin(
        &in_lib("lib"),
        &anchor(1, Side::New, Some("lib/a.md"), Some((2, 2))),
        &*vcs,
    )
    .unwrap();
    assert_eq!(row(got), "c1:lib/a.md:2");
    let refused = blame_origin(
        &in_lib("gone"),
        &anchor(1, Side::New, Some("gone/a.md"), Some((2, 2))),
        &*vcs,
    )
    .unwrap_err();
    assert!(
        refused.to_string().contains("isn't checked out"),
        "{refused}"
    );
}

fn live(line: u32, quote: Option<&str>) -> Anchor {
    Anchor {
        quote: quote.map(str::to_owned),
        ..anchor(1, Side::New, Some("a.md"), Some((line, line)))
    }
}

fn working_round() -> Round {
    round(1, RoundKind::Working { base: sha("base") })
}

struct LiveCase {
    anchor: Anchor,
    round: Round,
    commit: &'static str,
    origin: &'static str,
}

#[test]
fn a_live_comment_is_anchored_where_a_commit_took_its_line_in() {
    let vcs = history().handle();
    let cases = [
        LiveCase {
            anchor: live(2, Some("two")),
            round: working_round(),
            commit: "c1",
            origin: "c1:a.md:2",
        },
        LiveCase {
            anchor: live(2, Some("\n tw ")),
            round: working_round(),
            commit: "c1",
            origin: "c1:a.md:2",
        },
        LiveCase {
            anchor: live(2, Some("two")),
            round: working_round(),
            commit: "c2",
            origin: "-",
        },
        LiveCase {
            anchor: live(2, Some("zwei")),
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        LiveCase {
            anchor: live(2, None),
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        LiveCase {
            anchor: live(2, Some(" \n")),
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        LiveCase {
            anchor: Anchor {
                path: Some("b.md".into()),
                ..live(2, Some("two"))
            },
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        LiveCase {
            anchor: Anchor {
                side: Side::Old,
                ..live(2, Some("two"))
            },
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        LiveCase {
            anchor: live(2, Some("two")),
            round: commit_round(1, "c1"),
            commit: "c1",
            origin: "-",
        },
        LiveCase {
            anchor: Anchor {
                origin: Some(BlameOrigin {
                    commit: id("base"),
                    path: ProjectPath::parse("a.md").unwrap(),
                    line: NonZeroU32::MIN,
                }),
                ..live(2, Some("two"))
            },
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
    ];
    for case in cases {
        let got = live_origin(
            &review(vec![case.round]),
            &case.anchor,
            &id(case.commit),
            &*vcs,
        )
        .unwrap();
        assert_eq!(row(got), case.origin, "{:?}", case.anchor);
    }
}

#[test]
fn a_live_comment_takes_the_nearest_line_with_its_text() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n"))]);
    repo.commit_on_head("c1", "c1", &[("a.md", Some(b"1\nX\n2\n3\nX\n"))]);
    let vcs = repo.handle();
    let reviewed = review(vec![working_round()]);
    for (line, origin) in [(1, 2), (4, 5), (6, 5)] {
        let got = live_origin(&reviewed, &live(line, Some("X")), &id("c1"), &*vcs).unwrap();
        assert_eq!(got.map(|o| o.line.get()), Some(origin), "from line {line}");
    }
}

#[test]
fn reanchoring_writes_the_live_reviews_comments_the_commit_took_in() {
    use atm_review::ReviewStore;
    use atm_review::records::{keep_opened, keep_opened_live, new_live_review};
    let vcs = history().handle();
    let mut store = crate::ReviewMemoryStore::default();
    let by = Actor::named("Hakan");
    let working_copy = new_live_review("t", Some(by.clone()), Vec::new(), id("base"));
    let live_header = keep_opened_live(&mut store, working_copy).unwrap();
    let base = Some(id("base"));
    let data = review_data("t", "", Status::Waiting, Some(by.clone()), Vec::new());
    let waiting = new_code_review(data, Vec::new(), baseline_at(base.as_ref()));
    let first = Increment {
        version: stored(base.as_ref(), ""),
        ..by_hakan()
    };
    let waiting_header = keep_opened(&mut store, waiting, &first).unwrap();
    for header in [&live_header, &waiting_header] {
        remark(&mut store, header, &live(2, Some("two")), "This?", &by);
        remark(&mut store, header, &live(1, Some("gone")), "And?", &by);
    }
    let (live_review, waiting) = (live_header.id, waiting_header.id);
    assert_eq!(reanchor_live(&mut store, &id("c1"), &*vcs).unwrap(), 1);
    let origins = |id: &ReviewId| -> Vec<String> {
        let found = store
            .list(&crate::reviews::ReviewFilter::default())
            .unwrap()
            .iter()
            .map(atm_review::wire::review)
            .find(|r| &r.header.id == id)
            .unwrap();
        found
            .chains
            .into_iter()
            .map(|c| row(c.anchor.origin))
            .collect()
    };
    assert_eq!(origins(&live_review), ["c1:a.md:2", "-"]);
    assert_eq!(origins(&waiting), ["-", "-"]);
    assert_eq!(reanchor_live(&mut store, &id("c2"), &*vcs).unwrap(), 0);
}

fn remark(
    store: &mut crate::ReviewMemoryStore,
    header: &atm_common::review::ReviewHeader,
    anchor: &Anchor,
    body: &str,
    by: &Actor,
) {
    use atm_review::ReviewStore;
    let review = store.review(&header.reference).unwrap();
    atm_review::records::start_chain(
        store,
        &review,
        anchor,
        atm_review::code_review::CommentKind::Remark,
        body,
        by,
    )
    .unwrap();
}

#[test]
fn a_rewrite_recorded_moves_the_chains_on_the_commits_it_maps() {
    use atm_review::ReviewStore;
    use atm_review::code_review::{
        CommitId, CommitPair, HistoryEdit, LineMoves, Rewrite, RewriteSource,
    };
    let mut store = crate::ReviewMemoryStore::default();
    let by = Actor::named("Hakan");
    let data = review_data("t", "", Status::Waiting, Some(by.clone()), Vec::new());
    let review = new_code_review(data, Vec::new(), at_commit(&id("base")));
    let first = Increment {
        version: at_commit(&id("c1")),
        ..by_hakan()
    };
    let reviewed = atm_review::records::keep_opened(&mut store, review, &first).unwrap();
    let on = |commit: &str, line: u32| Anchor {
        origin: Some(BlameOrigin {
            commit: id(commit),
            path: ProjectPath::parse("a.md").unwrap(),
            line: NonZeroU32::new(line).unwrap(),
        }),
        ..anchor(1, Side::New, Some("a.md"), Some((line, line)))
    };
    for (anchor, body) in [
        (on("c1", 2), "Moved"),
        (on("base", 1), "Kept"),
        (anchor(1, Side::New, None, None), "On the review"),
    ] {
        remark(&mut store, &reviewed, &anchor, body, &by);
    }
    let rewrite = Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Rebase,
        },
        pairs: vec![
            CommitPair {
                old: CommitId::new(id("c1")),
                new: Some(CommitId::new(id("c2"))),
                line_moves: LineMoves::default(),
            },
            CommitPair {
                old: CommitId::new(id("base")),
                new: None,
                line_moves: LineMoves::default(),
            },
        ],
    };
    assert_eq!(
        record_rewrite(&mut store, &rewrite).unwrap(),
        RewriteApplication {
            recording: atm_review::RewriteRecording::Recorded,
            moved: 1
        }
    );
    let origins = || -> Vec<String> {
        atm_review::wire::review(
            &store
                .list(&crate::reviews::ReviewFilter::default())
                .unwrap()[0],
        )
        .chains
        .iter()
        .map(|c| row(c.anchor.origin.clone()))
        .collect()
    };
    assert_eq!(origins(), ["c2:a.md:2", "base:a.md:1", "-"]);
    assert_eq!(store.rewrites().unwrap(), std::slice::from_ref(&rewrite));
    assert_eq!(
        record_rewrite(&mut store, &rewrite).unwrap(),
        RewriteApplication {
            recording: atm_review::RewriteRecording::AlreadyRecorded,
            moved: 0
        }
    );
}
