//! Which task a review's key names, read from a project's files and git history, for real.

use std::path::{Path, PathBuf};

use atm_review::code_review::ReviewModel;
use atm_review::folder::FileStore;
use atm_review::{Actor, NewReview, NewRound, Patch, ReviewFilter, ReviewStore, RoundKind, Status};
use serde_json::{Value, json};

use super::*;

const A: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8001";
const B: &str = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8002";

struct Dir(PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn dir() -> Dir {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let count = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "atm-lib-review-keys-{}-{count}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(path.join(TASK_DIR)).unwrap();
    // Without Windows' `\\?\` prefix, as atm and git name the folder
    Dir(atm_common::pathtext::canonical(&path).unwrap())
}
fn git(args: &[&str], cwd: &Path) {
    let mut all = vec!["-c", "user.name=t", "-c", "user.email=t@example.com"];
    all.extend_from_slice(args);
    assert!(
        atm_db::git::Git::system().ask(&all, cwd).is_some(),
        "git {args:?}"
    );
}
fn write_tasks(root: &Path, tasks: &Value) {
    let document = json!({ "meta": { "project": "Keys", "format": 2, "key": "ATM", "next_number": 14 }, "tasks": tasks });
    std::fs::write(root.join(TASK_DIR).join("tasks.json"), document.to_string()).unwrap();
}
fn task(id: &str, number: u64, aliases: &[&str]) -> Value {
    json!({ "id": id, "number": number, "aliases": aliases, "name": id, "type": "feature", "status": "todo" })
}
/// The project in `root`, opened in an atm of memory parts on the machine's git, whose state folder (never written
/// here) is in it
fn opened(root: &Path) -> Project {
    crate::runtime::MemoryRuntime::default()
        .with_state_dir(root)
        .runtime()
        .with_git(atm_db::git::Git::system())
        .open_project(&atm_common::ProjectAddress::of_folder(root), false)
        .unwrap()
}
/// A review of files (no commit of its own) naming ATM-12
fn review_of_files(store: &mut FileStore) -> ReviewModel {
    review(store, RoundKind::Files)
}
/// A review naming ATM-12, its first round `kind`
fn review(store: &mut FileStore, kind: RoundKind) -> ReviewModel {
    try_review(store, kind).unwrap()
}

/// A review naming ATM-12, its first round `kind`, as the store reads it back, or why the store refused it
fn try_review(store: &mut FileStore, kind: RoundKind) -> atm_common::Result<ReviewModel> {
    let created = atm_review::records::keep_opened(
        store,
        &NewReview {
            title: "Files".into(),
            summary: String::new(),
            tasks: vec![atm_common::TaskHandle::parse("ATM-12").unwrap()],
            author: Some(Actor::from("claude:a")),
            reviewers: Vec::new(),
            baseline: None,
            status: Status::Waiting,
            first: NewRound {
                kind,
                submodule: None,
                files: Vec::new(),
                patch: Patch::default(),
                by: Actor::from("claude:a"),
                note: None,
            },
        },
    )?;
    store.review(&created.reference)
}

/// A clash moved A off 12 (ATM-13 now, ATM-12 its alias); B holds 12. A review committed while A held 12 means A
/// by ATM-12, read at the commit that added its review.md; one never committed can't tell, and keeps today's rule
#[test]
fn an_old_key_another_task_holds_now_is_the_task_that_held_it_at_the_reviews_commit() {
    let dir = dir();
    let root = &dir.0;
    git(&["init", "-q", "-b", "main"], root);
    write_tasks(root, &json!([task(A, 12, &[])]));
    let mut store = FileStore::open(&root.join(TASK_DIR))
        .unwrap()
        .with_clock(std::sync::Arc::new(atm_common::SystemClock))
        .with_git(atm_db::git::Git::system());
    let committed = review_of_files(&mut store);
    git(&["add", "-A"], root);
    git(&["commit", "-q", "-m", "A and its review"], root);
    // The merge: A moved to 13, B holds 12 (uncommitted, as a merge leaves it before its commit)
    write_tasks(root, &json!([task(A, 13, &["ATM-12"]), task(B, 12, &[])]));
    let never_committed = review_of_files(&mut store);
    let project = opened(root);
    // A key as a review names it: an old review's mark dropped as its file is read
    let of = |review: &ReviewModel, key: &str| {
        let key = crate::reviews::task_handle(key).unwrap();
        task_of(&project, Some(&store), review, &key).unwrap()
    };
    assert_eq!(of(&committed, "ATM-12"), A, "the task that held 12 then");
    assert_eq!(of(&committed, "atm-12"), A, "any case");
    assert_eq!(of(&committed, "~ATM-12"), A, "an old review's mark");
    assert_eq!(
        of(&never_committed, "ATM-12"),
        B,
        "nothing to read: the holder now"
    );
    // Without the review's folder, as every command resolves it
    assert_eq!(
        task_of(
            &project,
            None,
            &committed,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        B
    );
    // Not ambiguous: no git read needed, the same answer either way
    assert_eq!(of(&committed, "ATM-13"), A);
    assert_eq!(of(&committed, B), B);
    assert!(
        task_of(
            &project,
            Some(&store),
            &committed,
            &atm_common::TaskHandle::parse("ATM-99").unwrap()
        )
        .is_err()
    );
    assert_eq!(
        store.list(&ReviewFilter::default()).unwrap().len(),
        2,
        "nothing rewritten"
    );
}

/// A round's commit is a full SHA: `HEAD` (or an option) is refused as the round is kept (ATM-659: never given to
/// git), and a round by its SHA is read
#[test]
fn a_rounds_commit_is_read_only_when_it_is_a_full_sha() {
    let dir = dir();
    let root = &dir.0;
    git(&["init", "-q", "-b", "main"], root);
    write_tasks(root, &json!([task(A, 12, &[])]));
    git(&["add", "-A"], root);
    git(&["commit", "-q", "-m", "A held 12"], root);
    write_tasks(root, &json!([task(A, 13, &["ATM-12"]), task(B, 12, &[])]));
    let mut store = FileStore::open(&root.join(TASK_DIR))
        .unwrap()
        .with_clock(std::sync::Arc::new(atm_common::SystemClock))
        .with_git(atm_db::git::Git::system());
    let project = opened(root);
    for head in ["HEAD", "main", "--output=x", "HEAD~0"] {
        let refused = try_review(
            &mut store,
            RoundKind::Range {
                base: head.into(),
                head: head.into(),
            },
        )
        .unwrap_err();
        assert!(
            refused.to_string().contains("isn't a commit's full ID"),
            "{head}: {refused}"
        );
    }
    assert_eq!(
        store.list(&ReviewFilter::default()).unwrap().len(),
        0,
        "none kept"
    );
    // The same commit by its SHA is read: A held 12 there
    let sha = atm_db::git::Git::system()
        .ask(&["rev-parse", "HEAD"], root)
        .unwrap();
    let by_sha = review(
        &mut store,
        RoundKind::Range {
            base: sha.trim().into(),
            head: sha.trim().into(),
        },
    );
    assert_eq!(
        task_of(
            &project,
            Some(&store),
            &by_sha,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        A
    );
}

/// At the review's commit a third task held the number (neither the holder now nor one that moved off it): the
/// commit doesn't help, and the key means the holder now
#[test]
fn a_commit_naming_neither_task_leaves_the_holder_now() {
    let dir = dir();
    let root = &dir.0;
    let other = "0193a5b2-7c1d-7e2f-8a3b-4c5d6e7f8003";
    git(&["init", "-q", "-b", "main"], root);
    write_tasks(root, &json!([task(other, 12, &[])]));
    let mut store = FileStore::open(&root.join(TASK_DIR))
        .unwrap()
        .with_clock(std::sync::Arc::new(atm_common::SystemClock))
        .with_git(atm_db::git::Git::system());
    let files = review_of_files(&mut store);
    git(&["add", "-A"], root);
    git(&["commit", "-q", "-m", "another task held 12"], root);
    write_tasks(root, &json!([task(A, 13, &["ATM-12"]), task(B, 12, &[])]));
    let project = opened(root);
    assert_eq!(
        task_of(
            &project,
            Some(&store),
            &files,
            &atm_common::TaskHandle::parse("ATM-12").unwrap()
        )
        .unwrap(),
        B
    );
}
