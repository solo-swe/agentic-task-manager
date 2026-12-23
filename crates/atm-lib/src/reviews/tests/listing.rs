//! Every review of the project (`list_naming`, its review store's `listed`): a project in memory lists its review
//! store's, on no branch; a project in a folder of the test's own lists its folder's; a task filter finds a review by
//! the key it was written with. Listing the other worktrees' is the folder store's (its tests).

use atm_common::ProjectAddress;
use atm_common::test_dir::TestDir;
use serde_json::json;

use super::super::test_support::{HAKAN, in_progress, new_review, project, round, tasks};
use super::super::{ReviewFilter, Reviews, Status, list_naming, store};
use crate::runtime::MemoryRuntime;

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
        .create(
            new_review(&["T-1"], Status::Waiting, Some("claude:1")),
            &round("claude:1"),
        )
        .unwrap();
    Reviews::new(&mut *reviews)
        .create(
            new_review(&["T-2"], Status::Waiting, Some("claude:1")),
            &round("claude:1"),
        )
        .unwrap();
    let all = list_naming(&p, &named(None)).unwrap();
    assert_eq!(all.len(), 2);
    assert!(all.iter().all(|f| f.branch.is_none()));
    let one = list_naming(&p, &named(Some("T-2"))).unwrap();
    let reviewed: Vec<_> = one.iter().map(|f| f.review.covers().to_vec()).collect();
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
        .open_project(&ProjectAddress::of_folder(dir.path()))
        .unwrap()
        .with_actor(Some(HAKAN.into()));
    let mut reviews = store(&p).unwrap();
    Reviews::new(&mut *reviews)
        .create(
            new_review(&["T-1"], Status::Waiting, Some("claude:1")),
            &round("claude:1"),
        )
        .unwrap();
    let found = list_naming(&p, &named(Some("T-1"))).unwrap();
    assert_eq!(found.len(), 1);
    // Outside git: on no branch
    assert_eq!(found[0].branch, None);
    assert_eq!(list_naming(&p, &named(Some("T-9"))).unwrap().len(), 0);
}
