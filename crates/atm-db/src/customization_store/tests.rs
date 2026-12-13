//! What every backend promises, each case run on both: the file one in a test's own state folder.

use atm_common::customization::ViewTab;
use atm_common::test_dir::TestDir;
use atm_common::{Customization, Error, Revision};

use super::{CustomizationStore, FileCustomizationStore, MemoryCustomizationStore};

/// Each backend, empty, and what keeps it alive (the file one's folder).
fn backends() -> Vec<(&'static str, Box<dyn CustomizationStore>, Option<TestDir>)> {
    let dir = TestDir::new();
    vec![
        (
            "file",
            Box::new(FileCustomizationStore::at(&dir.path().join("state"))),
            Some(dir),
        ),
        (
            "memory",
            Box::new(MemoryCustomizationStore::default()),
            None,
        ),
    ]
}

/// A customization showing the Task List as well.
fn with_list() -> Customization {
    let mut customization = Customization::default();
    customization.project_view[1].shown = true;
    customization
}

#[test]
fn nothing_kept_reads_as_the_defaults_at_the_revision_of_no_text() {
    for (backend, store, _dir) in backends() {
        let (record, revision) = store.customization();
        assert_eq!(
            record.customization(),
            Customization::default(),
            "{backend}"
        );
        assert_eq!(revision, Revision::of_text(""), "{backend}");
    }
}

#[test]
fn a_change_is_kept_and_moves_the_revision() {
    for (backend, store, _dir) in backends() {
        let (_, before) = store.customization();
        let after = store
            .update(Some(&before), &mut |record| record.set(&with_list()))
            .unwrap();
        let (record, revision) = store.customization();
        assert_eq!(record.customization(), with_list(), "{backend}");
        assert_eq!(revision, after, "{backend}");
        assert_ne!(after, before, "{backend}");
        // Without a revision, it changes whatever it is at
        store
            .update(None, &mut |record| record.set(&Customization::default()))
            .unwrap();
        assert_eq!(
            store.customization().0.customization(),
            Customization::default(),
            "{backend}"
        );
    }
}

#[test]
fn a_change_from_a_revision_no_longer_kept_is_refused_and_nothing_changes() {
    for (backend, store, _dir) in backends() {
        let (_, read) = store.customization();
        // Another window changed it since
        store
            .update(Some(&read), &mut |record| record.set(&with_list()))
            .unwrap();
        let refused = store
            .update(Some(&read), &mut |record| {
                record.set(&Customization::default())
            })
            .expect_err(backend);
        assert!(
            matches!(refused, Error::Conflict(_)),
            "{backend}: {refused}"
        );
        assert_eq!(
            store.customization().0.customization(),
            with_list(),
            "{backend}"
        );
    }
}

#[test]
fn a_change_refused_keeps_nothing() {
    for (backend, store, _dir) in backends() {
        let mut nothing_shown = Customization::default();
        nothing_shown.project_view[0].shown = false;
        let refused = store
            .update(None, &mut |record| record.set(&nothing_shown))
            .expect_err(backend);
        assert!(matches!(refused, Error::Invalid(_)), "{backend}");
        assert_eq!(store.customization().1, Revision::of_text(""), "{backend}");
    }
}

#[test]
fn a_record_that_isnt_one_reads_as_the_defaults_and_the_next_change_replaces_it() {
    let dir = TestDir::new();
    std::fs::write(
        dir.path().join(super::files::CUSTOMIZATION_FILE),
        "{not json",
    )
    .unwrap();
    let stores: Vec<(&str, Box<dyn CustomizationStore>)> = vec![
        ("file", Box::new(FileCustomizationStore::at(dir.path()))),
        (
            "memory",
            Box::new(MemoryCustomizationStore::of_text("{not json")),
        ),
    ];
    for (backend, store) in stores {
        let (record, revision) = store.customization();
        assert_eq!(
            record.customization(),
            Customization::default(),
            "{backend}"
        );
        assert_eq!(revision, Revision::of_text("{not json"), "{backend}");
        store
            .update(Some(&revision), &mut |record| record.set(&with_list()))
            .unwrap();
        assert_eq!(
            store.customization().0.customization(),
            with_list(),
            "{backend}"
        );
    }
}

#[test]
fn what_a_newer_atm_kept_stays_through_a_change() {
    let newer = "{\"chips\":[\"priority\"],\"project_view\":[{\"tab\":\"list\",\"shown\":true}]}";
    let store = MemoryCustomizationStore::of_text(newer);
    assert_eq!(
        store.customization().0.customization().project_view[0],
        ViewTab {
            tab: "list".into(),
            shown: true
        }
    );
    store
        .update(None, &mut |record| record.set(&Customization::default()))
        .unwrap();
    let kept: serde_json::Value = serde_json::from_str(&store.text()).unwrap();
    assert_eq!(kept["chips"], serde_json::json!(["priority"]));
    assert_eq!(kept["project_view"][0]["tab"], "kanban");
}
