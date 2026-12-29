use atm_review::code_review::{PointerOwner, SubmodulePointer};
use atm_vcs::fake::{FakeRepository, id};
use serde_json::{Value, json};

use super::*;
use crate::reviews::test_support::{at_commit, code_review, stored};
use crate::runtime::MemoryRuntime;

const ONE: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0001";
const TWO: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0002";
const ARCHIVED: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0003";
const MOVED: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f0004";

fn history() -> FakeRepository {
    let mut repo = FakeRepository::default();
    repo.commit_on_head(
        "base",
        "base",
        &[
            ("a.md", Some(b"1\n2\n3\n")),
            ("b.md", Some(b"x\n")),
            ("d.md", Some(b"d\n")),
            ("e.md", Some(b"e\n")),
        ],
    );
    repo.commit_on_head("c1", "feat(ATM-1): one", &[("a.md", Some(b"1\ntwo\n3\n"))]);
    repo.commit_on_head("c2", "feat(ABC-2): other", &[("b.md", Some(b"y\n"))]);
    repo.commit_on_head("c3", "c3", &[("a.md", Some(b"1\ntwo\nthree\n"))]);
    repo.commit_on_head(
        "c4",
        "feat(ATM-2): a picture",
        &[("c.bin", Some(b"\0\x01"))],
    );
    repo.commit_on_head("c5", "c5", &[("d.md", Some(b"dd\n"))]);
    repo.commit_on_head("c6", "feat(ATM-9): moved", &[("e.md", Some(b"ee\n"))]);
    repo
}

fn sha(name: &str) -> String {
    id(name).to_string()
}

fn task(
    id: &str,
    number: u64,
    status: &str,
    commit: Option<&str>,
    aliases: &[&str],
) -> atm_common::Task {
    let mut task = json!({"id": id, "number": number, "aliases": aliases, "name": "a", "type": "feature", "status": status});
    if let Some(commit) = commit {
        task["commit"] = json!(sha(commit));
    }
    serde_json::from_value(task).unwrap()
}

fn keyed_meta() -> Value {
    json!({"format": 2, "key": "ATM", "key_history": ["ABC"], "next_number": 5})
}

fn project() -> Project {
    let store = atm_db::MemoryStore::new(
        vec![
            task(ONE, 1, "in_review", Some("c3"), &[]),
            task(TWO, 2, "in_review", None, &[]),
            task(MOVED, 4, "in_review", None, &["ATM-9"]),
        ],
        vec![task(ARCHIVED, 3, "done", Some("c5"), &[])],
        keyed_meta().as_object().unwrap(),
    )
    .unwrap();
    MemoryRuntime::of(store).open("p1")
}

fn review(tasks: &[&str], rounds: &[&str]) -> CodeReview {
    code_review(
        tasks,
        at_commit(&id("base")),
        rounds.iter().map(|name| at_commit(&id(name))).collect(),
    )
}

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

fn ours(lines: &BTreeMap<String, ReviewLines>) -> Vec<String> {
    rows(lines)
        .into_iter()
        .filter(|row| row.contains(": review +[") && !row.contains("+[] -[]"))
        .collect()
}

#[test]
fn a_views_lines_are_the_reviews_tasks_by_subject_or_record() {
    let vcs = history().handle();
    let project = project();
    for (tasks, wanted) in [
        (vec!["ATM-1"], vec!["a.md: review +[2, 3] -[2, 3]"]),
        (vec!["ATM-2"], vec!["b.md: review +[1] -[1]"]),
        (
            vec!["ATM-1", "ATM-2"],
            vec!["a.md: review +[2, 3] -[2, 3]", "b.md: review +[1] -[1]"],
        ),
        (vec!["ATM-3"], vec!["d.md: review +[1] -[1]"]),
    ] {
        let found = review_lines(&project, &vcs, &review(&tasks, &["c6"]), (1, None));
        assert_eq!(ours(&found.unwrap()), wanted, "{tasks:?}");
    }
}

#[test]
fn a_commit_recorded_on_a_task_is_its_whatever_its_message_says() {
    let vcs = history().handle();
    let project = project();
    let only_c3 = review(&["ATM-1"], &["c1", "c3"]);
    assert_eq!(
        ours(&review_lines(&project, &vcs, &only_c3, (2, Some(1))).unwrap()),
        ["a.md: review +[3] -[3]"],
        "c3 names no task: its record says ATM-1"
    );
    let archived = review(&["ATM-3"], &["c4", "c5"]);
    assert_eq!(
        ours(&review_lines(&project, &vcs, &archived, (2, Some(1))).unwrap()),
        ["d.md: review +[1] -[1]"],
        "an archived task's record too"
    );
}

#[test]
fn every_commit_recorded_on_a_task_is_its_not_only_the_last() {
    let vcs = history().handle();
    let two_rounds = serde_json::from_value(json!({
        "id": ONE, "number": 1, "name": "a", "type": "feature", "status": "in_review",
        "commit": sha("c5"), "commits": [sha("c3"), sha("c5")],
    }))
    .unwrap();
    let store = atm_db::MemoryStore::new(
        vec![two_rounds],
        Vec::new(),
        keyed_meta().as_object().unwrap(),
    )
    .unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    let found = review_lines(
        &project,
        &vcs,
        &review(&["ATM-1"], &["c1", "c3", "c5"]),
        (3, Some(1)),
    );
    assert_eq!(
        ours(&found.unwrap()),
        ["a.md: review +[3] -[3]", "d.md: review +[1] -[1]"],
        "c3 and c5 name no task: both are recorded on ATM-1"
    );
}

#[test]
fn a_review_naming_its_task_by_id_or_an_earlier_prefix_has_its_lines() {
    let vcs = history().handle();
    let project = project();
    for tasks in [vec![ONE], vec!["ABC-1"]] {
        let found = review_lines(&project, &vcs, &review(&tasks, &["c6"]), (1, None));
        assert_eq!(
            ours(&found.unwrap()),
            ["a.md: review +[2, 3] -[2, 3]"],
            "{tasks:?}"
        );
    }
    let found = review_lines(&project, &vcs, &review(&["ABC-2"], &["c6"]), (1, None));
    assert_eq!(
        ours(&found.unwrap()),
        ["b.md: review +[1] -[1]"],
        "and a commit written with the earlier prefix is its task's"
    );
}

#[test]
fn a_commit_naming_a_tasks_old_key_is_that_tasks() {
    let vcs = history().handle();
    let project = project();
    let found = review_lines(&project, &vcs, &review(&["ATM-4"], &["c6"]), (1, None));
    assert_eq!(ours(&found.unwrap()), ["e.md: review +[1] -[1]"]);
}

#[test]
fn a_project_from_before_task_keys_names_its_tasks_by_id() {
    let vcs = history().handle();
    let store = atm_db::MemoryStore::new(
        vec![serde_json::from_value(
            json!({"id": "ATM-1", "name": "a", "type": "feature", "status": "in_review", "commit": sha("c3")}),
        )
        .unwrap()],
        Vec::new(),
        &serde_json::Map::new(),
    )
    .unwrap();
    let project = MemoryRuntime::of(store).open("p1");
    let found = review_lines(
        &project,
        &vcs,
        &review(&["ATM-1"], &["c1", "c3"]),
        (2, Some(1)),
    );
    assert_eq!(ours(&found.unwrap()), ["a.md: review +[3] -[3]"]);
}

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
        store.record_rewrite(&rewrite("y", "z")).unwrap();
        store.record_rewrite(&rewrite("c3", "y")).unwrap();
        store.record_rewrite(&rewrite("c2", "w")).unwrap();
    }
    let owners = commit_owners(&project);
    let task = |name: &str| owners.recorded(&CommitId::new(id(name))).cloned();
    let atm_1 = Some(TaskKey::parse("ATM-1").unwrap());
    assert_eq!(
        [task("c3"), task("y"), task("z"), task("w"), task("c5")],
        [
            atm_1.clone(),
            atm_1.clone(),
            atm_1,
            None,
            Some(TaskKey::parse("ATM-3").unwrap())
        ]
    );
}

#[test]
fn a_view_since_a_round_or_of_commit_rounds_runs_between_their_commits() {
    let vcs = history().handle();
    let project = project();
    let two = review(&["ATM-1"], &["c1", "c3"]);
    assert_eq!(
        rows(&review_lines(&project, &vcs, &two, (2, Some(1))).unwrap()),
        ["a.md: review +[3] -[3]", "b.md: other +[] -[]"]
    );
    let commits = review(&["ATM-1"], &["c1", "c2"]);
    assert_eq!(
        rows(&review_lines(&project, &vcs, &commits, (2, None)).unwrap()),
        ["a.md: review +[2] -[2]", "b.md: other +[] -[]"]
    );
}

#[test]
fn a_view_with_no_tasks_no_commits_or_none_held_has_no_split() {
    let vcs = history().handle();
    let project = project();
    let base = id("base");
    let working = code_review(&["ATM-1"], at_commit(&base), vec![stored(Some(&base), "")]);
    let files = code_review(&["ATM-1"], stored(None, ""), vec![stored(None, "")]);
    let after_files = code_review(
        &["ATM-1"],
        stored(None, ""),
        vec![stored(None, ""), at_commit(&id("c1"))],
    );
    for (case, review, shown) in [
        ("no task", review(&[], &["c4"]), 1),
        ("working tree", working, 1),
        ("files", files, 1),
        ("a commit after files", after_files, 2),
        ("no such round", review(&["ATM-1"], &["c4"]), 2),
        ("a commit not held", review(&["ATM-1"], &["gone"]), 1),
    ] {
        assert_eq!(
            review_lines(&project, &vcs, &review, (shown, None)),
            None,
            "{case}"
        );
    }
}

#[test]
fn a_review_names_its_tasks_by_their_keys_now() {
    let project = project();
    let store = crate::reviews::store(&project).unwrap();
    let model = ReviewModel::Code(review(&[ONE, "ABC-2", "ATM-4", "ATM-7"], &["c1"]));
    let found = review_tasks(&project, &*store, &model);
    let key = |text: &str| TaskKey::parse(text).unwrap();
    assert_eq!(
        found,
        HashSet::from([key("ATM-1"), key("ATM-2"), key("ATM-4"), key("ATM-7")]),
        "a key the project hasn't is kept"
    );
}

#[test]
fn the_other_writers_of_a_file_are_other_tasks_no_known_task_or_both() {
    let ours = HashSet::from([TaskKey::parse("ATM-1").unwrap()]);
    let task = |key: &str| Owner::Task(TaskKey::parse(key).unwrap());
    let unknown = || Owner::Unknown(CommitId::new(id("c9")));
    for (owners, wanted) in [
        (vec![], OtherWriters::Nobody),
        (vec![task("ATM-1"), Owner::Baseline], OtherWriters::Nobody),
        (vec![task("ATM-1"), task("ATM-2")], OtherWriters::OtherTasks),
        (vec![unknown()], OtherWriters::NoKnownTask),
        (
            vec![task("ATM-2"), unknown(), task("ATM-1")],
            OtherWriters::Both,
        ),
    ] {
        assert_eq!(
            OtherWriters::of(owners.clone(), &ours),
            wanted,
            "{owners:?}"
        );
    }
}

#[test]
fn a_view_says_who_else_wrote_a_file_not_the_reviews() {
    let vcs = history().handle();
    let project = project();
    let found = review_lines(
        &project,
        &vcs,
        &review(&["ATM-2"], &["c1", "c3"]),
        (2, Some(1)),
    )
    .unwrap();
    assert_eq!(
        found["a.md"].others,
        OtherWriters::OtherTasks,
        "c3 is ATM-1's by its record"
    );
}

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
