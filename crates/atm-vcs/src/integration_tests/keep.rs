//! ADR-018 §7, C13: a commit kept under atm's name outlives its branch and git's garbage collection, and every
//! worktree sees it; a keep's refusals, which the fake's unit tests give the same (`fake::tests`).

use super::*;
use crate::KeepName;

fn round(n: &str) -> KeepName {
    KeepName::new(&["rounds", "CR-1", n]).unwrap()
}

#[test]
fn a_kept_commit_outlives_its_branch_and_garbage_collection_and_every_worktree_sees_it() {
    let dir = scratch();
    let vcs = init(&dir.0.join("repo"));
    write(&vcs, "a.md", "a\n");
    let base = commit_all(&vcs, "base");
    git(&vcs.root, &["switch", "-q", "-c", "work"]);
    write(&vcs, "a.md", "b\n");
    let work = commit_all(&vcs, "work");
    assert_eq!(vcs.keep(&round("1"), &r("work")).unwrap(), work);
    // The branch deleted, its reflog expired, and every unreachable object pruned
    git(&vcs.root, &["switch", "-q", "main"]);
    git(&vcs.root, &["branch", "-q", "-D", "work"]);
    git(&vcs.root, &["reflog", "expire", "--expire=now", "--all"]);
    git(&vcs.root, &["gc", "-q", "--prune=now"]);
    assert_eq!(vcs.kept(&round("1")), Some(work.clone()));
    assert_eq!(vcs.resolve(&Rev::of(&work)), Some(work.clone()));
    // A worktree of the clone shares it
    let other = dir.0.join("other");
    git(
        &vcs.root,
        &[
            "worktree",
            "add",
            "-q",
            "--detach",
            other.to_str().unwrap(),
            "main",
        ],
    );
    let worktree = on_system_git(&other);
    assert_eq!(worktree.kept(&round("1")), Some(work.clone()));
    // So does its data folder: the clone's `.git/atm`, whichever worktree asks
    let data = vcs.root.join(".git").join("atm");
    assert_eq!(vcs.data_folder(), Some(data.clone()));
    assert_eq!(
        worktree.data_folder().map(|f| real_path(&f)),
        Some(real_path(&data))
    );
    assert_eq!(on_system_git(&dir.0).data_folder(), None);
    // Kept again is nothing; another commit under the name is refused, and so is one the clone hasn't
    assert_eq!(worktree.keep(&round("1"), &Rev::of(&work)).unwrap(), work);
    assert!(matches!(
        vcs.keep(&round("1"), &Rev::of(&base)),
        Err(atm_common::Error::Conflict(_))
    ));
    assert!(matches!(
        vcs.keep(&round("2"), &r("gone")),
        Err(atm_common::Error::NotFound(_))
    ));
    assert_eq!(vcs.kept(&round("2")), None);
    // Made meanwhile, between the look and the write: git refuses the empty old value
    git(
        &vcs.root,
        &["update-ref", "refs/atm/rounds/CR-1/3", base.as_str()],
    );
    assert!(
        vcs.step(
            &[
                "update-ref",
                "--no-deref",
                "refs/atm/rounds/CR-1/3",
                work.as_str(),
                ""
            ],
            false
        )
        .is_err()
    );
    assert_eq!(vcs.kept(&round("3")), Some(base));
}
