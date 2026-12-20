//! The fake's file changes under each option: renames found at the similarity asked or not at all, hunks with the
//! context asked and joined where it touches, binary files listed or patched, and paths it can't name refused.

use super::*;

fn files(entries: &[(&str, &str)]) -> Files {
    entries
        .iter()
        .map(|(p, d)| ((*p).to_owned(), d.as_bytes().to_vec()))
        .collect()
}

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

fn with_context(lines: u32) -> DiffOptions {
    DiffOptions {
        context: crate::ContextLines(lines),
        ..DiffOptions::default()
    }
}

fn side(start: u32, count: u32) -> HunkSide {
    HunkSide {
        start: LineNumber(start),
        count: LineCount(count),
    }
}

fn hunks_of(change: &FileChange) -> &[Hunk] {
    match &change.content {
        FileContent::Text(hunks) => hunks,
        FileContent::Binary(_) => panic!("a text file"),
    }
}

/// A hunk's lines as one string: each line's mark (` `, `-`, `+`) and text.
fn marked(hunk: &Hunk) -> String {
    use std::fmt::Write as _;
    hunk.lines.iter().fold(String::new(), |mut all, l| {
        let mark = match l.kind {
            LineKind::Kept => ' ',
            LineKind::Removed => '-',
            LineKind::Added => '+',
        };
        let _ = writeln!(all, "{mark}{}", l.text);
        all
    })
}

const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";

#[test]
fn each_file_is_added_deleted_or_modified_by_path_and_the_same_one_is_left_out() {
    let before = files(&[("a.md", "a\n"), ("b.md", "b\n"), ("same.md", "s\n")]);
    let after = files(&[("b.md", "B\n"), ("c.md", "c\n"), ("same.md", "s\n")]);
    let kinds: Vec<ChangeKind> = file_changes(&before, &after, DiffOptions::default())
        .unwrap()
        .into_iter()
        .map(|c| c.kind)
        .collect();
    assert_eq!(
        kinds,
        [
            ChangeKind::Deleted { path: path("a.md") },
            ChangeKind::Modified { path: path("b.md") },
            ChangeKind::Added { path: path("c.md") },
        ]
    );
}

#[test]
fn a_hunk_has_the_context_asked_around_its_change() {
    let (before, after) = (
        files(&[("a", TEN)]),
        files(&[("a", &TEN.replace("5\n", "five\n"))]),
    );
    // (context, the hunk's old side, its new side, its lines)
    let cases = [
        (0, side(5, 1), side(5, 1), "-5\n+five\n"),
        (1, side(4, 3), side(4, 3), " 4\n-5\n+five\n 6\n"),
        (
            3,
            side(2, 7),
            side(2, 7),
            " 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n",
        ),
        // more than the file has: all of it
        (
            20,
            side(1, 10),
            side(1, 10),
            " 1\n 2\n 3\n 4\n-5\n+five\n 6\n 7\n 8\n 9\n 10\n",
        ),
    ];
    for (context, old, new, lines) in cases {
        let changes = file_changes(&before, &after, with_context(context)).unwrap();
        let hunks = hunks_of(&changes[0]);
        assert_eq!(hunks.len(), 1, "context {context}");
        assert_eq!(
            (hunks[0].old, hunks[0].new),
            (old, new),
            "context {context}"
        );
        assert_eq!(marked(&hunks[0]), lines, "context {context}");
    }
}

#[test]
fn two_changes_are_one_hunk_while_their_context_touches_and_two_past_it() {
    // Lines 3 and 8 changed: four lines apart
    let edited = TEN.replace("3\n", "three\n").replace("8\n", "eight\n");
    let (before, after) = (files(&[("a", TEN)]), files(&[("a", &edited)]));
    for (context, count) in [(0, 2), (1, 2), (2, 1), (3, 1)] {
        let changes = file_changes(&before, &after, with_context(context)).unwrap();
        assert_eq!(hunks_of(&changes[0]).len(), count, "context {context}");
    }
    let joined = file_changes(&before, &after, with_context(2)).unwrap();
    assert_eq!(
        marked(&hunks_of(&joined[0])[0]),
        " 1\n 2\n-3\n+three\n 4\n 5\n 6\n 7\n-8\n+eight\n 9\n 10\n"
    );
}

#[test]
fn lines_put_in_or_taken_away_start_where_git_starts_them() {
    let cases = [
        // a file added: nothing before it
        (None, Some("a\nb\n"), side(0, 0), side(1, 2)),
        // a file deleted
        (Some("a\nb\n"), None, side(1, 2), side(0, 0)),
        // a line put in after the second, no context: the old side starts at the line before
        (
            Some("a\nb\nc\n"),
            Some("a\nb\nnew\nc\n"),
            side(2, 0),
            side(3, 1),
        ),
    ];
    for (old, new, old_side, new_side) in cases {
        let before = old.map(|d| files(&[("a", d)])).unwrap_or_default();
        let after = new.map(|d| files(&[("a", d)])).unwrap_or_default();
        let changes = file_changes(&before, &after, with_context(0)).unwrap();
        let hunk = &hunks_of(&changes[0])[0];
        assert_eq!(
            (hunk.old, hunk.new),
            (old_side, new_side),
            "{old:?} {new:?}"
        );
    }
}

#[test]
fn an_empty_file_added_has_no_hunks() {
    let changes =
        file_changes(&Files::new(), &files(&[("a", "")]), DiffOptions::default()).unwrap();
    assert_eq!(changes[0].content, FileContent::Text(Vec::new()));
}

#[test]
fn a_last_line_without_a_newline_says_so() {
    let (before, after) = (files(&[("a", "x\ny")]), files(&[("a", "x\nz\n")]));
    let changes = file_changes(&before, &after, with_context(0)).unwrap();
    let ends: Vec<LineEnd> = hunks_of(&changes[0])[0]
        .lines
        .iter()
        .map(|l| l.end)
        .collect();
    assert_eq!(ends, [LineEnd::EndOfFile, LineEnd::Newline]);
}

#[test]
fn a_rename_is_found_at_the_similarity_asked_and_never_when_off() {
    // Nine of ten lines the same: 90% alike
    let (before, after) = (
        files(&[("old.md", TEN)]),
        files(&[("new.md", &TEN.replace("10\n", "ten\n"))]),
    );
    let renamed = |percent: u8| DiffOptions {
        renames: RenameDetection::Similar(Similarity::percent(percent).unwrap()),
        ..DiffOptions::default()
    };
    let rename = ChangeKind::Renamed {
        from: path("old.md"),
        to: path("new.md"),
        similarity: Similarity::percent(90).unwrap(),
    };
    for percent in [50, 90] {
        let changes = file_changes(&before, &after, renamed(percent)).unwrap();
        assert_eq!(changes.len(), 1, "{percent}%");
        assert_eq!(changes[0].kind, rename, "{percent}%");
        assert_eq!(marked(&hunks_of(&changes[0])[0]), " 7\n 8\n 9\n-10\n+ten\n");
    }
    // Just over how alike they are, or off: one deleted, one added
    for options in [
        renamed(91),
        DiffOptions {
            renames: RenameDetection::Off,
            ..DiffOptions::default()
        },
    ] {
        let kinds: Vec<ChangeKind> = file_changes(&before, &after, options)
            .unwrap()
            .into_iter()
            .map(|c| c.kind)
            .collect();
        assert_eq!(
            kinds,
            [
                ChangeKind::Added {
                    path: path("new.md")
                },
                ChangeKind::Deleted {
                    path: path("old.md")
                }
            ],
            "{options:?}"
        );
    }
}

#[test]
fn a_rename_alone_has_no_hunks() {
    let changes = file_changes(
        &files(&[("a", "x\n")]),
        &files(&[("b", "x\n")]),
        DiffOptions::default(),
    )
    .unwrap();
    assert_eq!(
        changes[0].kind,
        ChangeKind::Renamed {
            from: path("a"),
            to: path("b"),
            similarity: Similarity::percent(100).unwrap()
        }
    );
    assert_eq!(changes[0].content, FileContent::Text(Vec::new()));
}

#[test]
fn a_binary_file_is_listed_or_patched_as_asked() {
    let before: Files = [("a.png".to_owned(), vec![0, 1])].into();
    let after: Files = [("a.png".to_owned(), vec![0, 2, 3])].into();
    let listed = file_changes(&before, &after, DiffOptions::default()).unwrap();
    assert_eq!(listed[0].content, FileContent::Binary(None));
    let patched = DiffOptions {
        binary: BinaryFiles::Patched,
        ..DiffOptions::default()
    };
    let changes = file_changes(&before, &after, patched).unwrap();
    assert_eq!(
        changes[0].content,
        FileContent::Binary(Some(BinaryPatch::new("GIT binary patch\nliteral 3")))
    );
    // Deleted: nothing left
    let gone = file_changes(&before, &Files::new(), patched).unwrap();
    assert_eq!(
        gone[0].content,
        FileContent::Binary(Some(BinaryPatch::new("GIT binary patch\nliteral 0")))
    );
}

#[test]
fn a_path_that_is_not_one_in_the_project_is_refused() {
    let outside = files(&[("../x", "a\n")]);
    assert!(file_changes(&Files::new(), &outside, DiffOptions::default()).is_err());
    let renamed_outside = files(&[("../y", "a\n")]);
    assert!(
        file_changes(
            &files(&[("a", "a\n")]),
            &renamed_outside,
            DiffOptions::default()
        )
        .is_err()
    );
}
