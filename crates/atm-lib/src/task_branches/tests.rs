use super::*;

fn key() -> TaskKey {
    TaskKey::parse("ATM-12").unwrap()
}

fn branch(name: &str) -> BranchName {
    BranchName::parse(name).unwrap()
}

fn paths(names: &[&str]) -> Vec<ProjectPath> {
    names
        .iter()
        .map(|n| ProjectPath::parse(n).unwrap())
        .collect()
}

fn copy(on: Option<&str>, uncommitted: &[&str]) -> WorkingCopy {
    WorkingCopy {
        branch: on.map(branch),
        uncommitted: paths(uncommitted),
    }
}

fn own() -> TaskBranch {
    TaskBranch::of(&key(), &branch("dev/v4"))
}

fn tree() -> ObjectId {
    ObjectId::parse("1111111111111111111111111111111111111111").unwrap()
}

fn worktree(path: &str) -> WorktreePath {
    WorktreePath::parse(path).unwrap()
}

#[test]
fn a_tasks_branch_is_atm_and_its_key_made_from_the_shared_branch() {
    let task = own();
    assert_eq!(task.name().as_str(), "atm/ATM-12");
    assert_eq!(task.shared().as_str(), "dev/v4");
}

// ADR-018 §11.1: the branches setting decides where a task is worked
#[test]
fn a_task_is_worked_on_the_shared_branch_unless_the_project_works_a_branch_per_task() {
    let shared = branch("dev/v4");
    assert_eq!(
        work_branch(Branches::Shared, &key(), &shared),
        WorkBranch::Shared(shared.clone())
    );
    assert_eq!(
        work_branch(Branches::Task, &key(), &shared),
        WorkBranch::Own(own())
    );
}

#[test]
fn a_claim_makes_or_checks_out_the_tasks_branch_when_the_project_works_one_per_task() {
    use TaskBranchPresence::{Absent, Present};
    let cases: [(&str, Branches, WorkingCopy, TaskBranchPresence, BranchStep); 9] = [
        (
            "shared: nothing, whatever is checked out",
            Branches::Shared,
            copy(Some("dev/v4"), &[]),
            Absent,
            BranchStep::Stay,
        ),
        (
            "shared: nothing, even with changes not committed",
            Branches::Shared,
            copy(Some("dev/v4"), &["src/a.rs"]),
            Absent,
            BranchStep::Stay,
        ),
        (
            "task, on the shared branch, no task branch yet: made",
            Branches::Task,
            copy(Some("dev/v4"), &[]),
            Absent,
            BranchStep::Create(own()),
        ),
        (
            "task, its branch made before: checked out",
            Branches::Task,
            copy(Some("dev/v4"), &[]),
            Present,
            BranchStep::Switch(own()),
        ),
        (
            "task, on its branch already: nothing",
            Branches::Task,
            copy(Some("atm/ATM-12"), &[]),
            Present,
            BranchStep::Stay,
        ),
        (
            "task, on its branch with changes: nothing to refuse",
            Branches::Task,
            copy(Some("atm/ATM-12"), &["src/a.rs"]),
            Present,
            BranchStep::Stay,
        ),
        (
            "task, on another task's branch: its own checked out",
            Branches::Task,
            copy(Some("atm/ATM-7"), &[]),
            Present,
            BranchStep::Switch(own()),
        ),
        (
            "task, on a detached head: made",
            Branches::Task,
            copy(None, &[]),
            Absent,
            BranchStep::Create(own()),
        ),
        (
            "task, only atm's own files changed: they go along",
            Branches::Task,
            copy(
                Some("dev/v4"),
                &[
                    ".agentic-task-manager/tasks.json",
                    ".agentic-task-manager/inbox.json",
                ],
            ),
            Absent,
            BranchStep::Create(own()),
        ),
    ];
    for (case, branches, working, presence, step) in cases {
        let got = branch_on_claim(branches, &key(), &branch("dev/v4"), &working, presence);
        assert_eq!(got.unwrap(), step, "{case}");
    }
}

#[test]
fn a_claim_that_must_switch_refuses_a_worktree_with_changes_not_committed_naming_them() {
    let cases: [(&str, &[&str], &str); 3] = [
        (
            "one file",
            &["src/a.rs"],
            "changes not committed: src/a.rs. Commit",
        ),
        (
            "atm's files left out of the list",
            &[".agentic-task-manager/tasks.json", "src/a.rs", "notes.md"],
            "changes not committed: src/a.rs, notes.md. Commit",
        ),
        (
            "past five, the rest counted",
            &["a", "b", "c", "d", "e", "f", "g"],
            "changes not committed: a, b, c, d, e and 2 more. Commit",
        ),
    ];
    for (case, files, says) in cases {
        for presence in [TaskBranchPresence::Absent, TaskBranchPresence::Present] {
            let error = branch_on_claim(
                Branches::Task,
                &key(),
                &branch("dev/v4"),
                &copy(Some("dev/v4"), files),
                presence,
            )
            .unwrap_err();
            let Error::Refused(text) = error else {
                panic!("{case}: {error:?}");
            };
            assert!(
                text.starts_with("ATM-12 is worked on its own branch, atm/ATM-12"),
                "{case}: {text}"
            );
            assert!(text.contains(says), "{case}: {text}");
            assert!(text.ends_with("then claim it again."), "{case}: {text}");
        }
    }
}

#[test]
fn approval_merges_a_tasks_branch_with_no_worktree_unless_one_has_the_shared_branch_or_they_conflict()
 {
    let clean = MergeTrial::Clean { tree: tree() };
    let conflicted = MergeTrial::Conflicted {
        paths: paths(&["src/a.rs", "src/b.rs"]),
    };
    let holder = worktree("/work/atm");
    let cases: [(
        &str,
        Branches,
        &MergeTrial,
        Vec<WorktreePath>,
        ApprovalMerge,
    ); 8] = [
        (
            "shared: nothing",
            Branches::Shared,
            &clean,
            vec![],
            ApprovalMerge::Nothing,
        ),
        (
            "shared: nothing, even with a conflict",
            Branches::Shared,
            &conflicted,
            vec![],
            ApprovalMerge::Nothing,
        ),
        (
            "task, merged already: nothing",
            Branches::Task,
            &MergeTrial::Contained,
            vec![],
            ApprovalMerge::Nothing,
        ),
        (
            "task, merged already, shared branch checked out: still nothing",
            Branches::Task,
            &MergeTrial::Contained,
            vec![holder.clone()],
            ApprovalMerge::Nothing,
        ),
        (
            "task, clean, checked out nowhere: the shared branch moved",
            Branches::Task,
            &clean,
            vec![],
            ApprovalMerge::MoveShared { tree: tree() },
        ),
        (
            "task, clean, checked out in a worktree: merged there",
            Branches::Task,
            &clean,
            vec![holder.clone()],
            ApprovalMerge::InWorktree(holder.clone()),
        ),
        (
            "task, clean, checked out in two: the first",
            Branches::Task,
            &clean,
            vec![holder.clone(), worktree("/work/atm-2")],
            ApprovalMerge::InWorktree(holder.clone()),
        ),
        (
            "task, conflicting: back to the agent with the files, wherever it is checked out",
            Branches::Task,
            &conflicted,
            vec![holder.clone()],
            ApprovalMerge::HandBack {
                paths: paths(&["src/a.rs", "src/b.rs"]),
            },
        ),
    ];
    for (case, branches, trial, holders, merge) in cases {
        assert_eq!(
            merge_on_approval(branches, trial, &holders),
            merge,
            "{case}"
        );
    }
}
