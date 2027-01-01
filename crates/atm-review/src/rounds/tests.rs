use atm_common::review::Patch;
use atm_common::{Actor, Instant, ObjectId, ProjectPath};
use atm_vcs::{LineNumber, LineOrigin};

use super::{AnchorText, FileStep, Hunk, Placement, StepFile, follow, hunks};
use crate::code_review::test_support::{identity, waiting_data};
use crate::code_review::{
    Anchor, ChainPlace, CodeReview, CodeVersion, CommitCodeVersion, CommitId, DiffCodeVersion,
    Increment, Markdown, Round, RoundContent, RoundNumber, Snippet,
};

mod repository;
mod scenarios;

pub(super) fn object(name: &str) -> ObjectId {
    ObjectId::parse(atm_vcs::fake::id(name).as_ref()).unwrap()
}

pub(super) fn at_commit(name: &str) -> Box<dyn CodeVersion> {
    at_object(&object(name))
}

pub(super) fn at_object(commit: &ObjectId) -> Box<dyn CodeVersion> {
    Box::new(CommitCodeVersion {
        commit: CommitId::new(commit.clone()),
    })
}

pub(super) fn stored(base: Option<&ObjectId>, patch: &Patch) -> Box<dyn CodeVersion> {
    Box::new(DiffCodeVersion {
        base: base.cloned().map(CommitId::new),
        patch: Patch(crate::folder::convert::without_binaries(&patch.0)),
    })
}

pub(super) fn patch_of(round: &Increment) -> String {
    round
        .version
        .as_any()
        .downcast_ref::<DiffCodeVersion>()
        .map(|v| v.patch.0.clone())
        .unwrap_or_default()
}

pub(super) fn read_back(round: &Increment) -> Box<dyn CodeVersion> {
    match round.version.as_any().downcast_ref::<DiffCodeVersion>() {
        Some(diff) => stored(diff.base.as_ref().map(CommitId::object), &diff.patch),
        None => round.version.clone(),
    }
}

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

pub(super) fn commit_review(baseline: &str, rounds: &[&str]) -> CodeReview {
    code_review(
        at_commit(baseline),
        rounds.iter().map(|name| at_commit(name)).collect(),
    )
}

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

fn follow_steps(
    lines: (u32, u32),
    anchor: AnchorText,
    steps: &[(Vec<Hunk>, Option<&str>)],
    made_on: u32,
) -> Placement {
    let files: Vec<FileStep> = steps
        .iter()
        .map(|(hunks, text)| FileStep {
            hunks: hunks.clone(),
            file: if text.is_some() {
                StepFile::There
            } else {
                StepFile::Gone
            },
        })
        .collect();
    follow(
        lines,
        anchor,
        &files,
        |index| steps[index].1.map(std::sync::Arc::from),
        made_on,
    )
}

fn follow_one(
    lines: (u32, u32),
    quote: Option<&str>,
    hunks: &[Hunk],
    text: Option<&str>,
    made_on: u32,
) -> Placement {
    let anchor = AnchorText { lines: None, quote };
    follow_steps(lines, anchor, &[(hunks.to_vec(), text)], made_on)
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
    let changed = [hunk(1, 0, 1, 2), hunk(30, 1, 32, 0)];
    assert_eq!(
        follow_one((10, 12), Some("x"), &changed, Some(""), 1),
        Placement::At((12, 14))
    );
    assert_eq!(
        follow_one((10, 12), None, &[], Some(""), 1),
        Placement::At((10, 12))
    );
    assert_eq!(
        follow_one((10, 12), None, &[hunk(12, 0, 13, 3)], Some(""), 1),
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
    let patch = "diff --git a/a b/a\nnew file mode 100644\n--- /dev/null\n+++ b/a\n@@ -0,0 +1,2 @@\n+x\n+y\n\
                     \\ No newline at end of file\ndiff --git a/b b/b\ndeleted file mode 100644\n--- a/b\n+++ /dev/null\n\
                     @@ -1 +0,0 @@\n-z\n";
    let read: Vec<(u32, u32, u32, u32, String)> = hunks(patch)
        .into_iter()
        .map(|h| (h.old_start, h.old_len, h.new_start, h.new_len, h.ops))
        .collect();
    assert_eq!(read, [(0, 0, 1, 2, "++".into()), (1, 1, 0, 0, "-".into())]);
    for patch in [
        "@@ -x +1 @@\n+a\n",
        "@@ -1 1 @@\n+a\n",
        "diff --git a/i.png b/i.png\nBinary files a/i.png and b/i.png differ\n",
    ] {
        assert_eq!(hunks(patch), Vec::<Hunk>::new(), "{patch}");
    }
}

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
        follow_one((10, 12), None, &[hunk(1, 3, 1, 0)], Some(""), 1),
        Placement::At((7, 9))
    );
    assert_eq!(
        follow_one((10, 12), None, &[hunk(20, 2, 20, 5)], Some(""), 1),
        Placement::At((10, 12))
    );
    assert_eq!(
        follow_one((10, 10), None, &[hunk(10, 0, 11, 2)], Some(""), 1),
        Placement::At((10, 10))
    );
    assert_eq!(
        follow_one((11, 11), None, &[hunk(10, 0, 11, 2)], Some(""), 1),
        Placement::At((13, 13))
    );
}

#[test]
fn a_reversed_range_is_followed_as_its_ends_in_order_never_a_panic() {
    assert_eq!(
        follow_one((12, 10), None, &[hunk(1, 3, 1, 0)], Some(""), 1),
        follow_one((10, 12), None, &[hunk(1, 3, 1, 0)], Some(""), 1)
    );
    assert_eq!(
        follow_one((5, 3), None, &[], Some(""), 1),
        Placement::At((3, 5))
    );
}

#[test]
fn an_anchor_whose_lines_were_removed_drifts_unless_its_quote_is_found_again() {
    let removed = [hunk(3, 2, 2, 0)];
    assert_eq!(
        follow_one((3, 4), None, &removed, Some("a\nb\n"), 1),
        Placement::Drifted {
            last: Some((2, 2)),
            made_on: 1,
            lines: (3, 4)
        }
    );
    let moved = "a\nb\nc\nd\ne\nf\nfn moved() {}\n";
    assert_eq!(
        follow_one(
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
fn lines_removed_with_nothing_in_their_place_are_found_again_by_their_quote_nearest_where_they_were_its_indentation_ignored()
 {
    let twice = "x\ntarget\nx\nx\nx\nx\nx\nx\ntarget\n";
    assert_eq!(
        follow_one((8, 8), Some("target"), &[hunk(8, 1, 7, 0)], Some(twice), 1),
        Placement::At((9, 9))
    );
    let reindented = "fn a() {\n        let x = 1;\n        let y = 2;\n}\n";
    assert_eq!(
        follow_one(
            (2, 3),
            Some("    let x = 1;\n    let y = 2;"),
            &[hunk(2, 2, 1, 0)],
            Some(reindented),
            1
        ),
        Placement::At((2, 3))
    );
    let drifted = Placement::Drifted {
        last: Some((1, 1)),
        made_on: 1,
        lines: (2, 3),
    };
    for quote in ["let x = 1;\nlet z = 3;", "x = 1;\ny = 2;", " \n\n"] {
        assert_eq!(
            follow_one(
                (2, 3),
                Some(quote),
                &[hunk(2, 2, 1, 0)],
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
        assert_eq!(place(&vcs, &trees, at.lines(), 1, to).unwrap(), placed);
    }
    assert!(matches!(
        place(&vcs, &trees, on_lines.lines(), 1, 2),
        Err(atm_common::Error::NotFound(_))
    ));
    assert!(matches!(
        compare(&vcs, &trees, 1, 2),
        Err(atm_common::Error::NotFound(_))
    ));
}

#[test]
fn lines_inserted_inside_the_anchor_widen_it() {
    assert_eq!(
        follow_one(
            (1, 3),
            Some("a\nb\nc"),
            &[hunk(2, 0, 3, 1)],
            Some("a\nb\nnew\nc\n"),
            1
        ),
        Placement::At((1, 4))
    );
}

#[test]
fn a_rewritten_line_whose_quote_is_still_whole_is_followed_to_it_else_drifts_to_the_line_in_its_place()
 {
    let new_text = "fn a() {}\n\nfn shell() {\n    let shell = shell_pid();\n}\n";
    let rewritten = [hunk(3, 2, 3, 3)];
    let changed = |now| Placement::Drifted {
        last: Some(now),
        made_on: 1,
        lines: (4, 4),
    };
    assert_eq!(
        follow_one((3, 3), Some("fn shell() {"), &rewritten, Some(new_text), 1),
        Placement::At((3, 3))
    );
    for quote in ["shell_pid", "let shell = 0;"] {
        assert_eq!(
            follow_one((4, 4), Some(quote), &rewritten, Some(new_text), 1),
            changed((4, 5)),
            "{quote}: a line containing it isn't the line; the block's last line takes the lines added at its end"
        );
    }
    assert_eq!(
        follow_one((3, 4), None, &[hunk(3, 2, 3, 1)], Some(new_text), 1),
        Placement::Drifted {
            last: Some((3, 3)),
            made_on: 1,
            lines: (3, 4)
        },
        "two lines rewritten as one"
    );
}

#[test]
fn a_paragraph_moved_away_with_another_in_its_place_is_followed_to_where_it_went() {
    let moved = "# Plan\n\nIntro.\n\nAsk Ana about the logo.\n\nSteps.\n\nMore.\n\nThe budget is per sprint.\n";
    assert_eq!(
        follow_one(
            (5, 5),
            Some("The budget is per sprint."),
            &[hunk(5, 1, 5, 1), hunk(9, 0, 10, 2)],
            Some(moved),
            1
        ),
        Placement::At((11, 11))
    );
}

#[test]
fn two_paragraphs_moved_away_with_others_in_their_place_are_followed_though_the_blank_line_between_them_stayed()
 {
    let moved = "# Plan\n\nIntro.\n\nAsk Ana about the logo.\n\nAnd the font.\n\nMore.\n\nThe budget is per sprint.\n\nThe sprint owns it.\n";
    assert_eq!(
        follow_one(
            (5, 7),
            Some("The budget is per sprint.\n\nThe sprint owns it."),
            &[hunk(5, 1, 5, 1), hunk(7, 1, 7, 1), hunk(9, 0, 10, 4)],
            Some(moved),
            1
        ),
        Placement::At((11, 13))
    );
}

#[test]
fn text_selected_in_the_rendered_view_is_found_again_by_the_lines_own_text_once_moved() {
    let moved = "# Plan\n\nAsk Ana about the logo.\n\nMore.\n\nEven more.\n\n**The budget** is per\nsprint, never per task.\n";
    let anchor = AnchorText {
        lines: Some("**The budget** is per\nsprint, never per task."),
        quote: Some("The budget is per sprint, never per task."),
    };
    assert_eq!(
        follow_steps(
            (3, 4),
            anchor,
            &[(vec![hunk(3, 2, 3, 1), hunk(4, 0, 4, 6)], Some(moved))],
            1
        ),
        Placement::At((9, 10))
    );
}

#[test]
fn a_paragraph_deleted_with_another_in_its_place_drifts_to_it_saying_its_text_changed() {
    let replaced = "# Plan\n\nIntro.\n\nAsk Ana about the logo.\n\nSteps.\n";
    assert_eq!(
        follow_one(
            (5, 5),
            Some("The budget is per sprint."),
            &[hunk(5, 1, 5, 1)],
            Some(replaced),
            1
        ),
        Placement::Drifted {
            last: Some((5, 5)),
            made_on: 1,
            lines: (5, 5)
        }
    );
    assert_eq!(
        follow_one(
            (5, 5),
            Some("yes"),
            &[hunk(5, 1, 5, 1)],
            Some("a\nb\nc\nd\nyes, but later\n"),
            1
        ),
        Placement::Drifted {
            last: Some((5, 5)),
            made_on: 1,
            lines: (5, 5)
        },
        "a short quote never jumps to a line that only contains it"
    );
}

#[test]
fn an_anchor_is_followed_through_each_round_in_turn() {
    let text = "x\n".repeat(30);
    let text = Some(text.as_str());
    let rounds = [
        (vec![hunk(1, 0, 1, 3)], text),
        (vec![hunk(13, 0, 14, 2)], text),
        (vec![hunk(14, 1, 14, 1)], text),
        (vec![hunk(1, 5, 0, 0)], text),
    ];
    assert_eq!(
        follow_steps((10, 12), AnchorText::default(), &rounds, 1),
        Placement::At((8, 12)),
        "moved down 3, widened by 2, a line rewritten, moved up 5"
    );
}

#[test]
fn an_anchor_whose_text_is_gone_drifts_and_the_place_its_text_was_moves_with_later_rounds() {
    let text = "x\n".repeat(30);
    let text = Some(text.as_str());
    let rounds = [
        (vec![hunk(10, 2, 9, 0)], text),
        (vec![hunk(1, 0, 1, 4)], text),
    ];
    assert_eq!(
        follow_steps(
            (10, 11),
            AnchorText {
                lines: None,
                quote: Some("gone")
            },
            &rounds,
            1
        ),
        Placement::Drifted {
            last: Some((13, 13)),
            made_on: 1,
            lines: (10, 11)
        }
    );
    assert_eq!(
        follow_one((4, 4), None, &[hunk(4, 1, 3, 0)], Some("a\nb\nc\n"), 1),
        Placement::Drifted {
            last: Some((3, 3)),
            made_on: 1,
            lines: (4, 4)
        },
        "never past the file's last line"
    );
}

#[test]
fn an_anchor_on_a_file_gone_drifts_with_no_place() {
    assert_eq!(
        follow_one((4, 4), Some("x"), &[], None, 2),
        Placement::Drifted {
            last: None,
            made_on: 2,
            lines: (4, 4)
        }
    );
}
