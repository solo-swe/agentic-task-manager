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

/// A live review's comment on the working copy's line `line`, quoting `quote`
fn live(line: u32, quote: Option<&str>) -> Anchor {
    Anchor {
        quote: quote.map(str::to_owned),
        ..anchor(1, Side::New, Some("a.md"), Some((line, line)))
    }
}

fn working_round() -> Round {
    round(1, RoundKind::Working { base: sha("base") })
}

/// One case of a live comment's origin at a commit: the anchor, its round, the commit, the origin
struct LiveCase {
    anchor: Anchor,
    round: Round,
    commit: &'static str,
    origin: &'static str,
}

/// ADR-018 §4.7: a live comment gets an origin at a commit that took its line in, none otherwise
#[test]
fn a_live_comment_is_anchored_where_a_commit_took_its_line_in() {
    let vcs = history().handle();
    let cases = [
        // c1 put "two" in: the comment's line
        LiveCase {
            anchor: live(2, Some("two")),
            round: working_round(),
            commit: "c1",
            origin: "c1:a.md:2",
        },
        // Part of the line quoted, blank lines before it
        LiveCase {
            anchor: live(2, Some("\n tw ")),
            round: working_round(),
            commit: "c1",
            origin: "c1:a.md:2",
        },
        // c2 didn't put it in (c1 did): not this commit's
        LiveCase {
            anchor: live(2, Some("two")),
            round: working_round(),
            commit: "c2",
            origin: "-",
        },
        // No line of the commit holds the quote: discarded, or not committed yet
        LiveCase {
            anchor: live(2, Some("zwei")),
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        // No quote, or a blank one: nothing to find it by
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
        // A file the commit hasn't
        LiveCase {
            anchor: Anchor {
                path: Some("b.md".into()),
                ..live(2, Some("two"))
            },
            round: working_round(),
            commit: "c1",
            origin: "-",
        },
        // On the old side (its origin was found as it landed), or on a round that ends at a commit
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
        // Already anchored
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

/// Of two lines a commit put in with the comment's text, the nearest to where the working copy had it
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

/// At a commit, a live review's comments its lines took in are anchored and written; another review's, and those
/// already anchored, are left as they are
#[test]
fn reanchoring_writes_the_live_reviews_comments_the_commit_took_in() {
    use atm_review::ReviewStore;
    use atm_review::store::{NewReview, NewRound};
    let vcs = history().handle();
    let mut store = crate::ReviewMemoryStore::default();
    let by = Actor::named("Hakan");
    let opened = |store: &mut crate::ReviewMemoryStore, status| {
        atm_review::records::keep_opened(
            store,
            &NewReview {
                title: "t".into(),
                summary: String::new(),
                tasks: Vec::new(),
                author: Some(by.clone()),
                reviewers: Vec::new(),
                baseline: None,
                status,
                first: NewRound {
                    kind: RoundKind::Working { base: sha("base") },
                    submodule: None,
                    files: Vec::new(),
                    patch: atm_common::review::Patch(String::new()),
                    by: by.clone(),
                    note: None,
                },
            },
        )
        .unwrap()
    };
    let live_header = opened(&mut store, Status::Live);
    let waiting_header = opened(&mut store, Status::Waiting);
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
    // Anchored once: a later commit leaves it
    assert_eq!(reanchor_live(&mut store, &id("c2"), &*vcs).unwrap(), 0);
}

/// `by`'s remark `body` at the page's `anchor` in review `header` of `store`, a chain of its own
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

/// ATM-1131: a rewrite recorded moves each chain on a commit it maps to that line in the new commit; a chain on a
/// commit it maps to nothing, or on one it didn't rewrite, keeps its origin (`Lost`, or as it was); recorded again,
/// nothing moves twice
#[test]
fn a_rewrite_recorded_moves_the_chains_on_the_commits_it_maps() {
    use atm_review::ReviewStore;
    use atm_review::code_review::{
        CommitId, CommitPair, HistoryEdit, LineMoves, Rewrite, RewriteSource,
    };
    use atm_review::store::{NewReview, NewRound};
    let mut store = crate::ReviewMemoryStore::default();
    let by = Actor::named("Hakan");
    let reviewed = atm_review::records::keep_opened(
        &mut store,
        &NewReview {
            title: "t".into(),
            summary: String::new(),
            tasks: Vec::new(),
            author: Some(by.clone()),
            reviewers: Vec::new(),
            baseline: Some(id("base")),
            status: Status::Waiting,
            first: NewRound {
                kind: RoundKind::Commit {
                    commit: sha("c1"),
                    version: NonZeroU32::MIN,
                },
                submodule: None,
                files: Vec::new(),
                patch: atm_common::review::Patch(String::new()),
                by: by.clone(),
                note: None,
            },
        },
    )
    .unwrap();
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
    // c1 rebased as c2, base dropped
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
