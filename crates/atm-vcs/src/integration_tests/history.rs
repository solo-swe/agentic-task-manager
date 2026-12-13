//! The history: revisions, ancestry, the commit first adding a file.

use super::*;

#[test]
fn revisions_resolve_to_their_commit_or_tree_and_only_ancestors_are_in_history() {
    let dir = scratch();
    let vcs = init(&dir.0);
    write(&vcs, "a.txt", "a");
    let first = commit_all(&vcs, "first");
    let tree = object(&git(&dir.0, &["rev-parse", "HEAD^{tree}"]));
    assert_eq!(vcs.resolve(&r("main")), Some(first.clone()));
    assert_eq!(vcs.resolve_tree(&Rev::of(&first)), Some(tree.clone()));
    assert_eq!(
        vcs.resolve_tree(&Rev::of(&tree)),
        Some(tree.clone()),
        "a tree is its own"
    );
    assert_eq!(vcs.resolve(&Rev::of(&tree)), None, "a tree is no commit");
    assert_eq!(vcs.resolve(&r("no-such-branch")), None);
    git(&dir.0, &["checkout", "-q", "-b", "side"]);
    write(&vcs, "b.txt", "b");
    let side = commit_all(&vcs, "side");
    git(&dir.0, &["checkout", "-q", "main"]);
    assert!(vcs.in_history(&Rev::of(&first)));
    assert!(!vcs.in_history(&Rev::of(&side)), "on another branch");
    assert!(!vcs.in_history(&r("no-such-commit")));
}

/// ATM-786: a range's commits, oldest first, each with its whole message; none for an empty range; a revision that
/// isn't a commit is an error
#[test]
fn a_ranges_commits_are_listed_oldest_first_with_their_messages() {
    let dir = scratch();
    let vcs = init(&dir.0);
    write(&vcs, "a.txt", "a");
    let base = commit_all(&vcs, "base");
    write(&vcs, "a.txt", "b");
    let one = commit_all(&vcs, "feat(ATM-1): one\n\nIts body, over\ntwo lines");
    write(&vcs, "a.txt", "c");
    let two = commit_all(&vcs, "feat(ATM-2): two");
    assert_eq!(
        vcs.commits_between(&Rev::of(&base), &Rev::of(&two))
            .unwrap(),
        [
            (
                one.clone(),
                "feat(ATM-1): one\n\nIts body, over\ntwo lines".to_string()
            ),
            (two.clone(), "feat(ATM-2): two".to_string()),
        ]
    );
    assert_eq!(
        vcs.commits_between(&Rev::of(&two), &Rev::of(&two)).unwrap(),
        []
    );
    assert!(vcs.commits_between(&r("no-such"), &Rev::of(&two)).is_err());
}

#[test]
fn the_commit_first_adding_a_file_is_the_oldest_in_heads_history() {
    let dir = scratch();
    let vcs = init(&dir.0);
    assert_eq!(vcs.first_commit_adding("a.md"), None, "no commit yet");
    write(&vcs, "a.md", "one");
    let added = commit_all(&vcs, "add");
    write(&vcs, "a.md", "two");
    commit_all(&vcs, "change");
    assert_eq!(vcs.first_commit_adding("a.md"), Some(added.clone()));
    // Removed and added again: still the first
    git(&dir.0, &["rm", "-q", "a.md"]);
    commit_all(&vcs, "remove");
    write(&vcs, "a.md", "three");
    commit_all(&vcs, "again");
    assert_eq!(vcs.first_commit_adding("a.md"), Some(added));
    for other in ["missing.md", "-a.md", "*.md"] {
        assert_eq!(vcs.first_commit_adding(other), None, "{other}");
    }
}
