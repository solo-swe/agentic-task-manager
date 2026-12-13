//! The file backend's own cases: its folder in the state folder, made when there is none, its files readable by their
//! owner only, changes at once all kept, and what can't be read or written said so. What every backend promises is
//! `draft_store::tests`.

use std::path::PathBuf;

use atm_common::PathText;
use atm_common::review::ReviewId;
use atm_common::test_dir::TestDir;

use super::{DRAFTS_FOLDER, FileDraftStore};
use crate::draft_store::{DraftKey, DraftStore};

fn key() -> DraftKey {
    DraftKey {
        project: Some(PathBuf::from("/a")),
        review: ReviewId("r1".into()),
        person: "Hakan".into(),
    }
}

fn add(store: &FileDraftStore, body: &str) -> atm_common::Result<()> {
    store.update(&key(), &mut |list| {
        list.push(
            atm_common::Instant::parse("2026-05-01T08:00:00Z").unwrap(),
            body.into(),
            atm_common::review_draft::Place::Reply {
                to: atm_common::review::CommentId("c1".into()),
            },
            false,
        );
        Ok(())
    })
}

/// The one drafts file in `dir`'s drafts folder.
fn the_file(dir: &TestDir) -> PathBuf {
    let files: Vec<PathBuf> = std::fs::read_dir(dir.path().join(DRAFTS_FOLDER))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files[0].clone()
}

#[test]
fn a_change_writes_a_file_of_the_owners_in_a_drafts_folder_made_for_it() {
    let dir = TestDir::new();
    let store = FileDraftStore::at(dir.path());
    add(&store, "One.").unwrap();
    let file = the_file(&dir);
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    assert!(!name.contains("Hakan"), "no name in it: {name}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

/// ATM-674, audit R11: drafts added at once (two tabs, the dashboard and a terminal) are all kept, each its own number
#[test]
fn changes_at_once_are_all_kept() {
    let dir = TestDir::new();
    std::thread::scope(|scope| {
        for n in 0..8 {
            let home = dir.path().to_path_buf();
            scope.spawn(move || add(&FileDraftStore::at(&home), &format!("Draft {n}.")).unwrap());
        }
    });
    let kept = FileDraftStore::at(dir.path()).drafts(&key()).unwrap();
    let mut ids: Vec<String> = kept.drafts.iter().map(|d| d.id.0.clone()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!((kept.drafts.len(), ids.len(), kept.next), (8, 8, 8));
}

#[test]
fn drafts_that_cant_be_read_are_said_so() {
    let dir = TestDir::new();
    let store = FileDraftStore::at(dir.path());
    add(&store, "One.").unwrap();
    let file = the_file(&dir);
    // The file named as atm shows a path, `/` between every part (T-480, ATM-995)
    let cant_read = format!("the drafts in {} can't be read: ", file.shown());
    std::fs::write(&file, "not json").unwrap();
    for error in [
        store.drafts(&key()).unwrap_err().to_string(),
        add(&store, "Two.").unwrap_err().to_string(),
    ] {
        assert!(error.starts_with(&cant_read), "{error}");
    }
    // One that isn't a file at all
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    std::fs::write(file.join("inside"), "x").unwrap();
    let error = store.drafts(&key()).unwrap_err().to_string();
    assert!(error.starts_with(&cant_read), "{error}");
    // Nor written over
    let error = FileDraftStore::write(&file, &atm_common::review_draft::DraftList::default())
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with(&format!(
            "the drafts in {} can't be written: ",
            file.shown()
        )),
        "{error}"
    );
}

#[test]
fn a_drafts_folder_that_cant_be_made_is_said_so() {
    let dir = TestDir::new();
    // A file where the drafts folder would be
    std::fs::write(dir.path().join(DRAFTS_FOLDER), "").unwrap();
    let error = add(&FileDraftStore::at(dir.path()), "One.")
        .unwrap_err()
        .to_string();
    assert!(
        error.starts_with(&format!(
            "{} can't be made: ",
            dir.path().join(DRAFTS_FOLDER).shown()
        )),
        "{error}"
    );
}
