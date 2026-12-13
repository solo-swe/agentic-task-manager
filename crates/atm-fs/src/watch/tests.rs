//! What a watch counts as a change (anything but a read), and which settled burst it tells of: events missed always,
//! else any change, or the changed paths a filter keeps.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use notify::event::{AccessKind, CreateKind, DataChange, EventKind, Flag, ModifyKind, RemoveKind};
use notify_debouncer_full::DebouncedEvent;

use super::*;

#[test]
fn a_file_read_is_no_change_and_anything_written_is() {
    // (kind, a change)
    for (kind, change) in [
        (EventKind::Access(AccessKind::Read), false),
        (EventKind::Access(AccessKind::Any), false),
        (EventKind::Create(CreateKind::File), true),
        (
            EventKind::Modify(ModifyKind::Data(DataChange::Content)),
            true,
        ),
        (EventKind::Remove(RemoveKind::Folder), true),
        (EventKind::Any, true),
        (EventKind::Other, true),
    ] {
        assert_eq!(is_change(&notify::Event::new(kind)), change, "{kind:?}");
    }
}

fn event(kind: EventKind, path: &str) -> DebouncedEvent {
    DebouncedEvent::new(
        notify::Event::new(kind).add_path(PathBuf::from(path)),
        Instant::now(),
    )
}

fn read(path: &str) -> DebouncedEvent {
    event(EventKind::Access(AccessKind::Read), path)
}

fn written(path: &str) -> DebouncedEvent {
    event(
        EventKind::Modify(ModifyKind::Data(DataChange::Content)),
        path,
    )
}

fn rescan() -> DebouncedEvent {
    DebouncedEvent::new(
        notify::Event::new(EventKind::Other).set_flag(Flag::Rescan),
        Instant::now(),
    )
}

/// Keeps a burst only when one of its paths is under `src/`
fn under_src() -> PathFilter {
    Arc::new(|paths: &[PathBuf]| paths.iter().any(|p| p.starts_with("src")))
}

/// Without a filter: a burst with a change counts, one of reads only doesn't, missed events do
#[test]
fn without_a_filter_a_burst_counts_when_something_changed_or_was_missed() {
    assert!(burst_counts(&Ok(vec![read("a"), written("b")]), None));
    assert!(!burst_counts(&Ok(vec![read("a")]), None));
    assert!(!burst_counts(&Ok(Vec::new()), None));
    assert!(burst_counts(
        &Err(vec![notify::Error::generic("lost")]),
        None
    ));
}

/// With a filter: the changed paths count when it keeps them (a read's paths aren't asked about); missed events
/// count whatever it would say
#[test]
fn with_a_filter_the_changed_paths_it_keeps_count_and_missed_events_always_do() {
    let keep = under_src();
    assert!(burst_counts(&Ok(vec![written("src/a.rs")]), Some(&keep)));
    assert!(!burst_counts(&Ok(vec![written(".git/index")]), Some(&keep)));
    assert!(
        !burst_counts(&Ok(vec![read("src/a.rs")]), Some(&keep)),
        "a read changes nothing"
    );
    assert!(!burst_counts(&Ok(Vec::new()), Some(&keep)));
    assert!(burst_counts(&Ok(vec![rescan()]), Some(&keep)));
    assert!(burst_counts(
        &Err(vec![notify::Error::generic("lost")]),
        Some(&keep)
    ));
}
