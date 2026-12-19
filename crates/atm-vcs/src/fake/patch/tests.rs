//! The fake's patches: what a diff of two sets of files is, and that applying it to the first makes the second.

use super::{Files, apply, diff, left_out, renames};

fn files(of: &[(&str, &str)]) -> Files {
    of.iter()
        .map(|(p, t)| ((*p).to_owned(), t.as_bytes().to_vec()))
        .collect()
}

#[test]
fn a_diff_has_no_context_and_lists_each_changed_file_in_order() {
    let before = files(&[
        ("a.md", "1\n2\n3\n4\n5\n"),
        ("gone.md", "x\n"),
        ("same.md", "s\n"),
    ]);
    let after = files(&[
        ("a.md", "x\ny\n1\n2\n3\n4\nfive\n"),
        ("new.md", "n\n"),
        ("same.md", "s\n"),
    ]);
    let made = diff(&before, &after);
    assert_eq!(
        made.patch,
        concat!(
            "diff --git a/a.md b/a.md\n--- a/a.md\n+++ b/a.md\n",
            "@@ -0,0 +1,2 @@\n+x\n+y\n",
            "@@ -5,1 +7,1 @@\n-5\n+five\n",
            "diff --git a/gone.md b/gone.md\ndeleted file mode 100644\n--- a/gone.md\n+++ /dev/null\n",
            "@@ -1,1 +0,0 @@\n-x\n",
            "diff --git a/new.md b/new.md\nnew file mode 100644\n--- /dev/null\n+++ b/new.md\n",
            "@@ -0,0 +1,1 @@\n+n\n",
        )
    );
    let listed: Vec<(&str, char, bool)> = made
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.status, f.binary))
        .collect();
    assert_eq!(
        listed,
        [
            ("a.md", 'M', false),
            ("gone.md", 'D', false),
            ("new.md", 'A', false)
        ]
    );
    // Nothing changed: nothing
    assert_eq!(diff(&before, &before), crate::Diff::default());
}

#[test]
fn a_binary_file_is_listed_never_in_the_patch() {
    let before = Files::new();
    let mut after = files(&[("a.md", "a\n")]);
    after.insert("logo.png".into(), vec![0x89, b'P', 0, 1]);
    let made = diff(&before, &after);
    assert!(!made.patch.contains("logo.png"), "{}", made.patch);
    assert_eq!(
        made.files
            .iter()
            .map(|f| (f.path.as_str(), f.binary))
            .collect::<Vec<_>>(),
        [("a.md", false), ("logo.png", true)]
    );
}

/// CR-443 c7: a file moved is a rename, as `git diff -M` says it, when at least half of it is the same; less, it is a
/// file gone and one new
#[test]
fn a_file_moved_is_a_rename_when_at_least_half_of_it_is_the_same() {
    let listed = |before: &Files, after: &Files| -> Vec<(String, char, Option<String>)> {
        diff(before, after)
            .files
            .into_iter()
            .map(|f| (f.path, f.status, f.from))
            .collect()
    };
    let r = |path: &str, from: &str| (path.to_owned(), 'R', Some(from.to_owned()));
    let before = files(&[("old.md", "1\n2\n3\n4\n")]);
    // The same bytes: the headers alone
    let moved = files(&[("new.md", "1\n2\n3\n4\n")]);
    assert_eq!(listed(&before, &moved), [r("new.md", "old.md")]);
    assert_eq!(
        diff(&before, &moved).patch,
        "diff --git a/old.md b/new.md\nsimilarity index 100%\nrename from old.md\nrename to new.md\n"
    );
    // Changed as it moved, half the same: the headers, then its hunks
    let changed = files(&[("new.md", "1\n2\nthree\nfour\n")]);
    assert_eq!(listed(&before, &changed), [r("new.md", "old.md")]);
    assert_eq!(
        diff(&before, &changed).patch,
        concat!(
            "diff --git a/old.md b/new.md\nsimilarity index 50%\nrename from old.md\nrename to new.md\n",
            "--- a/old.md\n+++ b/new.md\n@@ -3,2 +3,2 @@\n-3\n-4\n+three\n+four\n",
        )
    );
    // Less than half the same: gone and new
    let other = files(&[("new.md", "1\ntwo\nthree\nfour\n")]);
    assert_eq!(
        listed(&before, &other),
        [
            ("new.md".to_owned(), 'A', None),
            ("old.md".to_owned(), 'D', None)
        ]
    );
    // Two moved at once: each with the one most like it
    let two = files(&[("a.md", "a\nb\n"), ("b.md", "x\ny\n")]);
    let swapped = files(&[("c.md", "x\ny\n"), ("d.md", "a\nb\nc\n")]);
    assert_eq!(
        listed(&two, &swapped),
        [r("c.md", "b.md"), r("d.md", "a.md")]
    );
    // A binary file moved as it is: a rename, listed binary
    let mut png = Files::new();
    png.insert("logo.png".into(), vec![0x89, b'P', 0, 1]);
    let mut png_moved = Files::new();
    png_moved.insert("img/logo.png".into(), vec![0x89, b'P', 0, 1]);
    let made = diff(&png, &png_moved);
    assert_eq!(
        made.files
            .iter()
            .map(|f| (f.path.as_str(), f.status, f.binary))
            .collect::<Vec<_>>(),
        [("img/logo.png", 'R', true)]
    );
    assert_eq!(apply(&png, &made.patch, &[]).unwrap(), png_moved);
}

#[test]
fn a_patch_applied_to_its_before_makes_its_after() {
    let cases = [
        (vec![], vec![("a.md", "one\n")]),
        (vec![("a.md", "one\n")], vec![]),
        (vec![("a.md", "1\n2\n3\n")], vec![("a.md", "0\n1\n3\n4\n")]),
        // A last newline added, then taken away
        (vec![("a.md", "1\n2")], vec![("a.md", "1\n2\n")]),
        (vec![("a.md", "1\n2\n")], vec![("a.md", "1\n2")]),
        (
            vec![("a.md", "a\n"), ("b.md", "b\n")],
            vec![("b.md", "B\n"), ("c.md", "c\n")],
        ),
        // Renames: as they are, and changed as they moved
        (vec![("old.md", "1\n2\n")], vec![("new.md", "1\n2\n")]),
        (
            vec![("old.md", "1\n2\n3\n4\n")],
            vec![("dir/new.md", "1\n2\n3\nfour\n")],
        ),
    ];
    for (before, after) in cases {
        let (before, after) = (files(&before), files(&after));
        let made = diff(&before, &after);
        assert_eq!(
            apply(&before, &made.patch, &[]).unwrap(),
            after,
            "{}",
            made.patch
        );
    }
    // An empty patch changes nothing
    let some = files(&[("a.md", "a\n")]);
    assert_eq!(apply(&some, "", &[]).unwrap(), some);
    // A context line (git's patches have them, the fake's own never) is passed over
    let (before, after) = (files(&[("a.md", "1\n2\n")]), files(&[("a.md", "1\nTWO\n")]));
    let patch = diff(&before, &after).patch;
    let with_context = patch.replacen("\n-2\n", "\n 1\n-2\n", 1);
    assert_ne!(with_context, patch);
    assert_eq!(apply(&before, &with_context, &[]).unwrap(), after);
}

#[test]
fn a_patch_that_doesnt_fit_is_refused_and_a_skipped_file_left_as_it_is() {
    let before = files(&[("a.md", "1\n2\n")]);
    let patch = diff(&before, &files(&[("a.md", "1\nTWO\n")])).patch;
    // Its lines aren't there
    let other = files(&[("a.md", "1\n3\n")]);
    assert!(
        apply(&other, &patch, &[])
            .unwrap_err()
            .to_string()
            .contains("does not apply")
    );
    // The file isn't there, or an added one is
    assert!(
        apply(&Files::new(), &patch, &[])
            .unwrap_err()
            .to_string()
            .contains("does not exist")
    );
    let added = diff(&Files::new(), &before).patch;
    assert!(
        apply(&before, &added, &[])
            .unwrap_err()
            .to_string()
            .contains("already exists")
    );
    // Skipped: as it was
    assert_eq!(apply(&other, &patch, &["a.md".into()]).unwrap(), other);
    // Not a patch
    assert!(apply(&before, "@@ -1 +1 @@\n", &[]).is_err());
}

#[test]
fn a_path_is_left_out_when_it_is_a_folder_named_or_under_one() {
    for (path, out) in [
        (".agentic-task-manager/tasks.json", true),
        (".agentic-task-manager", true),
        (".agentic-task-manager-x/a", false),
        ("src/a.rs", false),
    ] {
        assert_eq!(left_out(path, &[".agentic-task-manager"]), out, "{path}");
    }
}

/// Each path in one pair at most, the most alike first: two files gone and one new, the closer wins and the other is
/// gone; a binary file that differs at all is not alike, the same bytes moved are
#[test]
fn a_rename_pairs_each_path_once_the_most_alike_first_a_changed_binary_never() {
    let before = files(&[
        ("close.md", "1\n2\n3\n4\n"),
        ("far.md", "1\n2\n3\nx\n"),
        ("bin.dat", "a\0b"),
        ("same.dat", "s\0s"),
    ]);
    let after = files(&[
        ("new.md", "1\n2\n3\n4\n"),
        ("moved.dat", "s\0s"),
        ("changed.dat", "a\0c"),
    ]);
    let found = renames(&before, &after, 50);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found["new.md"], ("close.md".to_owned(), 100));
    assert_eq!(found["moved.dat"], ("same.dat".to_owned(), 100));
    assert!(!found.contains_key("changed.dat"));
}
