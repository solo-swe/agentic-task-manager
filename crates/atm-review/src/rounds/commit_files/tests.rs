//! ADR-018 §7: a commit round's files, derived from where it starts to its commit, over the fake repository (its cache
//! in a folder of the test's own). Each case: where the round starts, what it lists, and what it leaves as it was.

use atm_common::test_dir::TestDir;
use atm_common::{Instant, ObjectId, TASK_DIR};
use atm_vcs::Vcs;
use atm_vcs::fake::{FakeRepository, id};

use super::with_commit_files;
use crate::model::{
    Actor, FileChange, FileStatus, Review, ReviewHeader, ReviewId, ReviewRef, Round, RoundKind,
    Status,
};
use crate::rounds::COMMIT_ROUND_FORMAT;

/// `HEAD`'s history: a (a.rs, and atm's task file), b (a.rs changed, the task file too, b.bin added: binary), c (a.rs
/// renamed to moved.rs, b.bin removed, c.rs added)
fn history() -> FakeRepository {
    let task_file = format!("{TASK_DIR}/tasks.json");
    let mut repo = FakeRepository::default();
    let body = b"one\ntwo\nthree\nfour\nfive\nsix\n";
    repo.commit_on_head(
        "a",
        "a",
        &[("a.rs", Some(body)), (task_file.as_str(), Some(b"{}"))],
    );
    repo.commit_on_head(
        "b",
        "b",
        &[
            ("a.rs", Some(b"one\ntwo\nthree\nfour\nfive\nsix, changed\n")),
            (task_file.as_str(), Some(b"{\"tasks\": []}")),
            ("b.bin", Some(&[0, 159, 146, 150])),
        ],
    );
    repo.commit_on_head(
        "c",
        "c",
        &[
            ("a.rs", None),
            (
                "moved.rs",
                Some(b"one\ntwo\nthree\nfour\nfive\nsix, changed\n"),
            ),
            ("b.bin", None),
            ("c.rs", Some(b"c\n")),
        ],
    );
    repo
}

fn commit_round(number: u32, commit: &str) -> Round {
    Round {
        number,
        kind: RoundKind::Commit {
            commit: id(commit).to_string(),
            version: COMMIT_ROUND_FORMAT,
        },
        submodule: None,
        files: Vec::new(),
        by: Actor::from("claude:1"),
        at: Instant::EPOCH,
        note: None,
    }
}

fn review(baseline: Option<&str>, rounds: Vec<Round>) -> Review {
    Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef::numbered(1),
            number: 1,
            title: "T".into(),
            status: Status::Waiting,
            tasks: Vec::new(),
            author: None,
            worker: None,
            reviewers: Vec::new(),
            baseline: baseline.map(|b| ObjectId::parse(id(b).as_ref()).unwrap()),
            created: Instant::EPOCH,
            updated: Instant::EPOCH,
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds,
    }
}

fn file(path: &str, status: FileStatus) -> FileChange {
    FileChange {
        path: path.into(),
        status,
        binary: false,
    }
}

/// Each round's files, the first round's first
fn files_of(vcs: &Vcs, mut review: Review) -> Vec<Vec<FileChange>> {
    with_commit_files(vcs, &mut review);
    review.rounds.into_iter().map(|r| r.files).collect()
}

/// A first round from the review's baseline, a second from where the first ended: each its own changes, atm's task
/// folder left out, a binary file marked, a rename from its old path
#[test]
fn a_commit_rounds_files_run_from_where_it_starts_to_its_commit() {
    let vcs = history().handle();
    let rounds = vec![commit_round(1, "b"), commit_round(2, "c")];
    assert_eq!(
        files_of(&vcs, review(Some("a"), rounds)),
        [
            vec![
                file("a.rs", FileStatus::Modified),
                FileChange {
                    binary: true,
                    ..file("b.bin", FileStatus::Added)
                },
            ],
            vec![
                FileChange {
                    binary: true,
                    ..file("b.bin", FileStatus::Deleted)
                },
                file("c.rs", FileStatus::Added),
                file(
                    "moved.rs",
                    FileStatus::Renamed {
                        from: "a.rs".into()
                    }
                ),
            ],
        ]
    );
}

/// The rounds are taken in their numbers' order, whatever order they are held in
#[test]
fn rounds_held_out_of_order_start_where_the_round_numbered_before_ended() {
    let vcs = history().handle();
    let rounds = vec![commit_round(2, "c"), commit_round(1, "b")];
    let files = files_of(&vcs, review(Some("a"), rounds));
    assert_eq!(files[0].len(), 3, "round 2, from b: {:?}", files[0]);
    assert_eq!(files[1].len(), 2, "round 1, from a: {:?}", files[1]);
}

/// With no baseline (a review folder written by hand) a first round is its commit alone: from its parent
#[test]
fn a_first_round_with_no_baseline_is_its_commit_alone() {
    let vcs = history().handle();
    let files = files_of(&vcs, review(None, vec![commit_round(1, "c")]));
    assert_eq!(files[0].len(), 3, "{:?}", files[0]);
}

/// A round after one that ends at no commit (files reviewed whole) is its commit alone too: the baseline is the
/// first round's start only
#[test]
fn a_round_after_one_with_no_commit_is_its_commit_alone() {
    let vcs = history().handle();
    let mut files_round = commit_round(1, "a");
    files_round.kind = RoundKind::Files;
    files_round.files = vec![file("plan.md", FileStatus::Added)];
    let files = files_of(
        &vcs,
        review(Some("a"), vec![files_round, commit_round(2, "c")]),
    );
    assert_eq!(
        files,
        [
            vec![file("plan.md", FileStatus::Added)],
            files_of(&vcs, review(None, vec![commit_round(1, "c")])).remove(0),
        ],
        "a files round keeps its own files"
    );
}

/// A round whose commits this clone hasn't (made in another, or gone), or whose submodule isn't here, keeps the files
/// it has
#[test]
fn a_round_this_clone_cant_read_keeps_its_files() {
    let vcs = history().handle();
    let held = vec![file("x.rs", FileStatus::Modified)];
    let mut unknown = commit_round(1, "elsewhere");
    unknown.files.clone_from(&held);
    let mut unknown_start = commit_round(1, "b");
    unknown_start.files.clone_from(&held);
    let mut in_submodule = commit_round(1, "b");
    in_submodule.submodule = Some("vendor".into());
    in_submodule.files.clone_from(&held);
    for (baseline, round) in [
        (Some("a"), unknown),
        (Some("elsewhere"), unknown_start),
        (Some("a"), in_submodule),
    ] {
        let files = files_of(&vcs, review(baseline, vec![round.clone()]));
        assert_eq!(files, std::slice::from_ref(&held), "{round:?}");
    }
    // Nor a root commit with no baseline: it has no parent to start from
    let mut root = commit_round(1, "a");
    root.files.clone_from(&held);
    assert_eq!(files_of(&vcs, review(None, vec![root])), [held]);
}

/// A submodule this clone can't walk is listed by its folder, as its pointer changed
#[test]
fn a_submodule_the_clone_cant_walk_is_listed_by_its_folder() {
    let mut repo = history();
    repo.submodules = vec![("lib".to_owned(), None)];
    repo.point_submodule("d", "lib", Some(id("s1")));
    repo.point_submodule("e", "lib", Some(id("s2")));
    repo.point_submodule("f", "lib", None);
    let vcs = repo.handle();
    let rounds = vec![
        commit_round(1, "d"),
        commit_round(2, "e"),
        commit_round(3, "f"),
    ];
    assert_eq!(
        files_of(&vcs, review(Some("c"), rounds)),
        [
            vec![file("lib", FileStatus::Added)],
            vec![file("lib", FileStatus::Modified)],
            vec![file("lib", FileStatus::Deleted)],
        ]
    );
}

/// A submodule the clone walks is listed by its folder too, beside its files, as the page shows it; a round in the
/// submodule names its files and its own submodules from the project's root
#[test]
fn a_submodule_walked_is_listed_beside_its_files() {
    let mut lib = FakeRepository::default();
    lib.shown_folder = Some("lib".into());
    lib.commit_on_head("s1", "s1", &[("b.txt", Some(b"b\n"))]);
    lib.commit_on_head("s2", "s2", &[("b.txt", Some(b"b, changed\n"))]);
    let mut repo = history();
    repo.submodules = vec![("lib".to_owned(), Some(lib))];
    repo.point_submodule("d", "lib", Some(id("s1")));
    repo.commit_on_head("e", "e", &[("c.rs", Some(b"c, changed\n"))]);
    repo.point_submodule("f", "lib", Some(id("s2")));
    let vcs = repo.handle();
    let rounds = vec![commit_round(1, "e"), commit_round(2, "f")];
    let files = files_of(&vcs, review(Some("c"), rounds));
    let paths = |n: usize| -> Vec<&str> { files[n].iter().map(|f| f.path.as_str()).collect() };
    assert_eq!(paths(0), ["c.rs", "lib", "lib/b.txt"]);
    assert_eq!(files[0][1], file("lib", FileStatus::Added));
    assert_eq!(paths(1), ["lib", "lib/b.txt"]);
    assert_eq!(files[1][0], file("lib", FileStatus::Modified));
}

/// In a clone with a data folder, a round's changes are read from its cache once computed
#[test]
fn a_rounds_changes_are_kept_in_the_clones_cache() {
    let dir = TestDir::new();
    let mut repo = history();
    repo.data_folder = Some(dir.path().to_path_buf());
    let vcs = repo.handle();
    let computed = files_of(&vcs, review(Some("a"), vec![commit_round(1, "b")]));
    let kept: Vec<_> = std::fs::read_dir(dir.path().join("cache"))
        .unwrap()
        .collect();
    assert_eq!(kept.len(), 1);
    // The same data folder, a clone without the commits: the files from the cache
    let mut gone = FakeRepository::default();
    gone.data_folder = Some(dir.path().to_path_buf());
    assert_eq!(
        files_of(
            &gone.handle(),
            review(Some("a"), vec![commit_round(1, "b")])
        ),
        computed
    );
}
