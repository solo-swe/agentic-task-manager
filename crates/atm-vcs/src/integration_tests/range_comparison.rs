//! ADR-018 §4.6: two versions of a branch compared as `git range-diff` pairs them, and the fake repository pairing the
//! same of the same history: a commit rebased as it was, one amended, one reworded, one dropped, one added, a range
//! compared with itself, an empty range.

use std::collections::HashMap;

use super::*;
use crate::fake::FakeRepository;
use crate::{CommitPairing, CommitRange};

/// A commit of the history: its name, its message, and each file it writes.
struct FixtureCommit {
    name: &'static str,
    message: &'static str,
    files: &'static [(&'static str, &'static str)],
}

const BASE: FixtureCommit = FixtureCommit {
    name: "base",
    message: "base",
    files: &[("a.md", "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n"), ("b.md", "b\n")],
};

/// The old version, on `base`
const OLD: &[FixtureCommit] = &[
    FixtureCommit {
        name: "o1",
        message: "one: a",
        files: &[("a.md", "1\n2\n3\n4\n5\n6\n7\n8\n9\nten\n")],
    },
    FixtureCommit {
        name: "o2",
        message: "two: b",
        files: &[("b.md", "b\nb2\nb3\nb4\n")],
    },
    FixtureCommit {
        name: "o3",
        message: "three: c",
        files: &[("c.md", "c\n")],
    },
    FixtureCommit {
        name: "o4",
        message: "four: e",
        files: &[("e.md", "e\n")],
    },
];

/// The new version, rebased onto `n0`, which changed a.md far from o1's hunk: o1 as it was, o2 amended, o3 dropped, a
/// new d, o4 reworded
const NEW: &[FixtureCommit] = &[
    FixtureCommit {
        name: "n0",
        message: "upstream",
        files: &[("a.md", "one\n2\n3\n4\n5\n6\n7\n8\n9\n10\n")],
    },
    FixtureCommit {
        name: "n1",
        message: "one: a",
        files: &[("a.md", "one\n2\n3\n4\n5\n6\n7\n8\n9\nten\n")],
    },
    FixtureCommit {
        name: "n2",
        message: "two: b",
        files: &[("b.md", "b\nb2\nb3\nB4\n")],
    },
    FixtureCommit {
        name: "n3",
        message: "five: d",
        files: &[("d.md", "d\n")],
    },
    FixtureCommit {
        name: "n4",
        message: "four: e, reworded",
        files: &[("e.md", "e\n")],
    },
];

/// Each commit in git at `vcs` and in `fake`, on what `HEAD` is: git's IDs by name.
fn build(
    vcs: &GitVcs,
    fake: &mut FakeRepository,
    commits: &[FixtureCommit],
    ids: &mut HashMap<String, ObjectId>,
) {
    for FixtureCommit {
        name,
        message,
        files,
    } in commits
    {
        for (path, text) in *files {
            write(vcs, path, text);
        }
        ids.insert((*name).to_owned(), commit_all(vcs, message));
        let changed: Vec<(&str, Option<&[u8]>)> = files
            .iter()
            .map(|(path, text)| (*path, Some(text.as_bytes())))
            .collect();
        fake.commit_on_head(name, message, &changed);
    }
}

/// Each pairing with its commits named, as both can be compared
fn named(pairs: &[CommitPairing], name_of: &dyn Fn(&ObjectId) -> String) -> Vec<String> {
    pairs
        .iter()
        .map(|pair| match pair {
            CommitPairing::Same { old, new } => format!("{} = {}", name_of(old), name_of(new)),
            CommitPairing::Changed { old, new } => format!("{} ! {}", name_of(old), name_of(new)),
            CommitPairing::Dropped { old } => format!("{} <", name_of(old)),
            CommitPairing::Added { new } => format!("> {}", name_of(new)),
        })
        .collect()
}

#[test]
fn two_versions_of_a_branch_are_paired_by_git_and_the_fake_alike() {
    let dir = scratch();
    let vcs = init(&dir.0);
    let mut fake = FakeRepository::default();
    let mut ids = HashMap::new();
    build(&vcs, &mut fake, std::slice::from_ref(&BASE), &mut ids);
    build(&vcs, &mut fake, OLD, &mut ids);
    git(
        &vcs.root,
        &["switch", "-q", "-c", "new", ids["base"].as_ref()],
    );
    fake.head = Some(crate::fake::id("base"));
    build(&vcs, &mut fake, NEW, &mut ids);
    let fake = fake.handle();
    let by_git = |id: &ObjectId| ids.iter().find(|(_, sha)| *sha == id).unwrap().0.clone();
    let by_fake = |id: &ObjectId| {
        std::iter::once(&BASE)
            .chain(OLD)
            .chain(NEW)
            .find(|commit| crate::fake::id(commit.name) == *id)
            .unwrap()
            .name
            .to_owned()
    };
    let cases = [
        // the rebase: kept, amended, dropped, added, reworded
        (("base", "o4"), ("n0", "n4")),
        // a range with itself
        (("base", "o2"), ("base", "o2")),
        // nothing old, or nothing new
        (("o2", "o2"), ("base", "o1")),
        (("base", "o1"), ("n1", "n1")),
        // the old range's start only
        (("base", "o1"), ("n0", "n2")),
    ];
    for ((old_base, old_head), (new_base, new_head)) in cases {
        let of = |ids: &dyn Fn(&str) -> Rev, base: &str, head: &str| CommitRange {
            base: ids(base),
            head: ids(head),
        };
        let git_rev = |name: &str| Rev::of(&ids[name]);
        let fake_rev = |name: &str| Rev::new(name).unwrap();
        let by_git_pairs = vcs
            .compare_ranges(
                &of(&git_rev, old_base, old_head),
                &of(&git_rev, new_base, new_head),
            )
            .unwrap();
        let by_fake_pairs = fake
            .compare_ranges(
                &of(&fake_rev, old_base, old_head),
                &of(&fake_rev, new_base, new_head),
            )
            .unwrap();
        assert_eq!(
            named(&by_fake_pairs, &by_fake),
            named(&by_git_pairs, &by_git),
            "{old_base}..{old_head} against {new_base}..{new_head}"
        );
    }
    // What both said of the rebase
    let rebase = vcs
        .compare_ranges(
            &CommitRange {
                base: Rev::of(&ids["base"]),
                head: Rev::of(&ids["o4"]),
            },
            &CommitRange {
                base: Rev::of(&ids["n0"]),
                head: Rev::of(&ids["n4"]),
            },
        )
        .unwrap();
    assert_eq!(
        named(&rebase, &by_git),
        ["o1 = n1", "o2 ! n2", "o3 <", "> n3", "o4 ! n4"]
    );
}
