//! A review as a commit has its files (ATM-1159, ATM-1080): read from the commit, never the disk, only when its files
//! there differ from the base's.

use std::path::Path;

use atm_common::ObjectId;
use atm_common::test_dir::TestDir;
use atm_vcs::fake::FakeRepository;

use super::super::{COMMENTS_FILE, REVIEW_FILE, REVIEWS_DIR, as_committed, folder_name_of};
use super::folders::new_review;
use crate::code_review::{CommentKind, ReviewModel};
use crate::files::review_md;
use crate::model::{Actor, Anchor, Status};
use crate::records::{change_data, keep_opened, start_chain};
use crate::store::ReviewStore;
use crate::test_support::file_store;

/// A folder's files as it holds them now, by their names in it (`review.md`, `rounds/1.json`, …)
fn files_in(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    for name in [REVIEW_FILE, COMMENTS_FILE] {
        if let Ok(data) = std::fs::read(folder.join(name)) {
            files.push((name.to_owned(), data));
        }
    }
    for entry in std::fs::read_dir(folder.join("rounds")).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        files.push((
            format!("rounds/{name}"),
            std::fs::read(entry.path()).unwrap(),
        ));
    }
    files
}

/// A review waiting as this clone has it, and as another clone has it since, approved with Hakan's words: each with
/// its folder's files as the folder store wrote them
type Written = (ReviewModel, Vec<(String, Vec<u8>)>);

fn waiting_and_approved() -> (Written, Written) {
    let dir = TestDir::new();
    let mut store = file_store(&dir.path().join(atm_common::TASK_DIR));
    let header = keep_opened(&mut store, &new_review("Named")).unwrap();
    let review = store.review(&header.reference).unwrap();
    let folder = store.folder_of(review.identity());
    let here = (review.clone(), files_in(&folder));
    let hakan = Actor::from("Hakan Serce");
    start_chain(
        &mut store,
        &review,
        &Anchor::default(),
        CommentKind::Remark,
        "Good.",
        &hakan,
    )
    .unwrap();
    change_data(&mut store, &review, |data| data.status = Status::Approved).unwrap();
    let there = (store.review(&header.reference).unwrap(), files_in(&folder));
    (here, there)
}

/// `review`'s file `name`, from the repository's top
fn file(review: &ReviewModel, name: &str) -> String {
    format!(
        ".agentic-task-manager/{REVIEWS_DIR}/{}/{name}",
        folder_name_of(review.identity())
    )
}

/// `written`'s files from the repository's top; without `comments`, its comments file left out
fn files((review, files): &Written, comments: bool) -> Vec<(String, Vec<u8>)> {
    files
        .iter()
        .filter(|(name, _)| comments || name != COMMENTS_FILE)
        .map(|(name, data)| (file(review, name), data.clone()))
        .collect()
}

/// A commit on `repo`'s head writing `files`
fn commit(repo: &mut FakeRepository, name: &str, files: &[(String, Vec<u8>)]) -> ObjectId {
    let changes: Vec<(&str, Option<&[u8]>)> = files
        .iter()
        .map(|(path, data)| (path.as_str(), Some(data.as_slice())))
        .collect();
    repo.commit_on_head(name, name, &changes)
}

#[test]
fn a_review_whose_files_the_tip_changed_is_read_as_the_tip_has_it_with_its_own_rounds() {
    let (here, there) = waiting_and_approved();
    assert_eq!(there.0.chains().len(), 1);
    let mut repo = FakeRepository::default();
    let base = commit(&mut repo, "base", &files(&here, true));
    let tip = commit(&mut repo, "tip", &files(&there, true));
    let read = as_committed(&repo.handle(), &here.0, &base, &tip).unwrap();
    assert_eq!(read.data().status, Status::Approved);
    assert_eq!(read.chains(), there.0.chains());
    assert_eq!(
        read.rounds(),
        here.0.rounds(),
        "its rounds are this clone's"
    );
    // What the folder store answers, as any store is asked
    let dir = TestDir::new();
    let store = file_store(&dir.path().join(atm_common::TASK_DIR));
    let asked: &dyn ReviewStore = &store;
    assert_eq!(
        asked.as_committed(&repo.handle(), &here.0, &base, &tip),
        Some(read)
    );
}

#[test]
fn files_the_tip_left_as_they_were_read_nothing() {
    let (here, _) = waiting_and_approved();
    let mut repo = FakeRepository::default();
    let base = commit(&mut repo, "base", &files(&here, true));
    let tip = commit(&mut repo, "tip", &[("a.rs".into(), b"a\n".to_vec())]);
    assert_eq!(as_committed(&repo.handle(), &here.0, &base, &tip), None);
}

#[test]
fn a_tip_without_comments_reads_none_and_one_without_a_readable_header_reads_nothing() {
    let (here, there) = waiting_and_approved();
    let mut repo = FakeRepository::default();
    let base = commit(&mut repo, "base", &[("a.rs".into(), b"a\n".to_vec())]);
    let tip = commit(&mut repo, "tip", &files(&there, false));
    let read = as_committed(&repo.handle(), &here.0, &base, &tip).unwrap();
    assert_eq!(read.data().status, Status::Approved);
    assert_eq!(read.chains(), []);
    // A header file that isn't one, and one an older atm wrote (`atm db migrate` converts it first)
    let broken = commit(
        &mut repo,
        "broken",
        &[(file(&here.0, REVIEW_FILE), b"not a review".to_vec())],
    );
    assert_eq!(as_committed(&repo.handle(), &here.0, &tip, &broken), None);
    let older = review_md::write(&crate::wire::header(&here.0), "").unwrap();
    let older = commit(
        &mut repo,
        "older",
        &[(file(&here.0, REVIEW_FILE), older.into_bytes())],
    );
    assert_eq!(as_committed(&repo.handle(), &here.0, &tip, &older), None);
}
