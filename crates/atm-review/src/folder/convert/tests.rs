//! CR-520 c13 to c16: old review folders read into ADR-018's model, on atm-vcs's fake repository, each kind of round,
//! anchor and chain a case; what can't be converted is refused, naming the review.

use std::collections::{BTreeMap, HashMap};

use atm_common::review::{
    BlameOrigin, ReviewHeader, ReviewId, ReviewRef, Round as OldRound, Takeover,
};
use atm_common::{Actor, Instant, TaskHandle};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{DiffOptions, Vcs};

use super::*;
use crate::code_review::{RoundChange, changes};

fn at(minute: u32) -> Instant {
    Instant::parse(&format!("2026-12-01T10:{minute:02}:00Z")).unwrap()
}

fn agent() -> Actor {
    Actor::named("claude:1")
}

fn hakan() -> Actor {
    Actor::named("Hakan Serce")
}

/// `base` (f.rs with lines one to three), `a` (line two changed), `b` (line four added), `c` (g.rs added)
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("f.rs", Some(b"one\ntwo\nthree\n"))]);
    repo.commit_on_head("a", "a", &[("f.rs", Some(b"one\nTWO\nthree\n"))]);
    repo.commit_on_head("b", "b", &[("f.rs", Some(b"one\nTWO\nthree\nfour\n"))]);
    repo.commit_on_head("c", "c", &[("g.rs", Some(b"g\n"))]);
    repo
}

fn sha(name: &str) -> String {
    id(name).to_string()
}

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn header(status: Status, baseline: Option<&str>) -> ReviewHeader {
    ReviewHeader {
        id: ReviewId("0193a1b2-0000-7000-8000-00000000abcd".into()),
        reference: ReviewRef("CR-7".into()),
        number: 7,
        title: "The change".into(),
        status,
        tasks: vec![
            TaskHandle::parse("ATM-1").unwrap(),
            TaskHandle::parse("T-002").unwrap(),
        ],
        author: Some(agent()),
        worker: Some(Takeover {
            by: Actor::named("claude:2"),
            from: Some(agent()),
            at: at(30),
        }),
        reviewers: vec![hakan()],
        baseline: baseline.map(id),
        created: at(0),
        updated: at(40),
    }
}

fn round(number: u32, kind: RoundKind) -> OldRound {
    OldRound {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: agent(),
        at: at(number),
        note: Some(format!("round {number}")),
    }
}

fn range(base: &str, head: &str) -> RoundKind {
    RoundKind::Range {
        base: sha(base),
        head: sha(head),
    }
}

fn legacy(header: ReviewHeader, rounds: Vec<OldRound>, chains: Vec<OldChain>) -> LegacyReview {
    LegacyReview {
        review: Review {
            header,
            summary: "What to check".into(),
            chains,
            rounds,
        },
        diffs: BTreeMap::new(),
        resolutions: HashMap::new(),
        fallback: Resolution {
            by: hakan(),
            at: at(50),
        },
    }
}

fn code(model: ReviewModel) -> CodeReview {
    match model {
        ReviewModel::Code(code) => code,
        ReviewModel::Live(live) => panic!("a code review, not {live:?}"),
    }
}

fn commits(review: &CodeReview) -> Vec<Option<CommitId>> {
    review
        .rounds()
        .iter()
        .map(|r| r.content.version.commit().cloned())
        .collect()
}

/// A change adding `new.rs`, as `git diff` writes it
fn adds(path: &str, text: &str) -> String {
    format!(
        "diff --git a/{path} b/{path}\nnew file mode 100644\n--- /dev/null\n+++ b/{path}\n@@ -0,0 +1 @@\n+{text}\n"
    )
}

fn vcs() -> Vcs {
    history().handle()
}

/// A range's and a commit round's heads are commits; what the review says about itself, its tasks, rounds' notes,
/// authors and times are kept; its baseline is the one it recorded
#[test]
fn range_and_commit_rounds_are_commits_and_the_review_is_kept_as_it_was() {
    let vcs = vcs();
    let old = legacy(
        header(Status::ChangesRequested, Some("base")),
        vec![
            round(1, range("base", "a")),
            round(
                2,
                RoundKind::Commit {
                    commit: sha("b"),
                    version: std::num::NonZeroU32::MIN,
                },
            ),
        ],
        Vec::new(),
    );
    let review = code(convert(&old, &*vcs).unwrap());
    assert_eq!(review.reference().0, "CR-7");
    assert_eq!(review.data.title.as_str(), "The change");
    assert_eq!(review.data.summary.as_str(), "What to check");
    assert_eq!(review.data.status, Status::ChangesRequested);
    assert_eq!(review.data.author, Some(agent()));
    assert_eq!(
        review.data.worker.as_ref().unwrap().by,
        Actor::named("claude:2")
    );
    assert_eq!(review.data.reviewers, [hakan()]);
    assert_eq!((review.data.created, review.data.updated), (at(0), at(40)));
    assert_eq!(
        review.covers,
        header(Status::Draft, None).tasks,
        "every task is covered"
    );
    assert_eq!(review.references, []);
    assert_eq!(review.submodule, None);
    assert_eq!(review.baseline().commit(), Some(&commit("base")));
    assert_eq!(commits(&review), [Some(commit("a")), Some(commit("b"))]);
    let second = review.round(RoundNumber::new(2).unwrap()).unwrap();
    assert_eq!(
        (second.content.note.as_str(), &second.content.by, second.at),
        ("round 2", &agent(), at(2))
    );
}

/// With no baseline recorded, it is where the first round started: a range's, picked commits' or working-copy base;
/// no files, for files reviewed whole
#[test]
fn a_review_with_no_baseline_starts_where_its_first_round_did() {
    let vcs = vcs();
    let picked = RoundKind::Commits {
        base: sha("base"),
        head: sha("a"),
        commits: vec![sha("a")],
    };
    let working = RoundKind::Working { base: sha("base") };
    let change = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -2 +2 @@\n-two\n+2\n";
    for kind in [range("base", "a"), picked, working] {
        let mut old = legacy(
            header(Status::Waiting, None),
            vec![round(1, kind.clone())],
            Vec::new(),
        );
        old.diffs.insert(1, Patch(change.into()));
        let review = code(convert(&old, &*vcs).unwrap());
        assert_eq!(
            review.baseline().commit(),
            Some(&commit("base")),
            "{kind:?}"
        );
    }
    let mut files = legacy(
        header(Status::Approved, None),
        vec![round(1, RoundKind::Files)],
        Vec::new(),
    );
    files.diffs.insert(1, Patch(adds("docs/plan.md", "plan")));
    let review = code(convert(&files, &*vcs).unwrap());
    let nothing = DiffCodeVersion {
        base: None,
        patch: Patch::default(),
    };
    assert!(review.baseline().same_as(&nothing), "no files");
    let first = review
        .recipe(RoundNumber::FIRST, &DiffOptions::default(), &*vcs)
        .unwrap();
    let listed: Vec<String> = changes(&first, &*vcs)
        .unwrap()
        .into_iter()
        .map(|c| match c {
            RoundChange::File(f) => format!("{:?}", f.kind),
            RoundChange::Pointer(p) => p.path.to_string(),
        })
        .collect();
    assert_eq!(listed.len(), 1, "the document alone, added: {listed:?}");
}

/// Working-copy changes and files reviewed whole are the change each stored; binary files, whose content was never
/// stored, are left out of it
#[test]
fn working_copy_and_files_rounds_are_their_stored_changes_without_binary_files() {
    let vcs = vcs();
    let binary = "diff --git a/logo.png b/logo.png\nnew file mode 100644\nBinary files /dev/null and b/logo.png differ\n";
    let mut old = legacy(
        header(Status::Waiting, Some("base")),
        vec![
            round(1, RoundKind::Working { base: sha("a") }),
            round(2, RoundKind::Files),
        ],
        Vec::new(),
    );
    old.diffs
        .insert(1, Patch(format!("{}{binary}", adds("w.rs", "w"))));
    old.diffs
        .insert(2, Patch(format!("{binary}{}", adds("doc.md", "d"))));
    let review = code(convert(&old, &*vcs).unwrap());
    assert_eq!(commits(&review), [None, None]);
    let working = DiffCodeVersion {
        base: Some(commit("a")),
        patch: Patch(adds("w.rs", "w")),
    };
    let files = DiffCodeVersion {
        base: None,
        patch: Patch(adds("doc.md", "d")),
    };
    assert!(review.rounds()[0].content.version.same_as(&working));
    assert!(review.rounds()[1].content.version.same_as(&files));
}

/// Picked commits stored their change from the round before: taken again, whole, from their base to the same files
/// (binary files with them: `rounds::integration_tests::own_commits`)
#[test]
fn picked_commits_are_a_change_on_their_base_commit() {
    let vcs = vcs();
    let first = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -2 +2 @@\n-two\n+TWO\n";
    let second = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -3,0 +4 @@\n+four\n";
    let mut old = legacy(
        header(Status::Waiting, Some("base")),
        vec![
            round(
                1,
                RoundKind::Commits {
                    base: sha("base"),
                    head: sha("a"),
                    commits: vec![sha("a")],
                },
            ),
            round(
                2,
                RoundKind::Commits {
                    base: sha("a"),
                    head: sha("b"),
                    commits: vec![sha("b")],
                },
            ),
        ],
        Vec::new(),
    );
    old.diffs.insert(1, Patch(first.into()));
    old.diffs.insert(2, Patch(second.into()));
    let review = code(convert(&old, &*vcs).unwrap());
    // Round 1's files are the base's with its change, a change on the base
    let one = &review.rounds()[0].content.version;
    assert_eq!(one.history_point(), Some(&commit("base")));
    let files = one.tree(&*vcs).unwrap();
    assert_eq!(
        vcs.file_in(&files.rev(), "f.rs").as_deref(),
        Some("one\nTWO\nthree\n")
    );
    // Round 2's files are round 1's with its change: the same files, now a change on `a`
    let two = &review.rounds()[1].content.version;
    assert_eq!(two.history_point(), Some(&commit("a")));
    let files = two.tree(&*vcs).unwrap();
    assert_eq!(
        vcs.file_in(&files.rev(), "f.rs").as_deref(),
        Some("one\nTWO\nthree\nfour\n")
    );
}

/// What can't be converted is refused, naming the review: no baseline to start from, a stored diff missing or that
/// doesn't apply, rounds of two repositories, a live review with no baseline
#[test]
fn a_review_that_cant_be_converted_is_refused_naming_it() {
    let vcs = vcs();
    let commit_round = || {
        round(
            1,
            RoundKind::Commit {
                commit: sha("a"),
                version: std::num::NonZeroU32::MIN,
            },
        )
    };
    let wrong = "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -1 +1 @@\n-not there\n+x\n";
    let mut doesnt_apply = legacy(
        header(Status::Waiting, Some("base")),
        vec![round(1, RoundKind::Working { base: sha("base") })],
        Vec::new(),
    );
    doesnt_apply.diffs.insert(1, Patch(wrong.into()));
    let mut submodule = round(2, range("a", "b"));
    submodule.submodule = Some("lib".into());
    let cases = [
        (
            legacy(
                header(Status::Waiting, None),
                vec![commit_round()],
                Vec::new(),
            ),
            "CR-7 can't be converted: its rounds are commits, but it recorded no baseline",
        ),
        (
            legacy(header(Status::Draft, None), Vec::new(), Vec::new()),
            "CR-7 can't be converted: no baseline and no round to start from",
        ),
        (
            legacy(
                header(Status::Waiting, Some("base")),
                vec![round(1, RoundKind::Files)],
                Vec::new(),
            ),
            "CR-7 can't be converted: round 1's diff (rounds/1.diff) is missing",
        ),
        (
            legacy(
                header(Status::Waiting, Some("base")),
                vec![round(1, range("base", "a")), submodule],
                Vec::new(),
            ),
            "CR-7 can't be converted: its rounds are of two repositories",
        ),
        (
            legacy(header(Status::Live, None), Vec::new(), Vec::new()),
            "CR-7 can't be converted: a live review with no baseline",
        ),
    ];
    for (old, refusal) in cases {
        let error = convert(&old, &*vcs).unwrap_err();
        assert!(matches!(error, Error::Refused(_)), "{error}");
        assert_eq!(error.to_string(), refusal);
    }
    let error = convert(&doesnt_apply, &*vcs).unwrap_err().to_string();
    assert!(
        error.starts_with(
            "CR-7 can't be converted: round 1's stored diff doesn't apply where it was taken: "
        ),
        "{error}"
    );
}

/// A review of a submodule's commits is the submodule's, from its rounds
#[test]
fn a_review_of_a_submodules_commits_is_that_submodules() {
    let vcs = vcs();
    let mut one = round(1, range("base", "a"));
    one.submodule = Some("lib".into());
    let mut two = round(2, range("a", "b"));
    two.submodule = Some("lib".into());
    let old = legacy(
        header(Status::Waiting, Some("base")),
        vec![one, two],
        Vec::new(),
    );
    let review = code(convert(&old, &*vcs).unwrap());
    assert_eq!(review.submodule, Some(ProjectPath::parse("lib").unwrap()));
}

fn comment(id: &str, author: &Actor, minute: u32, replies: Vec<OldComment>) -> OldComment {
    OldComment {
        id: CommentId(id.into()),
        author: author.clone(),
        at: at(minute),
        body: format!("{id} says"),
        resolved: None,
        poke: false,
        replies,
    }
}

fn top(id: &str, minute: u32, resolved: bool, replies: Vec<OldComment>) -> OldComment {
    OldComment {
        resolved: Some(resolved),
        ..comment(id, &hakan(), minute, replies)
    }
}

fn on_lines(round: u32, side: Side, lines: (u32, u32), quote: &str) -> OldAnchor {
    OldAnchor {
        round: Some(round),
        path: Some("f.rs".into()),
        side,
        lines: Some(lines),
        quote: Some(quote.into()),
        origin: None,
    }
}

fn chain(id: &str, anchor: OldAnchor, comments: Vec<OldComment>) -> OldChain {
    OldChain {
        id: ChainId(id.into()),
        anchor,
        comments,
    }
}

/// Two commit rounds (base..a, a..b) and a working-copy round on b, with `chains`
fn with_chains(chains: Vec<OldChain>) -> CodeReview {
    let vcs = vcs();
    let mut old = legacy(
        header(Status::Waiting, Some("base")),
        vec![
            round(1, range("base", "a")),
            round(2, range("a", "b")),
            round(3, RoundKind::Working { base: sha("b") }),
        ],
        chains,
    );
    old.diffs.insert(
        3,
        Patch(
            "diff --git a/f.rs b/f.rs\n--- a/f.rs\n+++ b/f.rs\n@@ -4 +4 @@\n-four\n+FOUR\n".into(),
        ),
    );
    old.resolutions.insert(
        CommentId("c1".into()),
        Resolution {
            by: agent(),
            at: at(45),
        },
    );
    code(convert(&old, &*vcs).unwrap())
}

fn anchor_of(review: &CodeReview, chain: &str) -> Anchor {
    review
        .chains()
        .iter()
        .find(|c| c.id.0 == chain)
        .unwrap_or_else(|| panic!("no chain {chain}"))
        .place
        .anchor
        .clone()
}

fn origin(commit_name: &str, line: u32) -> Anchor {
    Anchor::Line(LineOrigin {
        commit: id(commit_name),
        path: ProjectPath::parse("f.rs").unwrap(),
        line: LineNumber(line),
    })
}

fn live(line: u32, content: &str) -> Anchor {
    Anchor::Live(LivePosition {
        path: ProjectPath::parse("f.rs").unwrap(),
        line: LineNumber(line),
        content: content.into(),
    })
}

/// Each anchor where blame puts its line: a commit round's new side in its commit, its old side where it starts; a
/// working-copy round's new side live, by its text; one recorded already as it was; a line blame can't place live by
/// its quote; a whole file at its side's commit, or as first committed; the review, and a path that isn't one, the
/// whole review
#[test]
fn each_anchor_is_where_blame_puts_its_line_or_live_by_its_text() {
    let file = |round: u32| OldAnchor {
        round: Some(round),
        path: Some("f.rs".into()),
        side: Side::New,
        lines: None,
        quote: None,
        origin: None,
    };
    let review_anchor = OldAnchor::default();
    let not_a_path = OldAnchor {
        path: Some("../x".into()),
        ..on_lines(1, Side::New, (1, 1), "x")
    };
    let recorded = OldAnchor {
        origin: Some(BlameOrigin {
            commit: id("base"),
            path: ProjectPath::parse("f.rs").unwrap(),
            line: std::num::NonZeroU32::new(3).unwrap(),
        }),
        ..on_lines(2, Side::New, (3, 3), "three")
    };
    let first = |id: &str| vec![top(id, 10, false, Vec::new())];
    let review = with_chains(vec![
        chain("t1", on_lines(1, Side::New, (2, 2), "TWO"), first("c1")),
        chain("t2", on_lines(1, Side::Old, (2, 2), "two"), first("c2")),
        chain("t3", on_lines(2, Side::New, (4, 4), "four"), first("c3")),
        chain("t4", on_lines(2, Side::New, (1, 1), "one"), first("c4")),
        chain("t5", on_lines(3, Side::New, (4, 4), "FOUR"), first("c5")),
        chain("t6", on_lines(3, Side::Old, (4, 4), "four"), first("c6")),
        chain(
            "t7",
            on_lines(2, Side::New, (9, 9), "gone\nafter"),
            first("c7"),
        ),
        chain("t8", recorded, first("c8")),
        chain("t9", file(2), first("c9")),
        chain("t10", file(3), first("c10")),
        chain("t11", review_anchor, first("c11")),
        chain("t12", not_a_path, first("c12")),
    ]);
    let cases = [
        ("t1", origin("a", 2)),
        ("t2", origin("base", 2)),
        ("t3", origin("b", 4)),
        ("t4", origin("base", 1)),
        ("t5", live(4, "FOUR")),
        ("t6", origin("b", 4)),
        ("t7", live(9, "gone")),
        ("t8", origin("base", 3)),
        (
            "t9",
            Anchor::File(FileVersion {
                commit: commit("b"),
                path: ProjectPath::parse("f.rs").unwrap(),
            }),
        ),
        (
            "t10",
            Anchor::File(FileVersion {
                commit: commit("base"),
                path: ProjectPath::parse("f.rs").unwrap(),
            }),
        ),
        ("t11", Anchor::Review),
        ("t12", Anchor::Review),
    ];
    for (id, anchor) in cases {
        assert_eq!(anchor_of(&review, id), anchor, "{id}");
    }
    let snippet = |id: &str| {
        review
            .chains()
            .iter()
            .find(|c| c.id.0 == id)
            .unwrap()
            .place
            .snippet
            .as_ref()
            .map(|s| s.text().to_owned())
    };
    assert_eq!(
        snippet("t7").as_deref(),
        Some("gone\nafter"),
        "its quote kept"
    );
    assert_eq!(snippet("t9"), None, "a whole file has none");
}

/// A whole file never committed (a document reviewed whole) is live, at its first line
#[test]
fn a_whole_file_never_committed_is_live() {
    let vcs = vcs();
    let mut old = legacy(
        header(Status::Waiting, None),
        vec![round(1, RoundKind::Files)],
        vec![chain(
            "t1",
            OldAnchor {
                round: Some(1),
                path: Some("docs/plan.md".into()),
                ..OldAnchor::default()
            },
            vec![top("c1", 10, false, Vec::new())],
        )],
    );
    old.diffs.insert(1, Patch(adds("docs/plan.md", "plan")));
    let review = code(convert(&old, &*vcs).unwrap());
    assert_eq!(
        review.chains()[0].place.anchor,
        Anchor::Live(LivePosition {
            path: ProjectPath::parse("docs/plan.md").unwrap(),
            line: LineNumber(1),
            content: String::new(),
        })
    );
}

/// An old chain's every top-level comment is a chain of its own at its anchor, its replies, nested any depth, oldest
/// first; a checked box is resolved by who checked it as the history says, else by the fallback; a poke is a poke,
/// never resolved; a chain naming no round was made in the last round before its first comment
#[test]
fn each_top_level_comment_is_a_chain_with_its_replies_and_its_resolution() {
    let nested = comment(
        "c3",
        &agent(),
        12,
        vec![comment("c5", &hakan(), 14, Vec::new())],
    );
    let poke = OldComment {
        poke: true,
        resolved: None,
        ..comment("c6", &hakan(), 3, Vec::new())
    };
    let review = with_chains(vec![
        chain(
            "t1",
            on_lines(1, Side::New, (2, 2), "TWO"),
            vec![
                top(
                    "c1",
                    10,
                    true,
                    vec![nested, comment("c4", &agent(), 13, Vec::new())],
                ),
                top("c2", 11, true, Vec::new()),
                top("c7", 15, false, Vec::new()),
            ],
        ),
        chain("t2", OldAnchor::default(), vec![poke]),
    ]);
    let ids: Vec<&str> = review.chains().iter().map(|c| c.id.0.as_str()).collect();
    assert_eq!(ids, ["t1", "t1-2", "t1-3", "t2"]);
    let first = &review.chains()[0];
    assert_eq!(first.first.content.id.0, "c1");
    assert_eq!(first.first.content.body.as_str(), "c1 says");
    assert_eq!(first.first.content.state, CommentState::Published);
    let replies: Vec<&str> = first
        .replies
        .iter()
        .map(|c| c.content.id.0.as_str())
        .collect();
    assert_eq!(replies, ["c3", "c4", "c5"], "flattened, oldest first");
    assert_eq!(
        first.resolution,
        Some(Resolution {
            by: agent(),
            at: at(45),
        }),
        "who checked it"
    );
    assert_eq!(
        review.chains()[1].resolution,
        Some(Resolution {
            by: hakan(),
            at: at(50),
        }),
        "the fallback"
    );
    assert_eq!(review.chains()[2].resolution, None, "open");
    assert!(
        review.chains()[..3]
            .iter()
            .all(|c| c.place.anchor == origin("a", 2))
    );
    let poked = &review.chains()[3];
    assert_eq!(poked.first.content.kind, CommentKind::Poke);
    assert_eq!(
        (poked.place.anchor.clone(), poked.resolution.clone()),
        (Anchor::Review, None)
    );
    assert_eq!(
        poked.place.made_in,
        RoundNumber::new(3).unwrap(),
        "after round 3, at minute 3"
    );
    assert_eq!(first.place.made_in, RoundNumber::FIRST);
}

/// A live review: its baseline, a committed line by its origin, a line not committed yet by its quoted text, a whole
/// file at the baseline
#[test]
fn a_live_review_keeps_its_baseline_and_its_lines_by_origin_or_text() {
    let vcs = vcs();
    let committed = OldAnchor {
        round: None,
        origin: Some(BlameOrigin {
            commit: id("a"),
            path: ProjectPath::parse("f.rs").unwrap(),
            line: std::num::NonZeroU32::new(2).unwrap(),
        }),
        ..on_lines(1, Side::New, (2, 2), "TWO")
    };
    let uncommitted = OldAnchor {
        round: None,
        ..on_lines(1, Side::New, (5, 6), "five\nsix")
    };
    let whole = OldAnchor {
        path: Some("f.rs".into()),
        ..OldAnchor::default()
    };
    let old = legacy(
        header(Status::Live, Some("b")),
        Vec::new(),
        vec![
            chain("t1", committed, vec![top("c1", 10, false, Vec::new())]),
            chain("t2", uncommitted, vec![top("c2", 11, false, Vec::new())]),
            chain("t3", whole, vec![top("c3", 12, false, Vec::new())]),
        ],
    );
    let ReviewModel::Live(review) = convert(&old, &*vcs).unwrap() else {
        panic!("a live review");
    };
    assert_eq!(review.baseline, commit("b"));
    assert_eq!(review.identity.reference.0, "CR-7");
    assert_eq!(review.data.status, Status::Live);
    let anchors: Vec<Anchor> = review
        .chains
        .iter()
        .map(|c| c.place.anchor.clone())
        .collect();
    assert_eq!(
        anchors,
        [
            origin("a", 2),
            live(5, "five"),
            Anchor::File(FileVersion {
                commit: commit("b"),
                path: ProjectPath::parse("f.rs").unwrap(),
            }),
        ]
    );
}

#[test]
fn binary_files_are_left_out_of_a_stored_change() {
    let text = adds("a.rs", "a");
    let binary =
        "diff --git a/x.png b/x.png\nindex 1..2 100644\nBinary files a/x.png and b/x.png differ\n";
    let packed = "diff --git a/y.bin b/y.bin\nindex 1..2\nGIT binary patch\nliteral 3\nabc\n";
    assert_eq!(without_binaries(&format!("{binary}{text}{packed}")), text);
    assert_eq!(without_binaries(&text), text);
    assert_eq!(without_binaries(""), "");
}
