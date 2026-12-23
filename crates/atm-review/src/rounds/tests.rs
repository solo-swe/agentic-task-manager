//! The rounds' unit tests: reading hunks and following anchors, on values, and the rules on a fake repository
//! (`repository`). Rounds made from repositories, through git, are `integration_tests`.

use atm_common::review::Patch;
use atm_common::{Actor, Instant, ObjectId, ProjectPath};
use atm_vcs::{LineNumber, LineOrigin};

use super::{Hunk, Placement, follow, hunks};
use crate::code_review::test_support::{identity, waiting_data};
use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CodeVersion, CommitCodeVersion, CommitId, DiffCodeVersion,
    Increment, Markdown, Round, RoundContent, RoundNumber, Snippet,
};

mod repository;
mod scenarios;

/// The fake repository's commit `name`.
pub(super) fn object(name: &str) -> ObjectId {
    ObjectId::parse(atm_vcs::fake::id(name).as_ref()).unwrap()
}

/// A round at the fake repository's commit `name`.
pub(super) fn at_commit(name: &str) -> Box<dyn CodeVersion> {
    at_object(&object(name))
}

/// A round at the commit `commit`.
pub(super) fn at_object(commit: &ObjectId) -> Box<dyn CodeVersion> {
    Box::new(CommitCodeVersion {
        commit: CommitId::new(commit.clone()),
    })
}

/// A round from before rounds were commits: `patch` stored on the commit `base` (the working copy's change), or on no
/// files (files reviewed whole); its binary files left out, as a stored change has none.
pub(super) fn stored(base: Option<&ObjectId>, patch: &Patch) -> Box<dyn CodeVersion> {
    Box::new(DiffCodeVersion {
        base: base.cloned().map(CommitId::new),
        patch: Patch(crate::folder::convert::without_binaries(&patch.0)),
    })
}

/// The change a round stores (none for a commit round's, which stores none).
pub(super) fn patch_of(round: &Increment) -> String {
    round
        .version
        .as_any()
        .downcast_ref::<DiffCodeVersion>()
        .map(|v| v.patch.0.clone())
        .unwrap_or_default()
}

/// The version `round` is, as a store reads it back: a stored change without its binary files.
pub(super) fn read_back(round: &Increment) -> Box<dyn CodeVersion> {
    match round.version.as_any().downcast_ref::<DiffCodeVersion>() {
        Some(diff) => stored(diff.base.as_ref().map(CommitId::object), &diff.patch),
        None => round.version.clone(),
    }
}

/// A code review starting at `baseline`, its rounds `versions`, in order, by an agent.
pub(super) fn code_review(
    baseline: Box<dyn CodeVersion>,
    versions: Vec<Box<dyn CodeVersion>>,
) -> CodeReview {
    let mut review =
        CodeReview::starting_at(identity("CR-1"), waiting_data(), Vec::new(), baseline);
    for version in versions {
        let number = review.next_round();
        review
            .restore_round(Round {
                content: RoundContent {
                    number,
                    version,
                    note: Markdown::new(""),
                    by: Actor::from("claude:A"),
                },
                at: Instant::EPOCH,
            })
            .unwrap();
    }
    review
}

/// A code review starting at the commit `baseline`, its rounds at the commits `rounds`.
pub(super) fn commit_review(baseline: &str, rounds: &[&str]) -> CodeReview {
    code_review(
        at_commit(baseline),
        rounds.iter().map(|name| at_commit(name)).collect(),
    )
}

/// The place of a chain made on round `made_in`, on line `line` of `path`, which held `quote`.
pub(super) fn chain_place(made_in: u32, path: &str, line: u32, quote: &str) -> ChainPlace {
    ChainPlace {
        anchor: Anchor::Line(LineOrigin {
            commit: object("origin"),
            path: ProjectPath::parse(path).unwrap(),
            line: LineNumber(line),
        }),
        made_in: RoundNumber::new(made_in).unwrap(),
        snippet: Some(Snippet::new(quote)),
    }
}

/// A hunk that replaces `old_len` lines with `new_len` (or inserts, with no old lines).
fn hunk(old_start: u32, old_len: u32, new_start: u32, new_len: u32) -> Hunk {
    let count = |n: u32| usize::try_from(n).unwrap();
    Hunk {
        old_start,
        old_len,
        new_start,
        new_len,
        ops: "-".repeat(count(old_len)) + &"+".repeat(count(new_len)),
    }
}

#[test]
fn hunks_are_read_from_a_patch_with_their_lines_marks() {
    let patch = "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -3,2 +3,3 @@ fn x\n a\n+b\n c\n@@ -10 +11 @@\n-c\n+d\n\
                     diff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1 +1 @@\n-x\n+y\n";
    let read = hunks(patch);
    let summary: Vec<(u32, u32, u32, u32, &str)> = read
        .iter()
        .map(|h| {
            (
                h.old_start,
                h.old_len,
                h.new_start,
                h.new_len,
                h.ops.as_str(),
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (3, 2, 3, 3, " + "),
            (10, 1, 11, 1, "-+"),
            (1, 1, 1, 1, "-+")
        ]
    );
}

#[test]
fn lines_no_change_touches_move_with_the_lines_added_above_them() {
    // Two lines added at the top, one taken out after the anchor
    let changed = [hunk(1, 0, 1, 2), hunk(30, 1, 32, 0)];
    assert_eq!(
        follow((10, 12), Some("x"), &changed, Some(""), 1),
        Placement::At((12, 14))
    );
    assert_eq!(
        follow((10, 12), None, &[], Some(""), 1),
        Placement::At((10, 12))
    );
    // Lines inserted right after the anchor's last line leave it where it is
    assert_eq!(
        follow((10, 12), None, &[hunk(12, 0, 13, 3)], Some(""), 1),
        Placement::At((10, 12))
    );
}

#[test]
fn a_files_status_is_added_deleted_renamed_from_or_else_modified() {
    use crate::model::FileStatus;
    let changed = |status: char, from: Option<&str>| atm_vcs::ChangedFile {
        path: format!("{status}.rs"),
        status,
        from: from.map(String::from),
        binary: status == 'A',
    };
    let read = super::file_changes(vec![
        changed('A', None),
        changed('D', None),
        changed('R', Some("old.rs")),
        changed('M', None),
        // A rename without its old path, a type change, a copy: modified
        changed('R', None),
        changed('T', None),
        changed('C', Some("src.rs")),
    ]);
    let statuses: Vec<FileStatus> = read.iter().map(|f| f.status.clone()).collect();
    assert_eq!(
        statuses,
        [
            FileStatus::Added,
            FileStatus::Deleted,
            FileStatus::Renamed {
                from: "old.rs".into()
            },
            FileStatus::Modified,
            FileStatus::Modified,
            FileStatus::Modified,
            FileStatus::Modified,
        ]
    );
    assert_eq!((read[0].path.as_str(), read[0].binary), ("A.rs", true));
    assert!(!read[1].binary);
}

#[test]
fn a_hunk_header_without_lengths_is_one_line_and_what_isnt_a_hunks_line_is_left_out() {
    assert_eq!(hunks(""), Vec::<Hunk>::new());
    // A new file without a last line end, then a file deleted: the file headers and git's note aren't lines
    let patch = "diff --git a/a b/a\nnew file mode 100644\n--- /dev/null\n+++ b/a\n@@ -0,0 +1,2 @@\n+x\n+y\n\
                     \\ No newline at end of file\ndiff --git a/b b/b\ndeleted file mode 100644\n--- a/b\n+++ /dev/null\n\
                     @@ -1 +0,0 @@\n-z\n";
    let read: Vec<(u32, u32, u32, u32, String)> = hunks(patch)
        .into_iter()
        .map(|h| (h.old_start, h.old_len, h.new_start, h.new_len, h.ops))
        .collect();
    assert_eq!(read, [(0, 0, 1, 2, "++".into()), (1, 1, 0, 0, "-".into())]);
    // A header that can't be read is no hunk
    for patch in [
        "@@ -x +1 @@\n+a\n",
        "@@ -1 1 @@\n+a\n",
        // A binary file's diff has no hunks
        "diff --git a/i.png b/i.png\nBinary files a/i.png and b/i.png differ\n",
    ] {
        assert_eq!(hunks(patch), Vec::<Hunk>::new(), "{patch}");
    }
}

/// A line inside a hunk is followed through its context lines, those removed and those added before it; one past the
/// lines a hunk holds (a header longer than its lines) counts as removed, the new text going on after them
#[test]
fn a_line_inside_a_hunk_is_followed_through_its_lines() {
    use super::{LineMapping, map_line};
    let hunk = Hunk {
        old_start: 10,
        old_len: 3,
        new_start: 10,
        new_len: 3,
        ops: " +- ".into(),
    };
    assert_eq!(
        map_line(std::slice::from_ref(&hunk), 10),
        LineMapping::Kept(10)
    );
    assert_eq!(
        map_line(std::slice::from_ref(&hunk), 11),
        LineMapping::Removed(12)
    );
    assert_eq!(
        map_line(std::slice::from_ref(&hunk), 12),
        LineMapping::Kept(12)
    );
    let short = Hunk {
        ops: " ".into(),
        ..hunk
    };
    assert_eq!(map_line(&[short], 12), LineMapping::Removed(11));
}

/// ATM-725: a comment is in a view when it was made on a round the view's increment holds
#[test]
fn a_comment_is_in_the_view_of_the_rounds_it_spans() {
    use super::{RoundStart, in_view};
    assert!(in_view(RoundStart::Base, 3, 1));
    assert!(in_view(RoundStart::Base, 3, 3));
    assert!(!in_view(RoundStart::Base, 3, 4), "made on a later round");
    assert!(in_view(RoundStart::Round(1), 3, 2));
    assert!(!in_view(RoundStart::Round(1), 3, 1), "made on round M");
}

#[test]
fn lines_removed_above_move_the_anchor_up_and_a_change_below_leaves_it() {
    assert_eq!(
        follow((10, 12), None, &[hunk(1, 3, 1, 0)], Some(""), 1),
        Placement::At((7, 9))
    );
    assert_eq!(
        follow((10, 12), None, &[hunk(20, 2, 20, 5)], Some(""), 1),
        Placement::At((10, 12))
    );
    // Lines inserted after line 10 move line 11, not line 10
    assert_eq!(
        follow((10, 10), None, &[hunk(10, 0, 11, 2)], Some(""), 1),
        Placement::At((10, 10))
    );
    assert_eq!(
        follow((11, 11), None, &[hunk(10, 0, 11, 2)], Some(""), 1),
        Placement::At((13, 13))
    );
}

/// ATM-670 (audit R4): a reversed range (a hand-edited comments.md, or one from before the rule) panicked the page
#[test]
fn a_reversed_range_is_followed_as_its_ends_in_order_never_a_panic() {
    assert_eq!(
        follow((12, 10), None, &[hunk(1, 3, 1, 0)], Some(""), 1),
        follow((10, 12), None, &[hunk(1, 3, 1, 0)], Some(""), 1)
    );
    assert_eq!(
        follow((5, 3), None, &[], Some(""), 1),
        Placement::At((3, 5))
    );
}

#[test]
fn an_anchor_whose_lines_were_removed_drifts_unless_its_quote_is_found_again() {
    // Lines 3 and 4 removed
    let removed = [hunk(3, 2, 2, 0)];
    assert_eq!(
        follow((3, 4), None, &removed, Some("a\nb\n"), 1),
        Placement::Drifted {
            last: (2, 2),
            made_on: 1,
            lines: (3, 4)
        }
    );
    // Moved further down the file: found where it went
    let moved = "a\nb\nc\nd\ne\nf\nfn moved() {}\n";
    assert_eq!(
        follow(
            (3, 3),
            Some("fn moved() {}"),
            &[hunk(3, 1, 2, 0)],
            Some(moved),
            1
        ),
        Placement::At((7, 7))
    );
}

#[test]
fn a_quote_is_found_nearest_its_last_place_with_its_indentation_ignored() {
    // On lines 2 and 9: the one nearer line 8
    let twice = "x\ntarget\nx\nx\nx\nx\nx\nx\ntarget\n";
    assert_eq!(
        follow((8, 8), Some("target"), &[hunk(8, 1, 8, 1)], Some(twice), 1),
        Placement::At((9, 9))
    );
    // Lines indented again: the same lines
    let reindented = "fn a() {\n        let x = 1;\n        let y = 2;\n}\n";
    assert_eq!(
        follow(
            (2, 3),
            Some("    let x = 1;\n    let y = 2;"),
            &[hunk(2, 2, 2, 2)],
            Some(reindented),
            1
        ),
        Placement::At((2, 3))
    );
    // Several lines are found only together, never by a part of one; a blank quote finds nothing
    let drifted = Placement::Drifted {
        last: (2, 2),
        made_on: 1,
        lines: (2, 3),
    };
    for quote in ["let x = 1;\nlet z = 3;", "x = 1;\ny = 2;", " \n\n"] {
        assert_eq!(
            follow(
                (2, 3),
                Some(quote),
                &[hunk(2, 2, 2, 2)],
                Some(reindented),
                1
            ),
            drifted,
            "{quote:?}"
        );
    }
}

#[test]
fn a_chain_about_the_review_or_a_whole_file_or_on_the_round_shown_isnt_moved() {
    use super::{RoundTrees, compare, place};
    use crate::code_review::FileVersion;

    let review = code_review(
        stored(None, &Patch::default()),
        vec![stored(None, &Patch::default())],
    );
    let trees = RoundTrees::new(&review);
    // None of these asks the repository: a mock with nothing expected fails any call
    let vcs = atm_vcs::Vcs::new(std::sync::Arc::new(atm_vcs::MockVersionControl::new()));
    let about = |anchor| ChainPlace {
        anchor,
        made_in: RoundNumber::FIRST,
        snippet: None,
    };
    let whole_file = Anchor::File(FileVersion {
        commit: CommitId::new(object("a")),
        path: ProjectPath::parse("a.rs").unwrap(),
    });
    let on_lines = ChainPlace {
        snippet: Some(Snippet::new("4\n5\n6")),
        ..chain_place(1, "a.rs", 4, "")
    };
    for (at, to, placed) in [
        (about(Anchor::Review), 3, Placement::Whole),
        (about(whole_file), 3, Placement::Whole),
        (on_lines.clone(), 1, Placement::At((4, 6))),
    ] {
        assert_eq!(place(&vcs, &trees, &at, 1, to).unwrap(), placed);
    }
    // A round the review hasn't
    assert!(matches!(
        place(&vcs, &trees, &on_lines, 1, 2),
        Err(atm_common::Error::NotFound(_))
    ));
    assert!(matches!(
        compare(&vcs, &trees, 1, 2),
        Err(atm_common::Error::NotFound(_))
    ));
}

#[test]
fn lines_inserted_inside_the_anchor_change_it() {
    let new_text = "a\nb\nnew\nc\n";
    assert_eq!(
        follow(
            (1, 3),
            Some("a\nb\nc"),
            &[hunk(2, 0, 3, 1)],
            Some(new_text),
            1
        ),
        Placement::Drifted {
            last: (1, 4),
            made_on: 1,
            lines: (1, 3)
        }
    );
}

#[test]
fn a_changed_part_finds_its_quote_again_or_drifts() {
    let new_text = "fn a() {}\n\nfn shell() {\n    let shell = shell_pid();\n}\n";
    // The line was rewritten, the function's first line kept: found by the quote
    let rewritten = [hunk(3, 2, 3, 3)];
    assert_eq!(
        follow((3, 3), Some("fn shell() {"), &rewritten, Some(new_text), 1),
        Placement::At((3, 3))
    );
    // A selection from the rendered view: a line holding it
    assert_eq!(
        follow((4, 4), Some("shell_pid"), &rewritten, Some(new_text), 1),
        Placement::At((4, 4))
    );
    // Its quote is gone: drifted, at its last place, with where it was made
    // (shown where the replacement starts)
    assert_eq!(
        follow(
            (4, 4),
            Some("let shell = 0;"),
            &rewritten,
            Some(new_text),
            1
        ),
        Placement::Drifted {
            last: (3, 3),
            made_on: 1,
            lines: (4, 4)
        }
    );
    // The file is gone
    assert_eq!(
        follow((4, 4), Some("x"), &[], None, 2),
        Placement::Drifted {
            last: (4, 4),
            made_on: 2,
            lines: (4, 4)
        }
    );
}
