//! The pairing rule on commits made up for it, and git asked for each range's commits and patch IDs (scripted).

use std::sync::Arc;

use atm_fs::git::scripted::ScriptedGit;

use super::*;
use crate::git::test_support::vcs;

const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const C: &str = "cccccccccccccccccccccccccccccccccccccccc";
const D: &str = "dddddddddddddddddddddddddddddddddddddddd";

fn sha(name: &str) -> ObjectId {
    ObjectId::parse(&name.repeat(40)[..40]).unwrap()
}

fn commit(name: &str, message: &str, patch: Option<&str>) -> RangeCommit {
    RangeCommit {
        sha: sha(name),
        message: message.to_owned(),
        identity: patch.map(|p| PatchIdentity(p.to_owned())),
    }
}

#[test]
fn the_same_patch_is_the_same_commit_then_the_same_subject_and_the_rest_dropped_or_added() {
    let old = [
        commit("1", "one: a", Some("pa")),
        commit("2", "two: b\n\nbody", Some("pb")),
        commit("3", "three: c", Some("pc")),
        commit("4", "four: e", Some("pe")),
        commit("5", "empty", None),
    ];
    let new = [
        commit("6", "one: a", Some("pa")),
        // amended: its subject the same, its body changed too
        commit("7", "two: b\n\nanother body", Some("pb2")),
        commit("8", "five: d", Some("pd")),
        // reworded: its patch the same
        commit("9", "four: e, reworded", Some("pe")),
        // a commit changing nothing has no patch to match: its subject does, and nothing else differs
        commit("a", "empty", None),
    ];
    assert_eq!(
        pair(&old, &new),
        [
            CommitPairing::Same {
                old: sha("1"),
                new: sha("6")
            },
            CommitPairing::Changed {
                old: sha("2"),
                new: sha("7")
            },
            CommitPairing::Dropped { old: sha("3") },
            CommitPairing::Added { new: sha("8") },
            CommitPairing::Changed {
                old: sha("4"),
                new: sha("9")
            },
            CommitPairing::Same {
                old: sha("5"),
                new: sha("a")
            },
        ]
    );
}

#[test]
fn commits_moved_in_the_new_range_are_listed_in_its_order_and_none_has_nothing() {
    let old = [
        commit("1", "one", Some("p1")),
        commit("2", "two", Some("p2")),
    ];
    let new = [
        commit("3", "two", Some("p2")),
        commit("4", "one", Some("p1")),
    ];
    assert_eq!(
        pair(&old, &new),
        [
            CommitPairing::Same {
                old: sha("2"),
                new: sha("3")
            },
            CommitPairing::Same {
                old: sha("1"),
                new: sha("4")
            },
        ]
    );
    assert_eq!(pair(&[], &[]), []);
    assert_eq!(
        pair(&old[..1], &[]),
        [CommitPairing::Dropped { old: sha("1") }]
    );
    assert_eq!(
        pair(&[], &new[..1]),
        [CommitPairing::Added { new: sha("3") }]
    );
}

fn listed(range: &str) -> [&str; 5] {
    [
        "log",
        "--reverse",
        "--format=%H%x00%B%x00",
        "--end-of-options",
        range,
    ]
}

fn patches(range: &str) -> [&str; 10] {
    [
        "-c",
        "core.quotepath=off",
        "log",
        "--no-merges",
        "--no-color",
        "--no-ext-diff",
        "-p",
        "--format=commit %H",
        "--end-of-options",
        range,
    ]
}

fn ranges() -> (CommitRange, CommitRange) {
    let rev = |name: &str| Rev::new(name).unwrap();
    (
        CommitRange {
            base: rev("ob"),
            head: rev("oh"),
        },
        CommitRange {
            base: rev("nb"),
            head: rev("nh"),
        },
    )
}

/// Both ranges' commits and patch IDs asked of git: the patch IDs git gives the old range's and the new range's
/// commits are scripted as one answer (git is asked the same `patch-id` both times)
#[test]
fn git_gives_each_ranges_commits_and_their_patch_ids() {
    let git = Arc::new(
        ScriptedGit::new()
            .answers(&listed("ob..oh"), &format!("{A}\0one\0\n{B}\0two\0"))
            .answers(&listed("nb..nh"), &format!("{C}\0one\0\n{D}\0two, again\0"))
            .answers(&patches("ob..oh"), "the old patches")
            .answers(&patches("nb..nh"), "the new patches")
            .answers(
                &["patch-id", "--stable"],
                &format!("1111 {A}\n2222 {B}\n1111 {C}\n2222 {D}\n\n"),
            ),
    );
    let (old, new) = ranges();
    assert_eq!(
        vcs(&git).compare_ranges(&old, &new).unwrap(),
        [
            CommitPairing::Same {
                old: ObjectId::parse(A).unwrap(),
                new: ObjectId::parse(C).unwrap()
            },
            CommitPairing::Changed {
                old: ObjectId::parse(B).unwrap(),
                new: ObjectId::parse(D).unwrap()
            },
        ]
    );
}

#[test]
fn git_failing_or_answering_what_it_wouldnt_is_refused() {
    let (old, new) = ranges();
    let refusals = [
        (
            ScriptedGit::new().fails(&listed("ob..oh"), 128, "fatal: bad revision 'ob'"),
            "bad revision",
        ),
        (
            ScriptedGit::new().answers(&listed("ob..oh"), "").fails(
                &patches("ob..oh"),
                128,
                "fatal: bad object",
            ),
            "bad object",
        ),
        (
            ScriptedGit::new()
                .answers(&listed("ob..oh"), "")
                .answers(&patches("ob..oh"), "")
                .fails(&["patch-id", "--stable"], 1, "fatal: patch-id broke"),
            "patch-id broke",
        ),
        (
            ScriptedGit::new()
                .answers(&listed("ob..oh"), "")
                .answers(&patches("ob..oh"), "")
                .answers(&["patch-id", "--stable"], "no-space-here\n"),
            "isn't as expected",
        ),
        (
            ScriptedGit::new()
                .answers(&listed("ob..oh"), "")
                .answers(&patches("ob..oh"), "")
                .answers(&["patch-id", "--stable"], "1111 not-a-commit\n"),
            "isn't as expected",
        ),
    ];
    for (git, says) in refusals {
        let refused = vcs(&Arc::new(git)).compare_ranges(&old, &new).unwrap_err();
        assert!(refused.to_string().contains(says), "{says}: {refused}");
    }
}
