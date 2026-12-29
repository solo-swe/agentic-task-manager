use std::sync::Arc;

use atm_vcs::{MockVersionControl, Vcs};

use super::super::test_support::{HAKAN, in_progress, new_live, project, review, task, tasks};
use super::subscribe_working_copy;
use crate::project::Project;
use crate::reviews::{ReviewRef, Status, Verdict, create_live, submit};

fn live() -> Project {
    let mut p = project(&tasks(&[in_progress("T-1")]), HAKAN);
    create_live(&mut p, new_live(HAKAN)).unwrap();
    p
}

fn cr1() -> ReviewRef {
    ReviewRef("CR-1".into())
}

#[test]
fn a_live_review_is_never_approved_and_its_refusal_writes_nothing() {
    let mut p = live();
    let refused = submit(&mut p, &cr1(), Verdict::Approve, None, None).unwrap_err();
    assert!(refused.to_string().contains("never approved"), "{refused}");
    let after = review(&p, "CR-1");
    assert_eq!(
        (after.header.status, after.rounds.len(), after.chains.len()),
        (Status::Live, 0, 0)
    );
    assert_eq!(task(&p, "T-1")["status"].as_str(), Some("in_progress"));
}

#[test]
fn a_change_a_review_could_show_is_under_the_copy_outside_git_and_atms_folder() {
    use std::path::{Path, PathBuf};
    let root = Path::new("/w");
    let paths: Vec<PathBuf> = [
        "/w/src/a.rs",
        "/w/.git/index",
        "/w/.agentic-task-manager/tasks.json",
        "/elsewhere/b.rs",
        "/w",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    let shown: Vec<String> = super::reviewable(root, &paths)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(shown, ["src/a.rs"]);
    for (ignored, shows) in [(false, true), (true, false)] {
        let mut git = MockVersionControl::new();
        git.expect_any_not_ignored().returning(move |files| {
            assert_eq!(
                files.iter().map(ToString::to_string).collect::<Vec<_>>(),
                ["src/a.rs"]
            );
            !ignored
        });
        assert_eq!(
            super::shows_change(&Vcs::new(Arc::new(git)), root, &paths),
            shows
        );
    }
}

#[test]
fn the_working_copy_is_watched_only_in_git_and_in_a_folder() {
    let mut git = MockVersionControl::new();
    git.expect_in_repository().return_const(true);
    git.expect_shown_folder().return_const(None);
    let p = super::super::test_support::project_on(&tasks(&[]), HAKAN, Vcs::new(Arc::new(git)));
    let refused = subscribe_working_copy(&p, Arc::new(|| {})).err().unwrap();
    assert_eq!(refused.to_string(), "this project has no folder to watch");
    let outside = project(&tasks(&[]), HAKAN);
    let refused = subscribe_working_copy(&outside, Arc::new(|| {}))
        .err()
        .unwrap();
    assert_eq!(
        refused.to_string(),
        "reviews are of changes in git: this project isn't in a git repository"
    );
}
