//! What every drafts backend promises: none kept at first, a change kept for its key only, a refused change keeping
//! nothing. Run on each backend; the file one's own cases are `files::tests`.

use std::path::PathBuf;

use atm_common::review::{ReviewId, Side};
use atm_common::review_draft::{DraftList, Place};
use atm_common::test_dir::TestDir;
use atm_common::{Error, Instant};

use super::{DraftKey, DraftStore, FileDraftStore, MemoryDraftStore};

fn key(project: Option<&str>, review: &str, person: &str) -> DraftKey {
    DraftKey {
        project: project.map(PathBuf::from),
        review: ReviewId(review.into()),
        person: person.into(),
    }
}

fn add(store: &dyn DraftStore, key: &DraftKey, body: &str) {
    store
        .update(key, &mut |list| {
            list.push(
                Instant::parse("2026-05-01T08:00:00Z").unwrap(),
                body.into(),
                Place::Comment {
                    path: None,
                    lines: None,
                    side: Side::New,
                    quote: None,
                    round: Some(1),
                },
                false,
            );
            Ok(())
        })
        .unwrap();
}

fn bodies(store: &dyn DraftStore, key: &DraftKey) -> Vec<String> {
    store
        .drafts(key)
        .unwrap()
        .drafts
        .into_iter()
        .map(|d| d.body)
        .collect()
}

fn each_backend(check: impl Fn(&dyn DraftStore)) {
    check(&MemoryDraftStore::default());
    let dir = TestDir::new();
    check(&FileDraftStore::at(dir.path()));
}

#[test]
fn none_are_kept_at_first() {
    each_backend(|store| {
        assert_eq!(
            store.drafts(&key(Some("/a"), "r1", "Hakan")).unwrap(),
            DraftList::default()
        );
    });
}

#[test]
fn a_change_is_kept_for_its_key_only() {
    each_backend(|store| {
        let mine = key(Some("/a"), "r1", "Hakan");
        add(store, &mine, "One.");
        add(store, &mine, "Two.");
        assert_eq!(bodies(store, &mine), ["One.", "Two."]);
        for other in [
            key(Some("/a"), "r1", "Ana"),
            key(Some("/a"), "r2", "Hakan"),
            key(Some("/b"), "r1", "Hakan"),
            key(None, "r1", "Hakan"),
        ] {
            assert!(bodies(store, &other).is_empty(), "{other:?}");
        }
        // A project in memory has drafts of its own too
        let memory = key(None, "r1", "Hakan");
        add(store, &memory, "Here.");
        assert_eq!(bodies(store, &memory), ["Here."]);
    });
}

#[test]
fn a_refused_change_keeps_nothing() {
    each_backend(|store| {
        let mine = key(Some("/a"), "r1", "Hakan");
        add(store, &mine, "One.");
        let refused = store
            .update(&mine, &mut |list| {
                list.drafts.clear();
                Err(Error::Invalid("no".into()))
            })
            .unwrap_err();
        assert_eq!(refused, Error::Invalid("no".into()));
        assert_eq!(bodies(store, &mine), ["One."]);
    });
}
