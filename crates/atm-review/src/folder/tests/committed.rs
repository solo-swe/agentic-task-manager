//! A review as a commit has its files (ATM-1159, ATM-1080): read from the commit, never the disk, only when its files
//! there differ from the base's.

use atm_common::ObjectId;
use atm_vcs::fake::FakeRepository;

use super::super::{COMMENTS_FILE, REVIEW_FILE, REVIEWS_DIR, as_committed, folder_name_of};
use super::folders::new_review;
use crate::files::{comments_md, review_md};
use crate::memory::MemoryStore;
use crate::model::{Actor, Anchor, Review, Status};
use crate::store::ReviewStore;

/// A review waiting as this clone has it, and as another clone has it since, approved with Hakan's words
fn waiting_and_approved() -> (Review, Review) {
    let mut store = MemoryStore::new();
    let header = store.create_review(new_review("Named")).unwrap();
    let here = store.get_review(&header.reference).unwrap();
    let hakan = Actor::from("Hakan Serce");
    store
        .add_comment(&header.id, Anchor::default(), "Good.", &hakan)
        .unwrap();
    store
        .set_status(&header.id, Status::Approved, &hakan)
        .unwrap();
    let mut there = store.get_review(&header.reference).unwrap();
    there.rounds = Vec::new();
    (here, there)
}

/// `review`'s file `name`, from the repository's top
fn file(review: &Review, name: &str) -> String {
    format!(
        ".agentic-task-manager/{REVIEWS_DIR}/{}/{name}",
        folder_name_of(&review.header)
    )
}

/// `review`'s header file and, with `comments`, its comments file, as the folder store writes them
fn files(review: &Review, comments: bool) -> Vec<(String, Vec<u8>)> {
    let mut files = vec![(
        file(review, REVIEW_FILE),
        review_md::write(&review.header, &review.summary)
            .unwrap()
            .into_bytes(),
    )];
    if comments {
        let kept = comments_md::CommentsFile {
            chains: review.chains.clone(),
            unread: Vec::new(),
        };
        files.push((
            file(review, COMMENTS_FILE),
            comments_md::write(&kept).into_bytes(),
        ));
    }
    files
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
    assert_eq!(there.chains.len(), 1);
    let mut repo = FakeRepository::default();
    let base = commit(&mut repo, "base", &files(&here, true));
    let tip = commit(&mut repo, "tip", &files(&there, true));
    let read = as_committed(&repo.handle(), &here, &base, &tip).unwrap();
    assert_eq!(read.header.status, Status::Approved);
    assert_eq!(read.chains, there.chains);
    assert_eq!(read.rounds, here.rounds, "its rounds are this clone's");
    // What the folder store answers, as any store is asked
    let dir = atm_common::test_dir::TestDir::new();
    let store = crate::test_support::file_store(&dir.path().join(atm_common::TASK_DIR));
    let asked: &dyn crate::store::ReviewStore = &store;
    assert_eq!(
        asked.as_committed(&repo.handle(), &here, &base, &tip),
        Some(read)
    );
}

#[test]
fn files_the_tip_left_as_they_were_read_nothing() {
    let (here, _) = waiting_and_approved();
    let mut repo = FakeRepository::default();
    let base = commit(&mut repo, "base", &files(&here, true));
    let tip = commit(&mut repo, "tip", &[("a.rs".into(), b"a\n".to_vec())]);
    assert_eq!(as_committed(&repo.handle(), &here, &base, &tip), None);
}

#[test]
fn a_tip_without_comments_reads_none_and_one_without_a_readable_header_reads_nothing() {
    let (here, there) = waiting_and_approved();
    let mut repo = FakeRepository::default();
    let base = commit(&mut repo, "base", &[("a.rs".into(), b"a\n".to_vec())]);
    let tip = commit(&mut repo, "tip", &files(&there, false));
    let read = as_committed(&repo.handle(), &here, &base, &tip).unwrap();
    assert_eq!(read.header.status, Status::Approved);
    assert_eq!(read.chains, Vec::new());
    // A header file that isn't one
    let broken = commit(
        &mut repo,
        "broken",
        &[(file(&here, REVIEW_FILE), b"not a review".to_vec())],
    );
    assert_eq!(as_committed(&repo.handle(), &here, &tip, &broken), None);
}
