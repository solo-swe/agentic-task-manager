//! Committing a task's files and recording a commit (ATM-918), on a fake repository and the in-memory store: what goes
//! in a commit, its message, which commits can be recorded, another agent's files refused. Through git, the CLI suite.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use atm_common::{Error, FixedClock, Result, TASK_DIR};
use atm_db::MemoryStore;
use atm_vcs::Rev;
use serde_json::{Map, Value, json};

use super::{CommitRepository, commit_task, ensure_repository, folder_changes, record_commit};
use crate::project::Project;

/// A repository that commits nothing: it answers what it was given and records each commit asked of it.
#[derive(Default)]
struct FakeRepository {
    not_a_repository: bool,
    /// Files git knows: tracked ones, and others there
    tracked: Vec<String>,
    present: Vec<String>,
    /// What `changes_under` finds
    changed: Vec<String>,
    /// Commits by name (a branch, a short SHA) to their SHA, each with its message and whether `HEAD` has it
    commits: HashMap<String, (String, String, bool)>,
    remote: Option<String>,
    refuse_commit: Option<String>,
    committed: RefCell<Vec<(Vec<String>, String)>>,
}

impl CommitRepository for FakeRepository {
    fn in_repository(&self) -> bool {
        !self.not_a_repository
    }
    fn paths(&self, files: &[String], _cwd: Option<&std::path::Path>) -> Result<Vec<String>> {
        match files.iter().find(|f| f.starts_with("../")) {
            Some(outside) => Err(Error::Invalid(format!(
                "{outside} is outside the repository"
            ))),
            None => Ok(files.to_vec()),
        }
    }
    fn changes_under(&self, _: &[String], _: Option<&std::path::Path>) -> Result<Vec<String>> {
        Ok(self.changed.clone())
    }
    fn tracked(&self, relative: &str) -> Option<bool> {
        Some(self.tracked.iter().any(|t| t == relative))
    }
    fn file_stamp(&self, relative: &str) -> Option<(u64, u128)> {
        self.present.iter().any(|p| p == relative).then_some((1, 1))
    }
    fn commit(&self, files: &[String], message: &str) -> Result<String> {
        if let Some(why) = &self.refuse_commit {
            return Err(Error::failed(why.clone()));
        }
        self.committed
            .borrow_mut()
            .push((files.to_vec(), message.to_owned()));
        Ok("c0ffee".repeat(6) + "c0ff")
    }
    fn resolve(&self, rev: &Rev) -> Option<String> {
        self.commits
            .get(rev.as_str())
            .map(|(sha, _, _)| sha.clone())
    }
    fn in_history(&self, sha: &Rev) -> bool {
        self.commits
            .values()
            .any(|(s, _, on_head)| s == sha.as_str() && *on_head)
    }
    fn message(&self, sha: &Rev) -> Result<String> {
        self.commits
            .values()
            .find(|(s, _, _)| s == sha.as_str())
            .map(|(_, message, _)| message.clone())
            .ok_or_else(|| Error::NotFound(sha.to_string()))
    }
    fn remote_url(&self) -> Option<String> {
        self.remote.clone()
    }
}

const NOW: i64 = 1_777_622_400;

#[allow(clippy::needless_pass_by_value)] // reason: the tests build the values inline, with json!
fn project(meta: Value, claims: Value, actor: &str) -> Project {
    let task = |v: Value| v.as_object().unwrap().clone();
    let tasks = vec![
        task(json!({"id": "T-1", "name": "Fix it", "type": "bugfix", "status": "in_progress"})),
        task(
            json!({"id": "T-2", "name": "Other", "status": "in_progress", "files": ["src/shared/"]}),
        ),
    ];
    let archived = vec![task(json!({"id": "T-0", "status": "done"}))];
    let store = MemoryStore::new(tasks, archived, meta.as_object().unwrap_or(&Map::new()))
        .unwrap()
        .with_claims(task(json!({ "claims": claims })));
    Project::new(Box::new(store))
        .with_actor(Some(actor.into()))
        .with_clock(Arc::new(FixedClock::at(NOW)))
}

fn plain() -> Project {
    project(json!({}), json!({}), "claude:me")
}

const SHA: &str = "0123456789abcdef0123456789abcdef01234567";

#[test]
fn a_commit_is_the_files_named_with_the_task_file_and_the_inbox_when_git_has_it() {
    let mut p = plain();
    let inbox = format!("{TASK_DIR}/inbox.json");
    let vcs = FakeRepository {
        tracked: vec![inbox.clone()],
        ..FakeRepository::default()
    };
    let made = commit_task(&mut p, Some(&vcs), "T-1", &["src/a.rs".into()], None).unwrap();
    let (files, message) = vcs.committed.borrow()[0].clone();
    assert_eq!(
        files,
        [
            "src/a.rs".to_string(),
            format!("{TASK_DIR}/tasks.json"),
            inbox
        ]
    );
    assert_eq!(message, "feat(T-1): Fix it");
    assert_eq!(made["message"], json!("feat(T-1): Fix it"));
    // Recorded on the task, as the project's actor, at its clock's time
    let task = p.store().get_task("T-1").unwrap().unwrap().clone();
    assert_eq!(task["commit"], made["commit"]);
    assert_eq!(task["updated_at"], json!("2026-05-01T08:00:00Z"));
}

#[test]
fn the_workflows_template_and_trailer_rule_make_the_message() {
    let meta = json!({"workflow": {"type": "direct", "commit_template": "{type}({id}): {name}\n\nCo-Authored-By: x", "trailers": "forbid"}});
    let mut p = project(meta, json!({}), "claude:me");
    let vcs = FakeRepository::default();
    commit_task(&mut p, Some(&vcs), "T-1", &["a".into()], None).unwrap();
    assert_eq!(vcs.committed.borrow()[0].1, "bugfix(T-1): Fix it");
    // A message given replaces the template, its fields filled the same way
    commit_task(
        &mut p,
        Some(&vcs),
        "T-1",
        &["a".into()],
        Some("{name} ({uuid})"),
    )
    .unwrap();
    assert_eq!(vcs.committed.borrow()[1].1, "Fix it (T-1)");
}

#[test]
fn a_commit_is_refused_without_git_files_a_live_task_or_a_message() {
    let vcs = FakeRepository::default();
    let outside = FakeRepository {
        not_a_repository: true,
        ..FakeRepository::default()
    };
    let refused =
        |p: &mut Project, vcs: Option<&FakeRepository>, id: &str, files: &[String], message| {
            commit_task(p, vcs, id, files, message)
                .unwrap_err()
                .to_string()
        };
    let mut p = plain();
    let a = ["a".to_string()];
    assert_eq!(
        refused(&mut p, None, "T-1", &a, None),
        "atm vcs commit needs a git repository"
    );
    assert_eq!(
        refused(&mut p, Some(&outside), "T-1", &a, None),
        "atm vcs commit needs a git repository"
    );
    assert!(
        refused(&mut p, Some(&vcs), "T-1", &[], None).starts_with("atm vcs commit needs --file")
    );
    assert!(refused(&mut p, Some(&vcs), "T-9", &a, None).contains("T-9"));
    assert!(refused(&mut p, Some(&vcs), "T-0", &a, None).contains("archived"));
    assert_eq!(
        refused(&mut p, Some(&vcs), "T-1", &a, Some("  ")),
        "the commit message is empty"
    );
    assert!(refused(&mut p, Some(&vcs), "T-1", &["../x".into()], None).contains("outside"));
    assert!(vcs.committed.borrow().is_empty(), "nothing committed");
    // What git refuses, and the task left as it was
    let hooked = FakeRepository {
        refuse_commit: Some("the pre-commit hook said no".into()),
        ..FakeRepository::default()
    };
    assert_eq!(
        refused(&mut p, Some(&hooked), "T-1", &a, None),
        "the pre-commit hook said no"
    );
    assert!(
        p.store()
            .get_task("T-1")
            .unwrap()
            .unwrap()
            .get("commit")
            .is_none()
    );
}

#[test]
fn a_folder_with_a_file_another_agents_claimed_task_lists_is_refused() {
    let claims = json!({"T-2": {"task": "T-2", "agent": "claude:other", "lease_expires_at": "2099-01-01T00:00:00Z"}});
    let vcs = FakeRepository {
        changed: vec!["src/mine.rs".into(), "src/shared/x.rs".into()],
        ..FakeRepository::default()
    };
    let p = project(json!({}), claims.clone(), "claude:me");
    let refused = folder_changes(
        &p,
        Some(&vcs),
        "T-1",
        &["src".into()],
        std::path::Path::new("."),
    )
    .unwrap_err();
    assert_eq!(
        refused.to_string(),
        "--dir would commit src/shared/x.rs, which T-2 lists (src/shared/), claimed by claude:other: name your own files with --file"
    );
    // Its own claim, the claimed task's own commit, and a folder holding none of its files: taken
    let mine = project(json!({}), claims.clone(), "claude:other");
    assert!(
        folder_changes(
            &mine,
            Some(&vcs),
            "T-1",
            &["src".into()],
            std::path::Path::new(".")
        )
        .is_ok()
    );
    assert!(
        folder_changes(
            &p,
            Some(&vcs),
            "T-2",
            &["src".into()],
            std::path::Path::new(".")
        )
        .is_ok()
    );
    let elsewhere = FakeRepository {
        changed: vec!["src/shared.rs".into()],
        ..FakeRepository::default()
    };
    assert_eq!(
        folder_changes(
            &p,
            Some(&elsewhere),
            "T-1",
            &["src".into()],
            std::path::Path::new(".")
        )
        .unwrap(),
        ["src/shared.rs"]
    );
}

fn with_commit(name: &str, message: &str, on_head: bool) -> FakeRepository {
    FakeRepository {
        commits: HashMap::from([(
            name.to_owned(),
            (SHA.to_owned(), message.to_owned(), on_head),
        )]),
        ..FakeRepository::default()
    }
}

#[test]
fn a_commit_on_the_branch_is_recorded_with_a_hint_when_its_message_names_another_task() {
    let mut p = plain();
    let named = with_commit("abc1234", "fix(T-1): the fix\n\nbody", true);
    let recorded = record_commit(&mut p, Some(&named), "T-1", "abc1234").unwrap();
    assert_eq!(
        recorded,
        json!({"task": "T-1", "commit": SHA, "recorded": true, "summary": "fix(T-1): the fix", "hint": null})
    );
    assert_eq!(
        p.store().get_task("T-1").unwrap().unwrap()["commit"],
        json!(SHA)
    );
    let unnamed = with_commit("abc1234", "fix(T-12): another", true);
    let recorded = record_commit(&mut p, Some(&unnamed), "T-1", "abc1234").unwrap();
    assert_eq!(
        recorded["hint"],
        json!("its message doesn't mention T-1: is it the task's commit?")
    );
}

#[test]
fn a_commit_is_recorded_only_when_it_is_one_on_the_current_branch() {
    let mut p = plain();
    let off_branch = with_commit("abc1234", "fix(T-1)", false);
    let refused = |vcs: &FakeRepository, rev: &str, p: &mut Project| {
        record_commit(p, Some(vcs), "T-1", rev).unwrap_err()
    };
    let option = refused(&off_branch, "--all", &mut p);
    assert!(matches!(option, Error::Invalid(_)));
    assert_eq!(
        option.to_string(),
        "--record takes a revision, not an option: '--all'"
    );
    assert_eq!(
        refused(&off_branch, "nope", &mut p).to_string(),
        "no commit nope in this repository"
    );
    assert_eq!(
        refused(&off_branch, "abc1234", &mut p).to_string(),
        "0123456 is not on the current branch (an ancestor of HEAD)"
    );
    assert!(
        p.store()
            .get_task("T-1")
            .unwrap()
            .unwrap()
            .get("commit")
            .is_none()
    );
}

#[test]
fn the_repositorys_address_is_filled_from_the_remote_only_when_there_is_none() {
    let vcs = FakeRepository {
        remote: Some("git@github.com:solo/atm.git".into()),
        ..FakeRepository::default()
    };
    let mut p = plain();
    assert_eq!(
        ensure_repository(&mut p, Some(&vcs)).unwrap().as_deref(),
        Some("https://github.com/solo/atm")
    );
    assert_eq!(
        p.store().document().unwrap()["meta"]["repository"],
        json!("https://github.com/solo/atm")
    );
    let mut set = project(
        json!({"repository": "https://example.com/x"}),
        json!({}),
        "claude:me",
    );
    assert_eq!(ensure_repository(&mut set, Some(&vcs)).unwrap(), None);
    for nothing in [None, Some(&FakeRepository::default())] {
        assert_eq!(ensure_repository(&mut plain(), nothing).unwrap(), None);
    }
}
