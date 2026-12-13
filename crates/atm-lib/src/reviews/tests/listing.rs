//! The reviews of every working copy (`list_naming`): a project in memory lists its review store's, on no branch; a
//! project in a folder of the test's own lists its folder's, then each other working copy its task store lists, once
//! each; a task filter finds a review by the key it was written with. Listing git's worktrees is the task store's (its
//! integration tests).

use std::path::{Path, PathBuf};

use atm_common::ProjectAddress;
use atm_common::test_dir::TestDir;
use serde_json::json;

use super::super::naming::working_copy_folders;
use super::super::test_support::{HAKAN, in_progress, new_review, project, tasks};
use super::super::{ReviewFilter, Reviews, Status, WorkingCopyFolder, list_naming, store};
use crate::runtime::MemoryRuntime;
use crate::worktrees::WorkingCopy;

fn named(filter_task: Option<&str>) -> ReviewFilter {
    ReviewFilter {
        statuses: Vec::new(),
        task: filter_task.map(|t| atm_common::TaskHandle::parse(t).unwrap()),
    }
}

#[test]
fn a_project_in_memory_lists_its_stores_reviews_on_no_branch() {
    let p = project(&tasks(&[in_progress("T-1"), in_progress("T-2")]), HAKAN);
    let mut reviews = store(&p).unwrap();
    Reviews::new(&mut *reviews)
        .create(new_review(&["T-1"], Status::Waiting, Some("claude:1")))
        .unwrap();
    Reviews::new(&mut *reviews)
        .create(new_review(&["T-2"], Status::Waiting, Some("claude:1")))
        .unwrap();
    let all = list_naming(&p, &named(None)).unwrap();
    assert_eq!(all.len(), 2);
    assert!(
        all.iter()
            .all(|f| f.branch.is_none() && f.working_copy.is_none())
    );
    let one = list_naming(&p, &named(Some("T-2"))).unwrap();
    let reviewed: Vec<_> = one.iter().map(|f| f.header.tasks.clone()).collect();
    assert_eq!(
        reviewed,
        [vec![atm_common::TaskHandle::parse("T-2").unwrap()]]
    );
}

#[test]
fn a_project_in_a_folder_lists_its_folders_reviews() {
    let dir = TestDir::new();
    let tasks = json!({"meta": {"project": "Reviews"}, "tasks": [in_progress("T-1")]});
    std::fs::create_dir_all(dir.path().join(atm_common::TASK_DIR)).unwrap();
    std::fs::write(
        dir.path().join(atm_common::TASK_DIR).join("tasks.json"),
        tasks.to_string(),
    )
    .unwrap();
    let p = MemoryRuntime::default()
        .with_state_dir(dir.path())
        .runtime()
        .open_project(&ProjectAddress::of_folder(dir.path()), false)
        .unwrap()
        .with_actor(Some(HAKAN.into()));
    let mut reviews = store(&p).unwrap();
    Reviews::new(&mut *reviews)
        .create(new_review(&["T-1"], Status::Waiting, Some("claude:1")))
        .unwrap();
    let found = list_naming(&p, &named(Some("T-1"))).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].working_copy.as_deref(), Some(dir.path()));
    assert_eq!(list_naming(&p, &named(Some("T-9"))).unwrap().len(), 0);
}

#[test]
fn the_working_copies_are_the_projects_folder_then_each_other_one_once() {
    let branch = |b: &str| Some(atm_common::BranchName::parse(b).unwrap());
    let listed = |path: &str, on: Option<&str>, main: bool| WorkingCopy {
        path: path.into(),
        branch: on.and_then(branch),
        main,
    };
    let copies = working_copy_folders(
        Path::new("/work/wt"),
        branch("agent-2"),
        vec![
            listed("/work/main", Some("main"), true),
            listed("/work/wt", Some("agent-2"), false),
            listed("/work/detached", None, false),
            listed("/work/main", Some("main"), true),
        ],
    );
    let folder = |path: &str, on: Option<&str>| WorkingCopyFolder {
        folder: PathBuf::from(path),
        branch: on.and_then(branch),
    };
    assert_eq!(
        copies,
        [
            folder("/work/wt", Some("agent-2")),
            folder("/work/main", Some("main")),
            folder("/work/detached", None),
        ]
    );
    // Outside git: the folder alone
    assert_eq!(
        working_copy_folders(Path::new("/p"), None, Vec::new()),
        [folder("/p", None)]
    );
}
