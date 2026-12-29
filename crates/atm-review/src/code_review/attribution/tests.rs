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
            "a.md: +3 ATM-1 +4 ?c2 -2 ATM-1",
            "b.md: -1 ATM-2",
            "c.md: +1 ATM-1",
        ]
    );
    assert_eq!(
        rows(&attribute(&recipe("c1", "c3"), &*vcs, &none).unwrap()),
        ["a.md: +4 ?c2 -2 ATM-2", "b.md: -1 ATM-2"]
    );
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

fn many_tasks() -> FakeRepository {
    let mut repo = history();
    repo.commit_on_head(
        "c4",
        "feat(ATM-3): d",
        &[("d.md", Some(b"d\n")), ("e.md", Some(b"e\n"))],
    );
    repo.commit_on_head("c5", "feat(ATM-4): more", &[("e.md", Some(b"E\ne2\n"))]);
    repo.commit_on_head("c6", "chore: no task", &[("c.md", None)]);
    repo
}

#[test]
fn a_range_of_many_tasks_commits_is_owned_the_same_read_in_one_listing_as_blamed() {
    let none = CommitOwners::default();
    let mut recorded = CommitOwners::default();
    recorded.record(commit("c5"), key("ATM-9"));
    for (from, to) in [("base", "c6"), ("c1", "c5"), ("c3", "c6"), ("c5", "c6")] {
        for owners in [&none, &recorded] {
            let listed = attribute(&recipe(from, to), &*many_tasks().handle(), owners).unwrap();
            let mut unlisted = many_tasks();
            unlisted.unlisted_history = true;
            let blamed = attribute(&recipe(from, to), &*unlisted.handle(), owners).unwrap();
            assert_eq!(rows(&listed), rows(&blamed), "{from}..{to}");
            for (one, other) in listed.iter().zip(&blamed) {
                let (ChangeOwners::File(one), ChangeOwners::File(other)) = (one, other) else {
                    panic!("only files change");
                };
                assert_eq!(one.lines, other.lines, "{from}..{to}");
                let deleters = |file: &FileOwners| -> Vec<_> {
                    file.deleted
                        .iter()
                        .map(|l| (l.line, l.deleted_by.clone(), l.owner.clone()))
                        .collect()
                };
                assert_eq!(deleters(one), deleters(other), "{from}..{to}");
            }
        }
    }
    assert_eq!(
        rows(&attribute(&recipe("base", "c6"), &*many_tasks().handle(), &recorded).unwrap()),
        [
            "a.md: +3 ATM-1 +4 ?c2 -2 ATM-1",
            "b.md: -1 ATM-2",
            "d.md: +1 ATM-3",
            "e.md: +1 ATM-9 +2 ATM-9",
        ]
    );
}

fn path(text: &str) -> atm_common::ProjectPath {
    atm_common::ProjectPath::parse(text).unwrap()
}

fn one_line(kind: ChangeKind, line: LineKind) -> atm_vcs::FileChange {
    let side = |count| atm_vcs::HunkSide {
        start: LineNumber(1),
        count: atm_vcs::LineCount(count),
    };
    let (old, new) = match line {
        LineKind::Added => (side(0), side(1)),
        _ => (side(1), side(0)),
    };
    atm_vcs::FileChange {
        kind,
        content: FileContent::Text(vec![atm_vcs::Hunk {
            old,
            new,
            lines: vec![atm_vcs::HunkLine {
                kind: line,
                text: "x".into(),
                end: atm_vcs::LineEnd::Newline,
            }],
        }]),
    }
}

fn record(name: &str, parents: &[&str], message: &str, paths: &[&str]) -> CommitRecord {
    CommitRecord {
        id: id(name),
        parents: parents.iter().map(|p| id(p)).collect(),
        message: message.to_owned(),
        paths: paths.iter().map(|p| path(p)).collect(),
    }
}

fn listed_range(
    changes: Vec<atm_vcs::FileChange>,
    records: Vec<CommitRecord>,
    in_history: bool,
) -> MockVersionControl {
    let mut git = MockVersionControl::new();
    git.expect_shown_folder().return_const(None);
    git.expect_submodules_at().returning(|_| Ok(Vec::new()));
    git.expect_file_changes()
        .returning(move |_, _, _| Ok(changes.clone()));
    git.expect_commit_records()
        .times(1)
        .returning(move |_, _| Ok(records.clone()));
    git.expect_is_ancestor()
        .times(1)
        .returning(move |_, _| Ok(in_history));
    git
}

#[test]
fn a_file_one_commit_changes_is_owned_with_no_blame_and_no_commit_asked_again() {
    let git = listed_range(
        vec![
            one_line(ChangeKind::Modified { path: path("m.md") }, LineKind::Added),
            one_line(
                ChangeKind::Modified { path: path("m.md") },
                LineKind::Removed,
            ),
            one_line(
                ChangeKind::Deleted { path: path("d.md") },
                LineKind::Removed,
            ),
            one_line(ChangeKind::Added { path: path("a.md") }, LineKind::Added),
        ],
        vec![
            record("c1", &["base"], "feat(ATM-1): m", &["m.md"]),
            record("c2", &["c1"], "fix: by hand", &["d.md"]),
            record("c3", &["c2"], "feat(ATM-2): a\n\nbody", &["a.md"]),
        ],
        true,
    );
    let owners = attribute(
        &recipe("base", "c3"),
        &*Vcs::new(Arc::new(git)),
        &CommitOwners::default(),
    )
    .unwrap();
    assert_eq!(
        rows(&owners),
        [
            "m.md: +1 ATM-1",
            "m.md: -1 ATM-1",
            "d.md: -1 ?c2",
            "a.md: +1 ATM-2"
        ]
    );
    let ChangeOwners::File(added) = &owners[0] else {
        panic!("a file");
    };
    assert_eq!(
        added.lines[0].origin,
        LineOrigin {
            commit: id("c1"),
            path: path("m.md"),
            line: LineNumber(1),
        }
    );
    let ChangeOwners::File(deleted) = &owners[2] else {
        panic!("a file");
    };
    assert_eq!(
        (&deleted.deleted[0].last, &deleted.deleted[0].deleted_by),
        (
            &LineOrigin {
                commit: id("c1"),
                path: path("d.md"),
                line: LineNumber(1),
            },
            &Some(commit("c2"))
        ),
        "the last commit that had it is the deleting commit's parent"
    );
}

#[test]
fn a_file_is_blamed_when_more_than_one_commit_or_a_merge_changes_it_or_the_range_isnt_one_history()
{
    let blamed = |git: &mut MockVersionControl, times: usize| {
        git.expect_blame().times(times).returning(|_, _, path| {
            Ok(vec![atm_vcs::BlameLine {
                line: LineNumber(1),
                origin: Some(LineOrigin {
                    commit: id("c2"),
                    path: path.clone(),
                    line: LineNumber(1),
                }),
            }])
        });
    };
    let records = || {
        vec![
            record("c1", &["base"], "feat(ATM-1): one", &["twice.md"]),
            record("c2", &["c1"], "feat(ATM-2): two", &["twice.md", "once.md"]),
            record("m", &["c2", "side"], "Merge", &["merged.md"]),
        ]
    };
    let changes = vec![
        one_line(
            ChangeKind::Modified {
                path: path("twice.md"),
            },
            LineKind::Added,
        ),
        one_line(
            ChangeKind::Modified {
                path: path("merged.md"),
            },
            LineKind::Added,
        ),
        one_line(
            ChangeKind::Renamed {
                from: path("old.md"),
                to: path("once.md"),
                similarity: atm_vcs::Similarity::DEFAULT,
            },
            LineKind::Added,
        ),
    ];
    let mut git = listed_range(changes.clone(), records(), true);
    blamed(&mut git, 3);
    let owners = attribute(
        &recipe("base", "m"),
        &*Vcs::new(Arc::new(git)),
        &CommitOwners::default(),
    )
    .unwrap();
    assert_eq!(
        rows(&owners),
        [
            "twice.md: +1 ATM-2",
            "merged.md: +1 ATM-2",
            "once.md: +1 ATM-2"
        ],
        "each commit's task read from the listing, never asked again"
    );
    let changes = vec![one_line(
        ChangeKind::Modified {
            path: path("once.md"),
        },
        LineKind::Added,
    )];
    let mut not_one_history = listed_range(changes.clone(), records(), false);
    blamed(&mut not_one_history, 1);
    attribute(
        &recipe("base", "m"),
        &*Vcs::new(Arc::new(not_one_history)),
        &CommitOwners::default(),
    )
    .unwrap();
    let mut renames_off = listed_range(
        vec![one_line(
            ChangeKind::Added {
                path: path("once.md"),
            },
            LineKind::Added,
        )],
        records(),
        true,
    );
    blamed(&mut renames_off, 1);
    let mut recipe = recipe("base", "m");
    recipe.options.renames = RenameDetection::Off;
    attribute(
        &recipe,
        &*Vcs::new(Arc::new(renames_off)),
        &CommitOwners::default(),
    )
    .unwrap();
}

#[test]
fn a_commit_outside_the_listing_is_asked_once_however_many_lines_it_has() {
    let mut git = MockVersionControl::new();
    git.expect_shown_folder().return_const(None);
    git.expect_submodules_at().returning(|_| Ok(Vec::new()));
    git.expect_file_changes().returning(|_, _, _| {
        Ok(vec![
            one_line(ChangeKind::Modified { path: path("a.md") }, LineKind::Added),
            one_line(ChangeKind::Modified { path: path("b.md") }, LineKind::Added),
        ])
    });
    git.expect_commit_records()
        .returning(|_, _| Err(atm_common::Error::failed("git log failed")));
    git.expect_blame().times(2).returning(|_, _, path| {
        Ok(vec![atm_vcs::BlameLine {
            line: LineNumber(1),
            origin: Some(LineOrigin {
                commit: id("c1"),
                path: path.clone(),
                line: LineNumber(1),
            }),
        }])
    });
    git.expect_message()
        .times(1)
        .returning(|_| Ok("feat(ATM-1): one".to_owned()));
    let owners = attribute(
        &recipe("base", "c1"),
        &*Vcs::new(Arc::new(git)),
        &CommitOwners::default(),
    )
    .unwrap();
    assert_eq!(rows(&owners), ["a.md: +1 ATM-1", "b.md: +1 ATM-1"]);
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
    assert_eq!(
        rows(&attribute(&recipe("add", "move"), &*repo.handle(), &owners).unwrap()),
        ["vendor/lib/deep moved by ?l2"]
    );
}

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
    git.expect_commit_records()
        .returning(|_, _| Err(atm_common::Error::failed("git log failed")));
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
