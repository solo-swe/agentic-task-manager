//! ATM-1129: a view's lines that its review's tasks wrote, on atm-vcs's fake repository and a project in memory.
//! `base` adds a.md (1 2 3) and b.md; `c1`, ATM-1's by its subject, changes a.md's line 2; `c2`, ATM-2's, changes
//! b.md; `c3`, whose subject names no task but which ATM-1 recorded, changes a.md's line 3; `c4`, ATM-2's, adds c.bin.

use std::num::NonZeroU32;

use atm_common::review::{ReviewHeader, ReviewId, ReviewRef, Round, Status};
use atm_common::{Actor, Instant};
use atm_review::code_review::{PointerOwner, SubmodulePointer};
use atm_vcs::fake::{FakeRepository, id};
use serde_json::json;

use super::*;
use crate::runtime::MemoryRuntime;

fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[("a.md", Some(b"1\n2\n3\n")), ("b.md", Some(b"x\n"))],
    );
    repo.commit_on_head("c1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n3\n"))]);
    repo.commit_on_head("c2", "feat(ATM-2): other", &[("b.md", Some(b"y\n"))]);
    repo.commit_on_head("c3", "c3", &[("a.md", Some(b"1\ntwo\nthree\n"))]);
    repo.commit_on_head(
        "c4",
        "feat(ATM-2): a picture",
        &[("c.bin", Some(b"\0\x01"))],
    );
    repo
}

fn sha(name: &str) -> String {
    id(name).to_string()
}

/// ATM-1, which recorded `c3`, and ATM-2, which recorded none
fn project() -> Project {
    let task = |key: &str, commit: Option<&str>| {
        let mut task =
            json!({"id": key, "key": key, "name": "a", "type": "feature", "status": "in_review"});
        if let Some(commit) = commit {
            task["commit"] = json!(sha(commit));
        }
        serde_json::from_value::<atm_common::Task>(task).unwrap()
    };
    // A task from before keys: its ID is its key
    let old = json!({"id": "OLD-1", "name": "b", "type": "feature", "status": "done"});
    let store = atm_db::MemoryStore::new(
        vec![
            task("ATM-1", Some("c3")),
            task("ATM-2", None),
            serde_json::from_value(old).unwrap(),
        ],
        Vec::new(),
        &serde_json::Map::new(),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn round(number: u32, kind: RoundKind) -> Round {
    Round {
        number,
        kind,
        submodule: None,
        files: Vec::new(),
        by: Actor::named("claude:1234abcd"),
        at: Instant::parse("2026-12-19T10:00:00Z").unwrap(),
        note: None,
    }
}

fn range(number: u32, base: &str, head: &str) -> Round {
    round(
        number,
        RoundKind::Range {
            base: sha(base),
            head: sha(head),
        },
    )
}

/// CR-1 of `tasks`, with `rounds`, its baseline `base`
fn review(tasks: &[&str], rounds: Vec<Round>) -> Review {
    let at = Instant::parse("2026-12-19T10:00:00Z").unwrap();
    Review {
        header: ReviewHeader {
            id: ReviewId("r".into()),
            reference: ReviewRef("CR-1".into()),
            number: 1,
            title: "t".into(),
            status: Status::Waiting,
            tasks: tasks
                .iter()
                .map(|t| TaskHandle::parse(t).unwrap())
                .collect(),
            author: None,
            worker: None,
            reviewers: Vec::new(),
            baseline: Some(id("base")),
            created: at,
            updated: at,
        },
        summary: String::new(),
        chains: Vec::new(),
        rounds,
    }
}

/// Each file's row: `path: review|other +added -deleted`
fn rows(lines: &BTreeMap<String, ReviewLines>) -> Vec<String> {
    lines
        .iter()
        .map(|(path, l)| {
            format!(
                "{path}: {} +{:?} -{:?}",
                if l.in_review { "review" } else { "other" },
                l.added,
                l.deleted
            )
        })
        .collect()
}

/// A review of ATM-1 over everything: a.md's lines its commits wrote, by its subject (c1) and by the record (c3), the
/// lines they replaced as deleted; b.md, ATM-2's, not the review's; c.bin, binary, the review's, as nothing says
/// otherwise. Of ATM-2, the other way round; of both, every line
#[test]
fn a_views_lines_are_the_reviews_tasks_by_subject_or_record() {
    let vcs = history().handle();
    let project = project();
    let whole = vec![range(1, "base", "c4")];
    for (tasks, wanted) in [
        (
            vec!["ATM-1"],
            vec![
                "a.md: review +[2, 3] -[2, 3]",
                "b.md: other +[] -[]",
                "c.bin: review +[] -[]",
            ],
        ),
        (
            vec!["ATM-2"],
            vec![
                "a.md: other +[] -[]",
                "b.md: review +[1] -[1]",
                "c.bin: review +[] -[]",
            ],
        ),
        (
            vec!["ATM-1", "ATM-2"],
            vec![
                "a.md: review +[2, 3] -[2, 3]",
                "b.md: review +[1] -[1]",
                "c.bin: review +[] -[]",
            ],
        ),
    ] {
        let found = review_lines(&project, &vcs, &review(&tasks, whole.clone()), (1, None));
        assert_eq!(rows(&found.unwrap()), wanted, "{tasks:?}");
    }
}

/// ATM-1131: the recorded rewrites move the tasks' commits, a rewrite of a rewritten commit too, whichever is listed
/// first; a commit no rewrite maps keeps its task, and one never recorded gets none
#[test]
fn the_commit_owners_follow_the_recorded_rewrites() {
    use atm_review::code_review::{CommitPair, HistoryEdit, LineMoves, Rewrite, RewriteSource};
    let project = project();
    let rewrite = |old: &str, new: &str| Rewrite {
        source: RewriteSource::Hook {
            edit: HistoryEdit::Rebase,
        },
        pairs: vec![CommitPair {
            old: CommitId::new(id(old)),
            new: Some(CommitId::new(id(new))),
            line_moves: LineMoves::default(),
        }],
    };
    {
        let store = project.review_store();
        let mut store = store.lock().unwrap();
        // c3 rebased as y, then y amended as z; c2 (no task recorded it) rebased as w
        store.record_rewrite(&rewrite("y", "z")).unwrap();
        store.record_rewrite(&rewrite("c3", "y")).unwrap();
        store.record_rewrite(&rewrite("c2", "w")).unwrap();
    }
    let owners = commit_owners(&project);
    let task = |name: &str| owners.recorded(&CommitId::new(id(name))).cloned();
    let atm_1 = Some(TaskKey::parse("ATM-1").unwrap());
    assert_eq!(
        [task("c3"), task("y"), task("z"), task("w")],
        [atm_1.clone(), atm_1.clone(), atm_1, None]
    );
}

/// Since an earlier round: from that round's end; a commit round's whole change from the review's baseline
#[test]
fn a_view_since_a_round_or_of_commit_rounds_runs_between_their_commits() {
    let vcs = history().handle();
    let project = project();
    let two = review(
        &["ATM-1"],
        vec![range(1, "base", "c1"), range(2, "c1", "c3")],
    );
    assert_eq!(
        rows(&review_lines(&project, &vcs, &two, (2, Some(1))).unwrap()),
        ["a.md: review +[3] -[3]", "b.md: other +[] -[]"]
    );
    let commit = |number: u32, name: &str| {
        round(
            number,
            RoundKind::Commit {
                commit: sha(name),
                version: NonZeroU32::MIN,
            },
        )
    };
    let commits = review(&["ATM-1"], vec![commit(1, "c1"), commit(2, "c2")]);
    assert_eq!(
        rows(&review_lines(&project, &vcs, &commits, (2, None)).unwrap()),
        ["a.md: review +[2] -[2]", "b.md: other +[] -[]"]
    );
}

/// No split where all of it is the review's, or none can be made: a review of no task; a working tree or files round;
/// a commit round with no baseline; a round or a commit this clone hasn't
#[test]
fn a_view_with_no_tasks_no_commits_or_none_held_has_no_split() {
    let vcs = history().handle();
    let project = project();
    let working = round(1, RoundKind::Working { base: sha("base") });
    let mut no_baseline = review(
        &["ATM-1"],
        vec![round(
            1,
            RoundKind::Commit {
                commit: sha("c1"),
                version: NonZeroU32::MIN,
            },
        )],
    );
    no_baseline.header.baseline = None;
    for (case, review, shown) in [
        ("no task", review(&[], vec![range(1, "base", "c4")]), 1),
        ("working tree", review(&["ATM-1"], vec![working]), 1),
        (
            "files",
            review(&["ATM-1"], vec![round(1, RoundKind::Files)]),
            1,
        ),
        ("no baseline", no_baseline, 1),
        (
            "no such round",
            review(&["ATM-1"], vec![range(1, "base", "c4")]),
            2,
        ),
        (
            "a commit not held",
            review(&["ATM-1"], vec![range(1, "base", "gone")]),
            1,
        ),
    ] {
        assert_eq!(
            review_lines(&project, &vcs, &review, (shown, None)),
            None,
            "{case}"
        );
    }
}

/// A task named by its ID is found by it, by its key, or by its ID where it has none (from before keys); one not in
/// the project owns nothing
#[test]
fn a_task_named_by_its_id_is_the_projects_task_of_that_id() {
    let project = project();
    let id = |text: &str| TaskHandle::Id(atm_common::TaskId::parse(text).unwrap());
    let found = review_tasks(&project, &[id("ATM-1"), id("OLD-1"), id("T-9")]);
    let key = |text: &str| TaskKey::parse(text).unwrap();
    assert_eq!(found, HashSet::from([key("ATM-1"), key("OLD-1")]));
}

/// A submodule's move this clone can't walk: the review's when its mover is one of its tasks or isn't known
#[test]
fn a_pointers_move_is_the_reviews_when_its_mover_is_or_isnt_known() {
    let tasks = HashSet::from([TaskKey::parse("ATM-1").unwrap()]);
    let pointer = |owner: Option<Owner>| {
        ChangeOwners::Pointer(PointerOwner {
            pointer: SubmodulePointer {
                path: atm_common::ProjectPath::parse("lib").unwrap(),
                before: Some(CommitId::new(id("s1"))),
                after: Some(CommitId::new(id("s2"))),
            },
            owner,
        })
    };
    for (owner, in_review) in [
        (Some(Owner::Task(TaskKey::parse("ATM-1").unwrap())), true),
        (Some(Owner::Task(TaskKey::parse("ATM-2").unwrap())), false),
        (Some(Owner::Unknown(CommitId::new(id("c9")))), false),
        (None, true),
    ] {
        let found = lines_of(&[pointer(owner.clone())], &tasks);
        assert_eq!(found["lib"].in_review, in_review, "{owner:?}");
    }
}
