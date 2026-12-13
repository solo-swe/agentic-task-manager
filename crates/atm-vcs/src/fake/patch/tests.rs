//! The fake's patches: what a diff of two sets of files is, and that applying it to the first makes the second.

use super::{Files, apply, diff, left_out};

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
