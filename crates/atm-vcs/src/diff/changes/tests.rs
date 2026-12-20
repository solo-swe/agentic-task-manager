//! git's list of files and its patch read as file changes: each kind, each content, and each thing git's format
//! wouldn't write refused.

use super::*;

fn path(text: &str) -> ProjectPath {
    ProjectPath::parse(text).unwrap()
}

fn as_is(path: &str) -> String {
    path.to_owned()
}

fn side(start: u32, count: u32) -> HunkSide {
    HunkSide {
        start: LineNumber(start),
        count: LineCount(count),
    }
}

fn line(kind: LineKind, text: &str) -> HunkLine {
    HunkLine {
        kind,
        text: text.into(),
        end: LineEnd::Newline,
    }
}

fn read(listed: &str, patch: &str) -> Result<Vec<FileChange>> {
    file_changes(listed, patch, &as_is)
}

#[test]
fn each_kind_git_lists_is_its_change_with_its_paths() {
    let patch = "diff --git a/a b/a\ndiff --git a/b b/b\ndiff --git a/c b/c\ndiff --git a/d b/d\n\
                 diff --git a/e b/f\n";
    let changes = read(
        "A\0a.md\0D\0b.md\0M\0c.md\0T\0d.md\0R087\0e.md\0f.md\0",
        patch,
    )
    .unwrap();
    let kinds: Vec<ChangeKind> = changes.into_iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [
            ChangeKind::Added { path: path("a.md") },
            ChangeKind::Deleted { path: path("b.md") },
            ChangeKind::Modified { path: path("c.md") },
            ChangeKind::Modified { path: path("d.md") },
            ChangeKind::Renamed {
                from: path("e.md"),
                to: path("f.md"),
                similarity: Similarity::percent(87).unwrap()
            },
        ]
    );
}

#[test]
fn a_kinds_paths_before_and_after_are_its_ends() {
    let (a, b) = (path("a.md"), path("b.md"));
    let cases = [
        (ChangeKind::Added { path: a.clone() }, None, Some(&a)),
        (ChangeKind::Deleted { path: a.clone() }, Some(&a), None),
        (ChangeKind::Modified { path: a.clone() }, Some(&a), Some(&a)),
        (
            ChangeKind::Renamed {
                from: a.clone(),
                to: b.clone(),
                similarity: Similarity::DEFAULT,
            },
            Some(&a),
            Some(&b),
        ),
    ];
    for (kind, before, after) in &cases {
        assert_eq!(kind.path_before(), *before, "{kind:?}");
        assert_eq!(kind.path_after(), *after, "{kind:?}");
    }
}

#[test]
fn a_files_hunks_are_its_lines_each_marked_with_both_sides() {
    let patch = "diff --git a/a.md b/a.md\nindex 1..2 100644\n--- a/a.md\n+++ b/a.md\n\
                 @@ -1,3 +1,3 @@ heading\n one\n-two\n+zwei\n three\n@@ -9 +9,0 @@\n-nine\n";
    let changes = read("M\0a.md\0", patch).unwrap();
    assert_eq!(
        changes[0].content,
        FileContent::Text(vec![
            Hunk {
                old: side(1, 3),
                new: side(1, 3),
                lines: vec![
                    line(LineKind::Kept, "one"),
                    line(LineKind::Removed, "two"),
                    line(LineKind::Added, "zwei"),
                    line(LineKind::Kept, "three"),
                ],
            },
            Hunk {
                old: side(9, 1),
                new: side(9, 0),
                lines: vec![line(LineKind::Removed, "nine")],
            },
        ])
    );
}

#[test]
fn a_last_line_without_a_newline_says_so_on_its_own_side() {
    let patch = "diff --git a/a b/a\n@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n";
    let changes = read("M\0a\0", patch).unwrap();
    let FileContent::Text(hunks) = &changes[0].content else {
        panic!("a text file");
    };
    let ends: Vec<LineEnd> = hunks[0].lines.iter().map(|l| l.end).collect();
    assert_eq!(ends, [LineEnd::EndOfFile, LineEnd::Newline]);
}

#[test]
fn a_rename_alone_and_a_mode_change_have_no_hunks() {
    let patch = "diff --git a/a b/b\nsimilarity index 100%\nrename from a\nrename to b\n\
                 diff --git a/run b/run\nold mode 100644\nnew mode 100755\n";
    let changes = read("R100\0a\0b\0M\0run\0", patch).unwrap();
    assert!(
        changes
            .iter()
            .all(|c| c.content == FileContent::Text(Vec::new()))
    );
}

#[test]
fn a_binary_file_is_listed_or_patched_as_git_wrote_it() {
    let patch = "diff --git a/a.png b/a.png\nBinary files a/a.png and b/a.png differ\n\
                 diff --git a/b.png b/b.png\nindex 1..2\nGIT binary patch\nliteral 3\nKcmZQzU|;|M00aO5\n\nliteral 0\nHcmV?d00001\n";
    let changes = read("M\0a.png\0M\0b.png\0", patch).unwrap();
    assert_eq!(changes[0].content, FileContent::Binary(None));
    assert_eq!(
        changes[1].content,
        FileContent::Binary(Some(BinaryPatch::new(
            "GIT binary patch\nliteral 3\nKcmZQzU|;|M00aO5\n\nliteral 0\nHcmV?d00001"
        )))
    );
    let FileContent::Binary(Some(binary)) = &changes[1].content else {
        panic!("patched");
    };
    assert!(binary.as_str().starts_with("GIT binary patch"));
}

#[test]
fn paths_are_as_shown_makes_them() {
    let under = |p: &str| format!("lib/{p}");
    let changes = file_changes("R100\0a\0b\0", "diff --git a/a b/b\n", &under).unwrap();
    assert_eq!(
        changes[0].kind,
        ChangeKind::Renamed {
            from: path("lib/a"),
            to: path("lib/b"),
            similarity: Similarity::percent(100).unwrap()
        }
    );
}

#[test]
fn no_files_is_no_changes() {
    assert_eq!(read("", "").unwrap(), []);
}

#[test]
fn what_gits_format_would_not_write_is_refused() {
    let one = "diff --git a/a b/a\n";
    let cases = [
        // the list
        (
            "C075\0a\0b\0",
            one,
            "a change git listed as C075, which atm doesn't read",
        ),
        ("R\0a\0b\0", one, "a rename git scored R"),
        ("R101\0a\0b\0", one, "a rename git scored R101"),
        ("M\0", one, "git's list of files ends in a change's middle"),
        (
            "R100\0a\0",
            one,
            "git's list of files ends in a change's middle",
        ),
        (
            "M\0/etc/passwd\0",
            one,
            "a path in the project is from its root",
        ),
        // the two disagreeing
        ("M\0a\0M\0b\0", one, "git listed 2 files and patched 1"),
        // the patch
        (
            "M\0a\0",
            "diff --git a/a b/a\n@@ -x +1 @@\n",
            "a hunk header",
        ),
        ("M\0a\0", "diff --git a/a b/a\n@@ -1\n", "a hunk header"),
        (
            "M\0a\0",
            "diff --git a/a b/a\n@@ -1 1 @@\n",
            "a hunk header",
        ),
        (
            "M\0a\0",
            "diff --git a/a b/a\n@@ -1 +1 @@\n?what\n",
            "a line git's patch",
        ),
        (
            "M\0a\0",
            "diff --git a/a b/a\n@@ -1 +1 @@\n\n",
            "a line git's patch",
        ),
    ];
    for (listed, patch, why) in cases {
        let refused = read(listed, patch).unwrap_err().to_string();
        assert!(refused.contains(why), "{listed:?} {patch:?}: {refused}");
    }
}

#[test]
fn text_before_the_first_file_and_a_no_newline_mark_before_any_line_are_passed_over() {
    let patch =
        "warning: something\ndiff --git a/a b/a\n@@ -0,0 +1 @@\n\\ No newline at end of file\n+a\n";
    let changes = read("A\0a\0", patch).unwrap();
    assert_eq!(
        changes[0].content,
        FileContent::Text(vec![Hunk {
            old: side(0, 0),
            new: side(1, 1),
            lines: vec![line(LineKind::Added, "a")],
        }])
    );
}

/// A submodule's change shown in the project: each kind's paths under its folder, its content as it was
#[test]
fn a_change_under_a_folder_has_each_of_its_paths_in_it() {
    let similarity = Similarity::percent(90).unwrap();
    let cases = [
        (
            ChangeKind::Added { path: path("a") },
            ChangeKind::Added {
                path: path("lib/a"),
            },
        ),
        (
            ChangeKind::Deleted { path: path("a") },
            ChangeKind::Deleted {
                path: path("lib/a"),
            },
        ),
        (
            ChangeKind::Modified {
                path: path("src/a"),
            },
            ChangeKind::Modified {
                path: path("lib/src/a"),
            },
        ),
        (
            ChangeKind::Renamed {
                from: path("a"),
                to: path("b"),
                similarity,
            },
            ChangeKind::Renamed {
                from: path("lib/a"),
                to: path("lib/b"),
                similarity,
            },
        ),
    ];
    let content = FileContent::Binary(None);
    for (kind, shown) in cases {
        let change = FileChange {
            kind,
            content: content.clone(),
        };
        assert_eq!(
            change.under(&path("lib")),
            FileChange {
                kind: shown,
                content: content.clone(),
            }
        );
    }
}
