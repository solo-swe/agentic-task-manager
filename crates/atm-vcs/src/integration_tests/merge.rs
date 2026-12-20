//! ADR-018 §5.2: a task's branch made from the shared branch and checked out, and merged back into it with no
//! worktree, as the fake's unit tests give it (`fake::tests`): contained, clean, and conflicted in its files.

use super::*;
use crate::MergeTrial;
use atm_common::BranchName;

fn branch(name: &str) -> BranchName {
    BranchName::parse(name).unwrap()
}

fn head_branch(vcs: &GitVcs) -> String {
    git(&vcs.root, &["branch", "--show-current"])
}

#[test]
fn a_tasks_branch_is_made_from_the_shared_branch_switched_to_and_back_carrying_changes_not_committed()
 {
    let dir = scratch();
    let vcs = init(&dir.0.join("repo"));
    write(&vcs, "a.md", "a\n");
    let base = commit_all(&vcs, "base");
    let (shared, task) = (branch("main"), branch("atm/ATM-12"));
    write(&vcs, "notes.md", "not committed\n");
    vcs.switch_branch(&task, Some(&shared)).unwrap();
    assert_eq!(head_branch(&vcs), "atm/ATM-12");
    assert_eq!(vcs.resolve(&Rev::branch(&task)), Some(base.clone()));
    assert!(vcs.root.join("notes.md").exists());
    // Made already: refused; switched to by name, made or not
    assert!(vcs.switch_branch(&task, Some(&shared)).is_err());
    vcs.switch_branch(&shared, None).unwrap();
    assert_eq!(head_branch(&vcs), "main");
    assert!(vcs.switch_branch(&branch("atm/ATM-99"), None).is_err());
    // A change in the way of the switch is refused, nothing switched
    vcs.switch_branch(&task, None).unwrap();
    write(&vcs, "a.md", "task\n");
    commit_all(&vcs, "task");
    vcs.switch_branch(&shared, None).unwrap();
    write(&vcs, "a.md", "mine\n");
    assert!(vcs.switch_branch(&task, None).is_err());
    assert_eq!(head_branch(&vcs), "main");
}

#[test]
fn a_trial_merge_is_contained_clean_or_conflicted_and_a_clean_one_lands_on_the_shared_branch_with_no_worktree()
 {
    let dir = scratch();
    let vcs = init(&dir.0.join("repo"));
    write(&vcs, "a.md", "a\n");
    write(&vcs, "b.md", "b\n");
    let base = commit_all(&vcs, "base");
    let (shared, task) = (branch("main"), branch("atm/ATM-12"));
    git(&vcs.root, &["branch", "atm/ATM-12"]);
    // Nothing on the task's branch yet: contained
    assert_eq!(
        vcs.merge_trial(&shared, &task).unwrap(),
        MergeTrial::Contained
    );
    // Each side changes a file of its own: clean
    write(&vcs, "a.md", "shared\n");
    let ours = commit_all(&vcs, "shared");
    vcs.switch_branch(&task, None).unwrap();
    write(&vcs, "b.md", "task\n");
    let theirs = commit_all(&vcs, "task");
    vcs.switch_branch(&shared, None).unwrap();
    assert_eq!(
        vcs.merge_base(&Rev::branch(&shared), &Rev::branch(&task)),
        Some(base)
    );
    let MergeTrial::Clean { tree } = vcs.merge_trial(&shared, &task).unwrap() else {
        panic!("not clean");
    };
    // Landed with the shared branch checked out nowhere: a worktree elsewhere is on the task's branch
    git(&vcs.root, &["switch", "-q", "--detach"]);
    let merge = vcs
        .land_merge(&shared, &task, &tree, "Merge atm/ATM-12")
        .unwrap();
    assert_eq!(vcs.resolve(&Rev::branch(&shared)), Some(merge.clone()));
    assert_eq!(
        git(
            &vcs.root,
            &["rev-parse", &format!("{merge}^1"), &format!("{merge}^2")]
        ),
        format!("{ours}\n{theirs}")
    );
    assert_eq!(git(&vcs.root, &["show", "main:b.md"]), "task");
    assert_eq!(git(&vcs.root, &["show", "main:a.md"]), "shared");
    assert_eq!(
        vcs.message(&Rev::of(&merge)).unwrap().trim(),
        "Merge atm/ATM-12"
    );
    // Merged: contained now; a merge from a tip that moved meanwhile is refused
    assert_eq!(
        vcs.merge_trial(&shared, &task).unwrap(),
        MergeTrial::Contained
    );
    git(&vcs.root, &["switch", "-q", "main"]);
    write(&vcs, "a.md", "later\n");
    commit_all(&vcs, "later");
    assert!(
        vcs.step(
            &[
                "update-ref",
                "refs/heads/main",
                merge.as_str(),
                ours.as_str()
            ],
            false
        )
        .is_err()
    );
}

#[test]
fn a_trial_merge_of_branches_changing_the_same_lines_names_each_file_once() {
    let dir = scratch();
    let vcs = init(&dir.0.join("repo"));
    write(&vcs, "a.md", "a\n");
    write(&vcs, "docs/b c.md", "b\n");
    commit_all(&vcs, "base");
    let (shared, task) = (branch("main"), branch("atm/ATM-12"));
    git(&vcs.root, &["branch", "atm/ATM-12"]);
    write(&vcs, "a.md", "shared\n");
    write(&vcs, "docs/b c.md", "shared\n");
    commit_all(&vcs, "shared");
    vcs.switch_branch(&task, None).unwrap();
    write(&vcs, "a.md", "task\n");
    write(&vcs, "docs/b c.md", "task\n");
    commit_all(&vcs, "task");
    let trial = vcs.merge_trial(&shared, &task).unwrap();
    assert_eq!(
        trial,
        MergeTrial::Conflicted {
            paths: project_paths(&["a.md", "docs/b c.md"])
        }
    );
    // Nothing moved
    assert_eq!(head_branch(&vcs), "atm/ATM-12");
    assert_eq!(git(&vcs.root, &["status", "--porcelain"]), "");
}
