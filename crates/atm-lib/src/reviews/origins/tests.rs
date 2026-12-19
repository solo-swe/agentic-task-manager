//! ATM-1130: a comment's blame origin as it lands, on atm-vcs's fake repository. `base` adds a.md (1 2 3), `c1`
//! changes its line 2, `c2` deletes its line 3. An origin is written as `commit:path:line`, or `-` for none.

use std::num::NonZeroU32;

use atm_common::review::{ReviewHeader, ReviewId, ReviewRef, Status};
use atm_common::{Actor, Instant};
use atm_vcs::fake::{FakeRepository, id};

use super::*;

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

/// CR-1 from `base`, with `rounds`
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
        round,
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
        // a commit round's new side: its commit
        (anchor(1, New, a, Some((2, 2))), "c1:a.md:2"),
        (anchor(2, New, a, Some((1, 2))), "base:a.md:1"),
        // its old side: round 1 from the baseline, a later round from the round before's commit
        (anchor(1, Old, a, Some((2, 2))), "base:a.md:2"),
        (anchor(2, Old, a, Some((3, 3))), "base:a.md:3"),
        // a range's, and its own commits': its head, and its base
        (anchor(3, New, a, Some((2, 2))), "c1:a.md:2"),
        (anchor(3, Old, a, Some((2, 2))), "base:a.md:2"),
        (anchor(4, Old, a, Some((2, 2))), "c1:a.md:2"),
        // the working copy: its new side not committed (live), its old side the commit it is against
        (anchor(5, New, a, Some((2, 2))), "-"),
        (anchor(5, Old, a, Some((1, 1))), "base:a.md:1"),
        // files as they are: no commit
        (anchor(6, New, a, Some((1, 1))), "-"),
        // a whole file, the review, a round it hasn't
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
        // part of a line, as a selection in the rendered view quotes it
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
    // A commit this clone hasn't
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
