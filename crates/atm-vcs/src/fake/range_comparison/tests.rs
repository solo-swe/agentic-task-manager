//! The fake's range comparison on a history of two versions of a branch: what it pairs, how, and in which order.

use crate::fake::{FakeRepository, id};
use crate::{CommitPairing, CommitRange, Rev};

fn r(name: &str) -> Rev {
    Rev::new(name).unwrap()
}

fn range(base: &str, head: &str) -> CommitRange {
    CommitRange {
        base: r(base),
        head: r(head),
    }
}

/// `base`, then the old version (`o1` a, `o2` b, `o3` c, `o4` e) and the new one from `base` again (`n1` a rebased onto
/// `n0`, which changed a.md far from its hunk, `n2` b amended, `n3` d, `n4` e reworded)
fn branches() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[
            ("a.md", Some(b"1\n2\n3\n4\n5\n6\n7\n")),
            ("b.md", Some(b"b\n")),
        ],
    );
    repo.commit_on_head(
        "o1",
        "one: a",
        &[("a.md", Some(b"1\n2\n3\n4\n5\n6\nseven\n"))],
    );
    repo.commit_on_head("o2", "two: b", &[("b.md", Some(b"b1\n"))]);
    repo.commit_on_head("o3", "three: c", &[("c.md", Some(b"c\n"))]);
    repo.commit_on_head("o4", "four: e", &[("e.md", Some(b"e\n"))]);
    repo.head = Some(id("base"));
    repo.commit_on_head(
        "n0",
        "upstream",
        &[("a.md", Some(b"one\n2\n3\n4\n5\n6\n7\n"))],
    );
    repo.commit_on_head(
        "n1",
        "one: a",
        &[("a.md", Some(b"one\n2\n3\n4\n5\n6\nseven\n"))],
    );
    repo.commit_on_head("n2", "two: b", &[("b.md", Some(b"b2\n"))]);
    repo.commit_on_head("n3", "five: d", &[("d.md", Some(b"d\n"))]);
    repo.commit_on_head("n4", "four: e, reworded", &[("e.md", Some(b"e\n"))]);
    repo
}

#[test]
fn a_rebased_commit_is_the_same_an_amended_or_reworded_one_changed_the_rest_dropped_or_added() {
    let vcs = branches().handle();
    let pairs = vcs
        .compare_ranges(&range("base", "o4"), &range("n0", "n4"))
        .unwrap();
    assert_eq!(
        pairs,
        [
            CommitPairing::Same {
                old: id("o1"),
                new: id("n1")
            },
            CommitPairing::Changed {
                old: id("o2"),
                new: id("n2")
            },
            CommitPairing::Dropped { old: id("o3") },
            CommitPairing::Added { new: id("n3") },
            CommitPairing::Changed {
                old: id("o4"),
                new: id("n4")
            },
        ]
    );
}

#[test]
fn a_range_compared_with_itself_is_every_commit_the_same_and_an_empty_one_has_nothing() {
    let vcs = branches().handle();
    let same = vcs
        .compare_ranges(&range("base", "o2"), &range("base", "o2"))
        .unwrap();
    assert_eq!(
        same,
        [
            CommitPairing::Same {
                old: id("o1"),
                new: id("o1")
            },
            CommitPairing::Same {
                old: id("o2"),
                new: id("o2")
            },
        ]
    );
    assert_eq!(
        vcs.compare_ranges(&range("o2", "o2"), &range("base", "o1"))
            .unwrap(),
        [CommitPairing::Added { new: id("o1") }]
    );
    assert_eq!(
        vcs.compare_ranges(&range("base", "o1"), &range("n1", "n1"))
            .unwrap(),
        [CommitPairing::Dropped { old: id("o1") }]
    );
}

/// As git's patch ID: a hunk whose context the rebase changed is another patch (its subject pairs it, changed); a
/// binary file the same bytes is the same patch; a commit that changes nothing has none, and pairs by its subject
#[test]
fn context_binary_files_and_empty_commits_count_as_git_counts_them() {
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[("a.md", Some(b"1\n2\n3\n"))]);
    repo.commit_on_head("o1", "one", &[("a.md", Some(b"1\n2\nthree\n"))]);
    repo.commit_on_head("o2", "bin", &[("x.bin", Some(b"\0x"))]);
    repo.commit_on_head("o3", "empty", &[]);
    repo.head = Some(id("base"));
    repo.commit_on_head("n0", "upstream", &[("a.md", Some(b"0\n1\n2\n3\n"))]);
    repo.commit_on_head("n1", "one", &[("a.md", Some(b"0\n1\n2\nthree\n"))]);
    repo.commit_on_head("n2", "bin, renamed", &[("x.bin", Some(b"\0x"))]);
    repo.commit_on_head("n3", "empty", &[]);
    let vcs = repo.handle();
    assert_eq!(
        vcs.compare_ranges(&range("base", "o3"), &range("n0", "n3"))
            .unwrap(),
        [
            CommitPairing::Changed {
                old: id("o1"),
                new: id("n1")
            },
            CommitPairing::Changed {
                old: id("o2"),
                new: id("n2")
            },
            CommitPairing::Same {
                old: id("o3"),
                new: id("n3")
            },
        ]
    );
}

#[test]
fn an_end_that_isnt_a_commit_is_refused() {
    let vcs = branches().handle();
    assert!(
        vcs.compare_ranges(&range("gone", "o1"), &range("base", "n1"))
            .is_err()
    );
    assert!(
        vcs.compare_ranges(&range("base", "o1"), &range("base", "gone"))
            .is_err()
    );
}
