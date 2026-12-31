use atm_common::test_dir::TestDir;
use atm_common::{Claim, CoordinationRecord, TASK_DIR, TaskId};

use super::JsonGitLocalRecord;
use crate::jsongit::claims::{claims_store_path, read_store};
use crate::jsongit::paths::{Paths, paths_at};
use crate::local_record::LocalRecord;
use crate::test_support::outside_git;

fn task_folder(dir: &TestDir) -> Paths {
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    paths_at(dir.path(), &outside_git()).unwrap()
}

fn claimed(task: &str) -> (TaskId, Claim) {
    (TaskId::parse(task).unwrap(), Claim::default())
}

#[test]
fn a_record_not_there_reads_empty_at_no_revision() {
    let dir = TestDir::new();
    let local = JsonGitLocalRecord::new(task_folder(&dir));
    assert_eq!(local.read(), CoordinationRecord::default());
    assert_eq!(local.revision(), None);
}

#[test]
fn it_runs_in_its_folder_on_the_branch_checked_out_there() {
    let dir = TestDir::new();
    let local = JsonGitLocalRecord::new(task_folder(&dir));
    let here = local.here();
    assert_eq!(
        here.worktree.map(|w| w.to_string()),
        Some(
            atm_common::WorktreePath::of(dir.path())
                .unwrap()
                .to_string()
        )
    );
    assert_eq!(here.branch, None, "outside git");
    std::fs::create_dir(dir.path().join(".git")).unwrap();
    std::fs::write(
        dir.path().join(".git").join("HEAD"),
        "ref: refs/heads/dev\n",
    )
    .unwrap();
    assert_eq!(
        local.here().branch.map(|b| b.to_string()),
        Some("dev".to_owned())
    );
}

#[test]
fn a_held_record_is_written_only_when_it_changed() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    let local = JsonGitLocalRecord::new(paths.clone());
    let held = local.hold().unwrap();
    assert!(
        !paths.dir.join(".lock").exists(),
        "the task folder's lock is the store's to take"
    );
    local.write(held).unwrap();
    assert!(
        !claims_store_path(&paths).exists(),
        "nothing changed, nothing written"
    );
    let mut held = local.hold().unwrap();
    let (task, claim) = claimed("T-1");
    held.record.set_claim(&task, &claim);
    let written = held.record.clone();
    local.write(held).unwrap();
    assert_eq!(read_store(&paths), written);
    assert_eq!(local.read(), written);
    assert!(local.revision().is_some());
}

#[test]
fn a_held_record_changed_but_not_its_claims_is_written_leaving_the_claims_snapshot_be() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    let local = JsonGitLocalRecord::new(paths.clone());
    let mut held = local.hold().unwrap();
    held.record.set_hint("archive", "2026-05-01");
    let written = held.record.clone();
    local.write(held).unwrap();
    assert_eq!(read_store(&paths), written);
    assert!(!paths.dir.join("claims.json").exists(), "no snapshot made");
    let mut held = local.hold().unwrap();
    let (task, claim) = claimed("T-1");
    held.record.set_claim(&task, &claim);
    local.write(held).unwrap();
    assert!(paths.dir.join("claims.json").exists(), "a claim's snapshot");
}

#[test]
fn in_a_repository_a_held_record_is_locked_in_the_common_git_folder() {
    let dir = TestDir::new();
    std::fs::create_dir(dir.path().join(TASK_DIR)).unwrap();
    let script = std::sync::Arc::new(
        atm_fs::git::scripted::ScriptedGit::new()
            .answers(&["rev-parse", "--git-common-dir"], "./.git\n"),
    );
    let paths = Paths {
        git: crate::test_support::scripted(&script),
        ..paths_at(dir.path(), &outside_git()).unwrap()
    };
    let common = dir.path().join(".git").join("atm");
    std::fs::create_dir_all(&common).unwrap();
    let local = JsonGitLocalRecord::new(paths);
    let held = local.hold().unwrap();
    assert!(common.join(".lock").is_dir(), "locked while held");
    local.write(held).unwrap();
    assert!(!common.join(".lock").exists(), "let go once written");
}

#[test]
fn an_unreadable_record_refuses_to_be_held() {
    let dir = TestDir::new();
    let paths = task_folder(&dir);
    std::fs::write(claims_store_path(&paths), "[]").unwrap();
    let local = JsonGitLocalRecord::new(paths);
    let error = local.hold().err().unwrap().to_string();
    assert!(error.contains("can't be read"), "{error}");
    assert_eq!(local.read(), CoordinationRecord::default());
}

#[test]
fn a_record_whose_folder_isnt_there_yet_can_be_subscribed_to() {
    let dir = TestDir::new();
    let local = JsonGitLocalRecord::new(Paths {
        root: dir.path().to_path_buf(),
        dir: dir.path().join(TASK_DIR),
        tasks: dir.path().join(TASK_DIR).join("tasks.json"),
        git: outside_git(),
        collection: atm_common::Collection::Tasks,
    });
    assert!(local.subscribe(std::sync::Arc::new(|| {})).is_ok());
}
