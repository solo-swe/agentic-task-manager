//! Where tasks' commits are, on the in-memory store and a fake repository: each task's commit placed, the base the
//! project's, and nothing asked of version control that has nothing to answer.

use std::sync::Arc;

use serde_json::{Value, json};

use atm_common::{BranchName, CommitSha, TagName, Task, TaskId};
use atm_vcs::fake::{FakeRepository, id};

use super::{CommitLocation, commit_locations};
use crate::project::Project;
use crate::runtime::MemoryRuntime;

fn task(value: Value) -> Task {
    serde_json::from_value(value).unwrap()
}

fn project(meta: Value, tasks: Vec<Task>, vcs: Option<atm_vcs::Vcs>) -> Project {
    let Value::Object(meta) = meta else {
        unreachable!("meta is an object")
    };
    let store = atm_db::MemoryStore::new(tasks, Vec::new(), &meta).unwrap();
    let runtime = MemoryRuntime::of(store);
    match vcs {
        Some(vcs) => runtime.with_vcs("p1", vcs),
        None => runtime,
    }
    .open("p1")
}

fn tid(s: &str) -> TaskId {
    TaskId::parse(s).unwrap()
}

fn branch(s: &str) -> BranchName {
    BranchName::parse(s).unwrap()
}

/// `released` on `main` (tagged `v1.0`, and `origin/main` has it), then `merged` on `main`, then `wip` on
/// `feature` alone.
fn repository(base: &str) -> FakeRepository {
    let mut repo = FakeRepository::with_files(&[]);
    repo.commit_on_head("released", "released", &[("a", Some(b"1"))]);
    repo.names.insert("v1.0".into(), id("released"));
    repo.tags.push("v1.0".into());
    let merged = repo.commit_on_head("merged", "merged", &[("a", Some(b"2"))]);
    repo.names.insert(base.into(), merged.clone());
    repo.origin_branches.insert(base.into(), id("released"));
    let wip = repo.commit_on_head("wip", "wip", &[("a", Some(b"3"))]);
    repo.names.insert("feature".into(), wip);
    repo.branches = vec![base.into(), "feature".into()];
    repo
}

fn with_commit(task_id: &str, commit: &str) -> Task {
    task(json!({"id": task_id, "status": "done", "commit": commit}))
}

#[test]
fn each_tasks_commit_is_placed_by_the_branches_the_base_and_the_tags() {
    let tasks = vec![
        with_commit("T-1", id("released").as_str()),
        with_commit("T-2", id("merged").as_str()),
        with_commit("T-3", id("wip").as_str()),
        with_commit("T-4", id("elsewhere").as_str()),
        task(json!({"id": "T-5", "status": "todo"})),
        with_commit("T-6", id("released").as_str()),
    ];
    let p = project(json!({}), tasks, Some(repository("main").handle()));
    let all: Vec<Task> = p
        .store()
        .list_tasks()
        .unwrap()
        .into_iter()
        .cloned()
        .collect();
    let refs: Vec<&Task> = all.iter().collect();
    let found = commit_locations(&p, &refs);
    let at = |commit: &str, on: &str, in_base: bool, release: Option<&str>| CommitLocation {
        commit: CommitSha::of(&id(commit)),
        branch: Some(branch(on)),
        base: BranchName::main(),
        in_base,
        release: release.map(|r| TagName::parse(r).unwrap()),
    };
    assert_eq!(
        found[&tid("T-1")],
        at("released", "main", true, Some("v1.0"))
    );
    assert_eq!(found[&tid("T-2")], at("merged", "main", true, None));
    assert_eq!(found[&tid("T-3")], at("wip", "feature", false, None));
    assert_eq!(
        found[&tid("T-6")],
        found[&tid("T-1")],
        "one commit, two tasks"
    );
    assert!(
        !found.contains_key(&tid("T-4")),
        "a commit this clone hasn't"
    );
    assert!(!found.contains_key(&tid("T-5")), "no commit");
    assert_eq!(found.len(), 4);
}

#[test]
fn the_base_is_the_workflows_when_it_names_one() {
    let tasks = vec![with_commit("T-1", id("merged").as_str())];
    let meta = json!({"workflow": {"type": "pull-request", "base": "develop"}});
    let p = project(meta, tasks, Some(repository("develop").handle()));
    let all: Vec<Task> = p
        .store()
        .list_tasks()
        .unwrap()
        .into_iter()
        .cloned()
        .collect();
    let found = commit_locations(&p, &all.iter().collect::<Vec<_>>());
    assert_eq!(found[&tid("T-1")].base, branch("develop"));
    assert!(found[&tid("T-1")].in_base);
}

#[test]
fn nothing_is_asked_without_commits_or_a_repository_and_a_failure_shows_nothing() {
    // No task has a commit: version control isn't asked anything (a mock with no expectations panics if it is)
    let untouched = atm_vcs::Vcs::new(Arc::new(atm_vcs::MockVersionControl::new()));
    let todo = vec![task(json!({"id": "T-1", "status": "todo"}))];
    let p = project(json!({}), todo, Some(untouched));
    let all: Vec<Task> = p
        .store()
        .list_tasks()
        .unwrap()
        .into_iter()
        .cloned()
        .collect();
    assert!(commit_locations(&p, &all.iter().collect::<Vec<_>>()).is_empty());

    let done = || vec![with_commit("T-1", id("merged").as_str())];
    // Outside a repository
    let mut outside = atm_vcs::MockVersionControl::new();
    outside.expect_in_repository().return_const(false);
    let p = project(
        json!({}),
        done(),
        Some(atm_vcs::Vcs::new(Arc::new(outside))),
    );
    let all: Vec<Task> = p
        .store()
        .list_tasks()
        .unwrap()
        .into_iter()
        .cloned()
        .collect();
    assert!(commit_locations(&p, &all.iter().collect::<Vec<_>>()).is_empty());

    // git fails
    let mut failing = atm_vcs::MockVersionControl::new();
    failing.expect_in_repository().return_const(true);
    failing
        .expect_default_base()
        .return_const(BranchName::main());
    failing
        .expect_commit_places()
        .returning(|_, _| Err(atm_common::Error::failed("git name-rev failed")));
    let p = project(
        json!({}),
        done(),
        Some(atm_vcs::Vcs::new(Arc::new(failing))),
    );
    let all: Vec<Task> = p
        .store()
        .list_tasks()
        .unwrap()
        .into_iter()
        .cloned()
        .collect();
    assert!(commit_locations(&p, &all.iter().collect::<Vec<_>>()).is_empty());

    // No version control at all
    let p = project(json!({}), done(), None);
    let all: Vec<Task> = p
        .store()
        .list_tasks()
        .unwrap()
        .into_iter()
        .cloned()
        .collect();
    assert!(commit_locations(&p, &all.iter().collect::<Vec<_>>()).is_empty());
}

#[test]
fn a_location_is_served_without_what_it_lacks() {
    let location = CommitLocation {
        commit: CommitSha::parse("abc1234").unwrap(),
        branch: None,
        base: BranchName::main(),
        in_base: true,
        release: None,
    };
    assert_eq!(
        serde_json::to_value(&location).unwrap(),
        json!({"commit": "abc1234", "base": "main", "in_base": true})
    );
}
