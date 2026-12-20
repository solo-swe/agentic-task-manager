//! ADR-018 §4.6, C10 and §11.1: a rewrite found by comparing two ranges or reported by the hook, and applied to the
//! owners and the anchors, on the fake repository. A pair is written as a row, `o1>n1` (paired) or `o2>-` (nothing),
//! and an anchor as `commit:path:line`.
//!
//! Every history starts at `base`, where a.md is the lines 1 to 5. The old branch has `o1` (ATM-1 makes line 2 `two`)
//! and `o2` (ATM-2 makes line 4 `four`). Each case builds the new branch the rewrite left.

use atm_common::{ObjectId, ProjectPath, TaskKey};
use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{
    ChangeKind, CommitPairing, FileChange, FileContent, Hunk, HunkSide, LineCount, LineNumber,
    LineOrigin, MockVersionControl, Similarity,
};

use super::*;

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn path(p: &str) -> ProjectPath {
    ProjectPath::parse(p).unwrap()
}

fn key(k: &str) -> TaskKey {
    TaskKey::parse(k).unwrap()
}

fn origin(at: &str, file: &str, line: u32) -> LineOrigin {
    LineOrigin {
        commit: id(at),
        path: path(file),
        line: LineNumber(line),
    }
}

const NAMES: &[&str] = &["base", "o1", "o2", "o3", "m1", "n1", "n2", "n3", "s", "x"];

fn name(sha: &ObjectId) -> &'static str {
    NAMES.iter().find(|name| id(name) == *sha).unwrap()
}

fn pair_rows(rewrite: &Rewrite) -> Vec<String> {
    rewrite
        .pairs
        .iter()
        .map(|p| {
            let new = p.new.as_ref().map_or("-", |n| name(n.object()));
            format!("{}>{new}", name(p.old.object()))
        })
        .collect()
}

fn anchor_row(anchor: &LineOrigin) -> String {
    format!("{}:{}:{}", name(&anchor.commit), anchor.path, anchor.line.0)
}

/// A commit named `name` on `parent` with `message`, a.md as `a_md`: `HEAD` moves to it.
fn on(repo: &mut FakeRepository, parent: &str, name: &str, message: &str, a_md: &str) {
    repo.head = Some(id(parent));
    repo.commit_on_head(name, message, &[("a.md", Some(a_md.as_bytes()))]);
}

/// `base`, and the old branch `o1`, `o2`.
fn old_history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n4\n5\n"))]);
    on(
        &mut repo,
        "base",
        "o1",
        "feat(ATM-1): two",
        "1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "o1",
        "o2",
        "feat(ATM-2): four",
        "1\ntwo\n3\nfour\n5\n",
    );
    repo
}

fn span(base: &str, head: &str) -> CommitSpan {
    CommitSpan {
        base: commit(base),
        head: commit(head),
    }
}

/// The rewrite of `base..o2` into `base..head`, found by comparing.
fn compared(repo: &FakeRepository, head: &str, owners: &CommitOwners) -> Rewrite {
    let vcs = repo.handle();
    rewrite_map(&span("base", "o2"), &span("base", head), &*vcs, owners).unwrap()
}

/// Where the anchors on o1's line 2 and o2's line 4 are once the rewrite is applied: moved, or kept as they were.
fn anchors_after(rewrite: &Rewrite) -> Vec<String> {
    [origin("o1", "a.md", 2), origin("o2", "a.md", 4)]
        .iter()
        .map(|a| anchor_row(&rewrite.moved(a).unwrap_or_else(|| a.clone())))
        .collect()
}

/// Each case's new branch, built on the old history, and what the comparison pairs and where the anchors go.
struct ComparisonCase {
    name: &'static str,
    build: fn(&mut FakeRepository) -> &'static str,
    pairs: &'static [&'static str],
    anchors: [&'static str; 2],
}

fn rebase_cases() -> [ComparisonCase; 4] {
    [
        ComparisonCase {
            name: "a rebase onto a line put on top: matched by range comparison, every line one down",
            build: |repo| {
                on(repo, "base", "m1", "top", "0\n1\n2\n3\n4\n5\n");
                on(repo, "m1", "n1", "feat(ATM-1): two", "0\n1\ntwo\n3\n4\n5\n");
                on(
                    repo,
                    "n1",
                    "n2",
                    "feat(ATM-2): four",
                    "0\n1\ntwo\n3\nfour\n5\n",
                );
                "n2"
            },
            pairs: &["o1>n1", "o2>n2"],
            anchors: ["n1:a.md:3", "n2:a.md:5"],
        },
        ComparisonCase {
            name: "an amend of the last commit, its line changed again: the line is lost, the other kept",
            build: |repo| {
                on(
                    repo,
                    "o1",
                    "n2",
                    "feat(ATM-2): four",
                    "1\ntwo\n3\nFOUR\n5\n",
                );
                "n2"
            },
            pairs: &["o2>n2"],
            anchors: ["o1:a.md:2", "o2:a.md:4"],
        },
        ComparisonCase {
            name: "an amend that rewords it: matched by its patch, its line where it was",
            build: |repo| {
                on(
                    repo,
                    "o1",
                    "n2",
                    "feat(ATM-2): four, reworded",
                    "1\ntwo\n3\nfour\n5\n",
                );
                "n2"
            },
            pairs: &["o2>n2"],
            anchors: ["o1:a.md:2", "n2:a.md:4"],
        },
        ComparisonCase {
            name: "a rebase that reorders: each matched by its patch",
            build: |repo| {
                on(
                    repo,
                    "base",
                    "n2",
                    "feat(ATM-2): four",
                    "1\n2\n3\nfour\n5\n",
                );
                on(repo, "n2", "n1", "feat(ATM-1): two", "1\ntwo\n3\nfour\n5\n");
                "n1"
            },
            // Listed in the new range's order
            pairs: &["o2>n2", "o1>n1"],
            anchors: ["n1:a.md:2", "n2:a.md:4"],
        },
    ]
}

fn squash_and_drop_cases() -> [ComparisonCase; 3] {
    [
        ComparisonCase {
            name: "both squashed into one commit under ATM-1's subject: o1 by it, ATM-2's o2 to nothing",
            build: |repo| {
                on(
                    repo,
                    "base",
                    "s",
                    "feat(ATM-1): two",
                    "1\ntwo\n3\nfour\nfive\n",
                );
                "s"
            },
            pairs: &["o1>s", "o2>-"],
            anchors: ["s:a.md:2", "o2:a.md:4"],
        },
        ComparisonCase {
            name: "a commit dropped: it maps to nothing, its line lost",
            build: |repo| {
                on(repo, "base", "n1", "feat(ATM-1): two", "1\ntwo\n3\n4\n5\n");
                "n1"
            },
            pairs: &["o1>n1", "o2>-"],
            anchors: ["n1:a.md:2", "o2:a.md:4"],
        },
        ComparisonCase {
            name: "matched by none: another patch, another subject, another task",
            build: |repo| {
                on(repo, "base", "x", "something else", "1\n2\nthree\n4\n5\n");
                "x"
            },
            pairs: &["o1>-", "o2>-"],
            anchors: ["o1:a.md:2", "o2:a.md:4"],
        },
    ]
}

#[test]
fn a_rewrite_found_by_comparing_pairs_each_old_commit_and_moves_its_lines() {
    for case in rebase_cases().into_iter().chain(squash_and_drop_cases()) {
        let mut repo = old_history();
        let head = (case.build)(&mut repo);
        let rewrite = compared(&repo, head, &CommitOwners::default());
        assert_eq!(pair_rows(&rewrite), case.pairs, "{}", case.name);
        assert_eq!(anchors_after(&rewrite), case.anchors, "{}", case.name);
        assert_eq!(
            rewrite.source,
            RewriteSource::Comparison {
                old: span("base", "o2"),
                new: span("base", head)
            },
            "{}",
            case.name
        );
    }
}

#[test]
fn an_old_commit_the_comparison_leaves_goes_to_its_task_s_newest_commit() {
    // o2 squashed with o3 (both ATM-2's) into n2, then n3 another of ATM-2's commits: two candidates, the newest wins
    let mut repo = old_history();
    on(
        &mut repo,
        "o2",
        "o3",
        "feat(ATM-2): five",
        "1\ntwo\n3\nfour\nfive\n",
    );
    on(
        &mut repo,
        "base",
        "n1",
        "feat(ATM-1): two",
        "1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "n1",
        "n2",
        "feat(ATM-2): squashed",
        "1\ntwo\n3\nfour\nfive\n",
    );
    on(
        &mut repo,
        "n2",
        "n3",
        "feat(ATM-2): later",
        "1\ntwo\n3\nfour\nfive\nsix\n",
    );
    let vcs = repo.handle();
    let rewrite = rewrite_map(
        &span("base", "o3"),
        &span("base", "n3"),
        &*vcs,
        &CommitOwners::default(),
    )
    .unwrap();
    assert_eq!(pair_rows(&rewrite), ["o1>n1", "o2>n3", "o3>n3"]);
    assert_eq!(
        rewrite
            .moved(&origin("o2", "a.md", 4))
            .map(|a| anchor_row(&a)),
        Some("n3:a.md:4".to_owned())
    );
}

#[test]
fn the_task_key_comes_from_the_record_where_a_message_names_none() {
    // A hand-made commit's message names no task: atm's record does, on the old commit and the new
    let mut repo = old_history();
    on(&mut repo, "o2", "o3", "more", "1\ntwo\n3\nfour\nfive\n");
    on(
        &mut repo,
        "base",
        "n1",
        "feat(ATM-1): two",
        "1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "n1",
        "s",
        "squashed by hand",
        "1\ntwo\n3\nfour\nfive\n",
    );
    let mut owners = CommitOwners::default();
    owners.record(commit("o2"), key("ATM-2"));
    owners.record(commit("o3"), key("ATM-2"));
    owners.record(commit("s"), key("ATM-2"));
    let vcs = repo.handle();
    let rewrite = rewrite_map(&span("base", "o3"), &span("base", "s"), &*vcs, &owners).unwrap();
    assert_eq!(pair_rows(&rewrite), ["o1>n1", "o2>s", "o3>s"]);
}

#[test]
fn the_hook_s_pairs_are_taken_as_reported() {
    let mut repo = old_history();
    on(&mut repo, "base", "m1", "top", "0\n1\n2\n3\n4\n5\n");
    on(
        &mut repo,
        "m1",
        "n1",
        "feat(ATM-1): two",
        "0\n1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "n1",
        "n2",
        "feat(ATM-2): four",
        "0\n1\ntwo\n3\nfour\n5\n",
    );
    let vcs = repo.handle();
    let reported = |pairs: &[(&str, &str)]| -> Vec<RewrittenCommit> {
        pairs
            .iter()
            .map(|(old, new)| RewrittenCommit {
                old: commit(old),
                new: commit(new),
            })
            .collect()
    };
    let rebase = Rewrite::from_hook(
        HistoryEdit::Rebase,
        &reported(&[("o1", "n1"), ("o2", "n2")]),
        &*vcs,
    )
    .unwrap();
    assert_eq!(pair_rows(&rebase), ["o1>n1", "o2>n2"]);
    assert_eq!(anchors_after(&rebase), ["n1:a.md:3", "n2:a.md:5"]);
    assert_eq!(
        rebase.source,
        RewriteSource::Hook {
            edit: HistoryEdit::Rebase
        }
    );
    assert_eq!(rebase.id().as_str(), format!("{}-{}", id("o2"), id("n2")));
    // A squash: two old commits, one new
    let squash = Rewrite::from_hook(
        HistoryEdit::Rebase,
        &reported(&[("o1", "n2"), ("o2", "n2")]),
        &*vcs,
    )
    .unwrap();
    assert_eq!(pair_rows(&squash), ["o1>n2", "o2>n2"]);
    assert_eq!(anchors_after(&squash), ["n2:a.md:3", "n2:a.md:5"]);
    // An amend
    let amend = Rewrite::from_hook(HistoryEdit::Amend, &reported(&[("o2", "n2")]), &*vcs).unwrap();
    assert_eq!(
        amend.source,
        RewriteSource::Hook {
            edit: HistoryEdit::Amend
        }
    );
    // Nothing reported: refused
    let none = Rewrite::from_hook(HistoryEdit::Rebase, &[], &*vcs).unwrap_err();
    assert!(none.to_string().contains("named no commit"), "{none}");
}

#[test]
fn the_hook_and_the_comparison_agree_or_the_hook_recorded_first_stands() {
    let mut repo = old_history();
    on(
        &mut repo,
        "base",
        "n2",
        "feat(ATM-2): four",
        "1\n2\n3\nfour\n5\n",
    );
    on(
        &mut repo,
        "n2",
        "n1",
        "feat(ATM-1): two",
        "1\ntwo\n3\nfour\n5\n",
    );
    let vcs = repo.handle();
    let compared = compared(&repo, "n1", &CommitOwners::default());
    let hook = |pairs: &[(&str, &str)]| {
        let reported: Vec<RewrittenCommit> = pairs
            .iter()
            .map(|(old, new)| RewrittenCommit {
                old: commit(old),
                new: commit(new),
            })
            .collect();
        Rewrite::from_hook(HistoryEdit::Rebase, &reported, &*vcs).unwrap()
    };
    // Agreeing: the same pairs (each listed in its own order: the comparison's is the new range's), the same lines
    let agreeing = hook(&[("o1", "n1"), ("o2", "n2")]);
    let sorted = |rewrite: &Rewrite| {
        let mut rows = pair_rows(rewrite);
        rows.sort();
        rows
    };
    assert_eq!(sorted(&agreeing), sorted(&compared));
    assert_eq!(anchors_after(&agreeing), anchors_after(&compared));
    // Disagreeing (the hook says o2 became n1): applied first, its answer moves the anchor, and the comparison after
    // it finds nothing left on o2 to move
    let disagreeing = hook(&[("o2", "n1")]);
    let anchor = origin("o2", "a.md", 4);
    let first = disagreeing.moved(&anchor).unwrap();
    assert_eq!(anchor_row(&first), "n1:a.md:4");
    assert_eq!(compared.moved(&first), None);
}

#[test]
fn owners_move_with_their_commits() {
    let mut repo = old_history();
    on(
        &mut repo,
        "base",
        "n1",
        "feat(ATM-1): two",
        "1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "n1",
        "n2",
        "feat(ATM-2): four",
        "1\ntwo\n3\nfour\n5\n",
    );
    let vcs = repo.handle();
    let rewrite = compared(&repo, "n2", &CommitOwners::default());
    let mut owners = CommitOwners::default();
    owners.record(commit("o1"), key("ATM-7"));
    rewrite.apply_to_owners(&mut owners);
    // A recorded commit's task goes to its new commit; one never recorded leaves its new one to its message (C14)
    assert_eq!(owners.recorded(&commit("n1")), Some(&key("ATM-7")));
    assert_eq!(owners.recorded(&commit("n2")), None);
    assert_eq!(owners.task_of(&commit("n2"), &*vcs), Some(key("ATM-2")));
    // Applied twice, the same as once
    let once = owners.clone();
    rewrite.apply_to_owners(&mut owners);
    assert_eq!(owners, once);
}

#[test]
fn a_squash_of_two_tasks_commits_keeps_the_first_task_or_the_one_recorded() {
    let pairs = |new: &str| Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Rebase,
        },
        pairs: ["o1", "o2"]
            .iter()
            .map(|old| CommitPair {
                old: commit(old),
                new: Some(commit(new)),
                line_moves: LineMoves::default(),
            })
            .collect(),
    };
    let mut owners = CommitOwners::default();
    owners.record(commit("o1"), key("ATM-1"));
    owners.record(commit("o2"), key("ATM-2"));
    pairs("s").apply_to_owners(&mut owners);
    assert_eq!(owners.recorded(&commit("s")), Some(&key("ATM-1")));
    // A new commit recorded already keeps its own (C15: atm commits for one task)
    owners.record(commit("n1"), key("ATM-3"));
    pairs("n1").apply_to_owners(&mut owners);
    assert_eq!(owners.recorded(&commit("n1")), Some(&key("ATM-3")));
}

#[test]
fn anchors_applied_twice_move_once_and_others_are_left_alone() {
    let mut repo = old_history();
    on(&mut repo, "base", "m1", "top", "0\n1\n2\n3\n4\n5\n");
    on(
        &mut repo,
        "m1",
        "n1",
        "feat(ATM-1): two",
        "0\n1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "n1",
        "n2",
        "feat(ATM-2): four",
        "0\n1\ntwo\n3\nfour\n5\n",
    );
    let rewrite = compared(&repo, "n2", &CommitOwners::default());
    let moved = rewrite.moved(&origin("o1", "a.md", 2)).unwrap();
    assert_eq!(rewrite.moved(&moved), None);
    // A line on a commit the rewrite didn't touch (the baseline's), and an old chain's round anchor, which a line
    // origin never is (C17), stay where they are
    assert_eq!(rewrite.moved(&origin("base", "a.md", 1)), None);
    // A line of a file the rewrite didn't change, on a rewritten commit: the same line
    assert_eq!(
        rewrite
            .moved(&origin("o1", "b.md", 3))
            .map(|a| anchor_row(&a)),
        Some("n1:b.md:3".to_owned())
    );
}

#[test]
fn a_rewrite_is_named_by_its_old_and_new_heads() {
    let compared = Rewrite {
        source: RewriteSource::Comparison {
            old: span("base", "o2"),
            new: span("base", "n2"),
        },
        pairs: Vec::new(),
    };
    assert_eq!(compared.id().as_str(), format!("{}-{}", id("o2"), id("n2")));
    // The hook's last pair, mapping to nothing: its new head unsaid
    let dropped = Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Rebase,
        },
        pairs: vec![CommitPair {
            old: commit("o2"),
            new: None,
            line_moves: LineMoves::default(),
        }],
    };
    assert_eq!(dropped.id().as_str(), format!("{}-", id("o2")));
    let empty = Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Amend,
        },
        pairs: Vec::new(),
    };
    assert_eq!(empty.id().as_str(), "-");
}

#[test]
fn a_rewrite_is_kept_as_written_and_read_back_the_same() {
    let mut repo = old_history();
    on(&mut repo, "base", "m1", "top", "0\n1\n2\n3\n4\n5\n");
    on(
        &mut repo,
        "m1",
        "n1",
        "feat(ATM-1): two",
        "0\n1\ntwo\n3\n4\n5\n",
    );
    on(
        &mut repo,
        "n1",
        "n2",
        "feat(ATM-2): four",
        "0\n1\ntwo\n3\nfour\n5\n",
    );
    let rewrite = compared(&repo, "n2", &CommitOwners::default());
    let written = serde_json::to_string(&rewrite).unwrap();
    assert!(written.contains("\"source\":\"comparison\""), "{written}");
    let read: Rewrite = serde_json::from_str(&written).unwrap();
    assert_eq!(read, rewrite);
}

/// A file and a line in it.
type LineAt = (&'static str, u32);

fn side(start: u32, count: u32) -> HunkSide {
    HunkSide {
        start: LineNumber(start),
        count: LineCount(count),
    }
}

fn hunk(old: HunkSide, new: HunkSide) -> Hunk {
    Hunk {
        old,
        new,
        lines: Vec::new(),
    }
}

fn change(kind: ChangeKind, content: FileContent) -> FileChange {
    FileChange { kind, content }
}

#[test]
fn a_line_is_placed_through_the_diff_between_the_two_commits() {
    // a.md: line 3 replaced by two lines, three lines put after line 6; c.md renamed to d.md, its line 1 removed;
    // e.md renamed alone; b.md deleted; f.bin binary; g.md added
    let moves = LineMoves::between(&[
        change(
            ChangeKind::Modified { path: path("a.md") },
            FileContent::Text(vec![
                hunk(side(3, 1), side(3, 2)),
                hunk(side(6, 0), side(8, 3)),
            ]),
        ),
        change(
            ChangeKind::Deleted { path: path("b.md") },
            FileContent::Text(vec![hunk(side(1, 4), side(0, 0))]),
        ),
        change(
            ChangeKind::Renamed {
                from: path("c.md"),
                to: path("d.md"),
                similarity: Similarity::DEFAULT,
            },
            FileContent::Text(vec![hunk(side(1, 1), side(0, 0))]),
        ),
        change(
            ChangeKind::Renamed {
                from: path("e.md"),
                to: path("e2.md"),
                similarity: Similarity::DEFAULT,
            },
            FileContent::Text(Vec::new()),
        ),
        change(
            ChangeKind::Modified {
                path: path("f.bin"),
            },
            FileContent::Binary(None),
        ),
        change(
            ChangeKind::Added { path: path("g.md") },
            FileContent::Text(vec![hunk(side(0, 0), side(1, 2))]),
        ),
    ]);
    // A line of the old commit, and where it is in the new one (none: lost)
    let cases: &[(&str, u32, Option<LineAt>)] = &[
        ("a.md", 1, Some(("a.md", 1))),  // above every change
        ("a.md", 2, Some(("a.md", 2))),  // just above the replaced line
        ("a.md", 3, None),               // the line replaced
        ("a.md", 4, Some(("a.md", 5))),  // below it: one more line above
        ("a.md", 6, Some(("a.md", 7))),  // the line the three are put after: it stays above them
        ("a.md", 7, Some(("a.md", 11))), // below the three
        ("b.md", 2, None),               // its file deleted
        ("c.md", 1, None),               // removed as the file moved
        ("c.md", 2, Some(("d.md", 1))),  // moved with its file, one line up
        ("e.md", 9, Some(("e2.md", 9))), // renamed only: the same line
        ("f.bin", 1, None),              // a binary file: no line to follow
        ("h.md", 4, Some(("h.md", 4))),  // a file the diff doesn't list: the same in both
        ("g.md", 1, Some(("g.md", 1))), // added by the rewrite: the old commit had no such file, nothing moves it
    ];
    for (file, line, placed) in cases {
        let got = moves.place(&path(file), LineNumber(*line));
        let want = placed.map(|(to, at)| (path(to), LineNumber(at)));
        assert_eq!(got, want, "{file}:{line}");
    }
}

#[test]
fn a_file_added_at_the_start_of_the_diff_has_lines_put_after_line_0() {
    // Lines put at a file's top (after line 0) move every line down
    let moves = LineMoves::between(&[change(
        ChangeKind::Modified { path: path("a.md") },
        FileContent::Text(vec![hunk(side(0, 0), side(1, 2))]),
    )]);
    assert_eq!(
        moves.place(&path("a.md"), LineNumber(1)),
        Some((path("a.md"), LineNumber(3)))
    );
}

#[test]
fn version_control_s_failures_are_the_rewrite_s() {
    let refused = || atm_common::Error::failed("git failed");
    // The new range can't be listed
    let mut vcs = MockVersionControl::new();
    vcs.expect_commits_between()
        .returning(move |_, _| Err(refused()));
    let err = rewrite_map(
        &span("base", "o2"),
        &span("base", "n2"),
        &vcs,
        &CommitOwners::default(),
    );
    assert!(err.is_err());
    // The ranges can't be compared
    let mut vcs = MockVersionControl::new();
    vcs.expect_commits_between()
        .returning(|_, _| Ok(Vec::new()));
    vcs.expect_compare_ranges()
        .returning(move |_, _| Err(refused()));
    let err = rewrite_map(
        &span("base", "o2"),
        &span("base", "n2"),
        &vcs,
        &CommitOwners::default(),
    );
    assert!(err.is_err());
    // A pair's two commits can't be diffed: by the comparison, by the task key, by the hook
    let mut vcs = MockVersionControl::new();
    vcs.expect_commits_between()
        .returning(|_, _| Ok(vec![(id("n2"), "feat(ATM-2): four".to_owned())]));
    vcs.expect_compare_ranges().returning(|_, _| {
        Ok(vec![
            CommitPairing::Dropped { old: id("o2") },
            CommitPairing::Added { new: id("n2") },
        ])
    });
    vcs.expect_message()
        .returning(|_| Ok("feat(ATM-2): four".to_owned()));
    vcs.expect_file_changes()
        .returning(move |_, _, _| Err(refused()));
    let err = rewrite_map(
        &span("base", "o2"),
        &span("base", "n2"),
        &vcs,
        &CommitOwners::default(),
    );
    assert!(err.is_err());
    let mut vcs = MockVersionControl::new();
    vcs.expect_commits_between()
        .returning(|_, _| Ok(Vec::new()));
    vcs.expect_compare_ranges().returning(|_, _| {
        Ok(vec![CommitPairing::Same {
            old: id("o1"),
            new: id("n1"),
        }])
    });
    vcs.expect_file_changes()
        .returning(move |_, _, _| Err(refused()));
    let err = rewrite_map(
        &span("base", "o2"),
        &span("base", "n2"),
        &vcs,
        &CommitOwners::default(),
    );
    assert!(err.is_err());
    let reported = [RewrittenCommit {
        old: commit("o1"),
        new: commit("n1"),
    }];
    assert!(Rewrite::from_hook(HistoryEdit::Amend, &reported, &vcs).is_err());
}
