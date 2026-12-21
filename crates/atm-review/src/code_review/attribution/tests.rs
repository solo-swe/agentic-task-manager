//! ADR-018 §4.3 and §11.1: whose each changed line of a recipe is, on the fake repository. Each file is a row of its
//! lines: `+n owner` for a line added at the end, `-n owner` for one deleted at the start; an owner is a task's key,
//! `?name` for a commit no task is known for, or `baseline`.

use std::sync::Arc;

use atm_vcs::fake::{FakeRepository, id};
use atm_vcs::{DiffOptions, MockVersionControl, Vcs};

use super::*;

fn commit(name: &str) -> CommitId {
    CommitId::new(id(name))
}

fn recipe(from: &str, to: &str) -> DiffRecipe {
    DiffRecipe::new(
        &VersionTree::Commit(commit(from)),
        &VersionTree::Commit(commit(to)),
        &DiffOptions::default(),
    )
}

fn key(text: &str) -> TaskKey {
    TaskKey::parse(text).unwrap()
}

const NAMES: &[&str] = &["base", "c1", "c2", "c3", "add", "move", "s1", "s2", "l2"];

fn owner(owner: &Owner) -> String {
    match owner {
        Owner::Baseline => "baseline".to_owned(),
        Owner::Task(task) => task.to_string(),
        Owner::Unknown(c) => format!(
            "?{}",
            NAMES
                .iter()
                .find(|n| commit(n) == *c)
                .map_or_else(|| c.to_string(), |n| (*n).to_owned())
        ),
    }
}

/// Each change's row: its path after (or before, when deleted), then its lines
fn rows(owners: &[ChangeOwners]) -> Vec<String> {
    owners
        .iter()
        .map(|change| match change {
            ChangeOwners::File(file) => {
                let path = file
                    .change
                    .path_after()
                    .or_else(|| file.change.path_before())
                    .unwrap();
                let added = file
                    .lines
                    .iter()
                    .map(|l| format!(" +{} {}", l.line.0, owner(&l.owner)));
                let deleted = file
                    .deleted
                    .iter()
                    .map(|l| format!(" -{} {}", l.line.0, owner(&l.owner)));
                format!("{path}:{}", added.chain(deleted).collect::<String>())
            }
            ChangeOwners::Pointer(p) => format!(
                "{} moved by {}",
                p.pointer.path,
                p.owner.as_ref().map_or_else(|| "none".to_owned(), owner)
            ),
        })
        .collect()
}

/// `base` a.md 1 2 3 and b.md; c1 (ATM-1) changes a.md's 2 and adds 4, and adds c.md; c2 (no key) adds 5; c3 (ATM-2)
/// deletes c1's `two` and b.md
fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("a.md", Some(b"1\n2\n3\n")), ("b.md", Some(b"b\n"))],
    );
    repo.commit_on_head(
        "c1",
        "feat(ATM-1): one",
        &[("a.md", Some(b"1\ntwo\n3\n4\n")), ("c.md", Some(b"c\n"))],
    );
    repo.commit_on_head(
        "c2",
        "fix: by hand",
        &[("a.md", Some(b"1\ntwo\n3\n4\n5\n"))],
    );
    repo.commit_on_head(
        "c3",
        "feat(ATM-2): trim",
        &[("a.md", Some(b"1\n3\n4\n5\n")), ("b.md", None)],
    );
    repo
}

#[test]
fn each_line_added_is_its_commits_task_and_each_deleted_the_task_that_deleted_it() {
    let vcs = history().handle();
    let none = CommitOwners::default();
    assert_eq!(
        rows(&attribute(&recipe("base", "c3"), &*vcs, &none).unwrap()),
        [
            // `2` replaced by c1's `two`, which c3 deleted: the line at the start went with c1
            "a.md: +3 ATM-1 +4 ?c2 -2 ATM-1",
            "b.md: -1 ATM-2",
            "c.md: +1 ATM-1",
        ]
    );
    // A later start: c1's `two` deleted by c3
    assert_eq!(
        rows(&attribute(&recipe("c1", "c3"), &*vcs, &none).unwrap()),
        ["a.md: +4 ?c2 -2 ATM-2", "b.md: -1 ATM-2"]
    );
    // What atm recorded comes first: c2 recorded as ATM-3, c1 as ATM-4 whatever its message says
    let mut recorded = CommitOwners::default();
    recorded.record(commit("c2"), key("ATM-3"));
    recorded.record(commit("c1"), key("ATM-4"));
    assert_eq!(
        rows(&attribute(&recipe("base", "c3"), &*vcs, &recorded).unwrap()),
        [
            "a.md: +3 ATM-4 +4 ATM-3 -2 ATM-4",
            "b.md: -1 ATM-2",
            "c.md: +1 ATM-4",
        ]
    );
}

#[test]
fn a_commits_task_is_recorded_or_its_subjects_scope_or_none() {
    let mut repo = FakeRepository::default();
    for (name, message) in [
        ("scoped", "feat(ATM-7): x"),
        ("body", "x\n\nfeat(ATM-8): in the body"),
        ("not-a-key", "feat(dashboard): x"),
        ("no-colon", "feat(ATM-9) x"),
        ("plain", "x"),
    ] {
        repo.commit_on_head(name, message, &[]);
    }
    let vcs = repo.handle();
    let owners = CommitOwners::default();
    let task = |name: &str| owners.task_of(&commit(name), &*vcs);
    assert_eq!(task("scoped"), Some(key("ATM-7")));
    for name in ["body", "not-a-key", "no-colon", "plain", "gone"] {
        assert_eq!(task(name), None, "{name}");
    }
}

/// A submodule walked: its lines blamed in it, between the commits it pointed to; one added, every line its end's. One
/// this clone hasn't: its move the last commit's of the range that moved it
#[test]
fn a_submodules_lines_are_blamed_in_it_and_an_unwalkable_ones_move_owned_by_who_moved_it() {
    let mut lib = FakeRepository::default();
    lib.commit_on_head("s1", "feat(LIB-1): x", &[("x.rs", Some(b"x\n"))]);
    lib.commit_on_head("s2", "feat(LIB-2): more", &[("x.rs", Some(b"x\ny\n"))]);
    let build = |lib: Option<FakeRepository>| {
        let mut repo = FakeRepository::default();
        repo.commit_on_head("base", "base", &[("a.md", Some(b"a\n"))]);
        repo.submodules = vec![("vendor/lib".to_owned(), lib)];
        repo.point_submodule("add", "vendor/lib", Some(id("s1")));
        repo.point_submodule("move", "vendor/lib", Some(id("s2")));
        repo.commit_on_head("c1", "feat(ATM-5): after", &[("a.md", Some(b"a\nb\n"))]);
        repo
    };
    let owners = CommitOwners::default();
    let walked = build(Some(lib)).handle();
    assert_eq!(
        rows(&attribute(&recipe("add", "c1"), &*walked, &owners).unwrap()),
        ["a.md: +2 ATM-5", "vendor/lib/x.rs: +2 LIB-2"]
    );
    assert_eq!(
        rows(&attribute(&recipe("base", "add"), &*walked, &owners).unwrap()),
        ["vendor/lib/x.rs: +1 LIB-1"]
    );
    let unwalkable = build(None).handle();
    assert_eq!(
        rows(&attribute(&recipe("base", "c1"), &*unwalkable, &owners).unwrap()),
        ["a.md: +2 ATM-5", "vendor/lib moved by ?move"]
    );
    // In a submodule added, a submodule of its own this clone hasn't: no start, so no commit to have moved it
    let mut outer = FakeRepository::default();
    outer.submodules = vec![("deep".to_owned(), None)];
    outer.point_submodule("l1", "deep", Some(id("d1")));
    outer.point_submodule("l2", "deep", Some(id("d2")));
    let mut repo = FakeRepository::default();
    repo.commit_on_head("base", "base", &[]);
    repo.submodules = vec![("vendor/lib".to_owned(), Some(outer))];
    repo.point_submodule("add", "vendor/lib", Some(id("l1")));
    repo.point_submodule("move", "vendor/lib", Some(id("l2")));
    assert_eq!(
        rows(&attribute(&recipe("base", "add"), &*repo.handle(), &owners).unwrap()),
        ["vendor/lib/deep moved by none"]
    );
    // Walked from l1 to l2: its own submodule's move, by its path in it, l2's
    assert_eq!(
        rows(&attribute(&recipe("add", "move"), &*repo.handle(), &owners).unwrap()),
        ["vendor/lib/deep moved by ?l2"]
    );
}

/// What version control says is kept: an added line blame calls older than the range is the baseline's, at the end
#[test]
fn a_line_blame_calls_older_than_the_range_is_the_baselines() {
    let mut git = MockVersionControl::new();
    git.expect_shown_folder().return_const(None);
    git.expect_submodules_at().returning(|_| Ok(Vec::new()));
    git.expect_file_changes().returning(|_, _, _| {
        Ok(vec![atm_vcs::FileChange {
            kind: ChangeKind::Modified {
                path: atm_common::ProjectPath::parse("a.md").unwrap(),
            },
            content: FileContent::Text(vec![atm_vcs::Hunk {
                old: atm_vcs::HunkSide {
                    start: LineNumber(1),
                    count: atm_vcs::LineCount(0),
                },
                new: atm_vcs::HunkSide {
                    start: LineNumber(1),
                    count: atm_vcs::LineCount(1),
                },
                lines: vec![atm_vcs::HunkLine {
                    kind: LineKind::Added,
                    text: "a".into(),
                    end: atm_vcs::LineEnd::Newline,
                }],
            }]),
        }])
    });
    git.expect_blame().returning(|_, _, _| {
        Ok(vec![atm_vcs::BlameLine {
            line: LineNumber(1),
            origin: None,
        }])
    });
    let vcs = Vcs::new(Arc::new(git));
    let owners = attribute(&recipe("base", "c1"), &*vcs, &CommitOwners::default()).unwrap();
    assert_eq!(rows(&owners), ["a.md: +1 baseline"]);
}

/// A binary file has no lines to own: its change is listed, with none
#[test]
fn a_binary_files_change_owns_no_lines() {
    let mut repo = history();
    repo.commit_on_head(
        "c4",
        "feat(ATM-3): an image",
        &[("d.bin", Some(b"\0\x01\n\x02"))],
    );
    let owners = attribute(
        &recipe("c3", "c4"),
        &*repo.handle(),
        &CommitOwners::default(),
    );
    assert_eq!(rows(&owners.unwrap()), ["d.bin:"]);
}

/// ATM-1129: the record applied to an attribution by messages: a line whose commit it records is that task's, a
/// deleted line by its deleting commit, else by the last commit that had it; a baseline line, and a commit it doesn't
/// record, stay as they were
#[test]
fn the_record_applied_owns_the_lines_of_the_commits_it_records() {
    let path = atm_common::ProjectPath::parse("a.md").unwrap();
    let at = |name: &str, line: u32| LineOrigin {
        commit: id(name),
        path: path.clone(),
        line: LineNumber(line),
    };
    let added = |line: u32, from: &str, owner: Owner| LineOwner {
        line: LineNumber(line),
        origin: at(from, line),
        owner,
    };
    let deleted = |line: u32, last: &str, by: Option<&str>| DeletedLine {
        line: LineNumber(line),
        last: at(last, line),
        deleted_by: by.map(commit),
        owner: Owner::Unknown(commit(by.unwrap_or(last))),
    };
    let mut changes = vec![ChangeOwners::File(FileOwners {
        change: ChangeKind::Modified { path: path.clone() },
        lines: vec![
            added(1, "c1", Owner::Unknown(commit("c1"))),
            added(2, "c2", Owner::Task(key("ATM-9"))),
            added(3, "c1", Owner::Baseline),
            added(4, "c3", Owner::Unknown(commit("c3"))),
        ],
        deleted: vec![
            deleted(1, "base", Some("c1")),
            deleted(2, "c1", None),
            deleted(3, "base", Some("c3")),
        ],
    })];
    let mut recorded = CommitOwners::default();
    recorded.record(commit("c1"), key("ATM-1"));
    recorded.record(commit("c2"), key("ATM-2"));
    recorded.apply(&mut changes);
    assert_eq!(
        rows(&changes),
        ["a.md: +1 ATM-1 +2 ATM-2 +3 baseline +4 ?c3 -1 ATM-1 -2 ATM-1 -3 ?c3"]
    );
}

#[test]
fn a_range_version_control_cant_read_is_refused() {
    let vcs = history().handle();
    assert!(attribute(&recipe("base", "gone"), &*vcs, &CommitOwners::default()).is_err());
}
