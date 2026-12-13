//! Reading and changing the user's customization on a runtime of memory parts: its own work is the revision named and
//! what is served back; what a view may be is atm-common's, how it is kept atm-db's.

use atm_common::{Customization, Error, Revision};

use crate::runtime::MemoryRuntime;

/// A customization showing the Task List as well.
fn with_list() -> Customization {
    let mut customization = Customization::default();
    customization.project_view[1].shown = true;
    customization
}

#[test]
fn a_user_with_none_is_served_the_defaults() {
    let atm = MemoryRuntime::default();
    let served = atm.runtime().customization();
    assert_eq!(served.customization, Customization::default());
    assert_eq!(served.revision, Revision::of_text(""));
    assert!(!served.kept);
}

#[test]
fn kept_once_the_user_keeps_one_even_the_defaults_or_a_newer_atm_kept_something() {
    let atm = MemoryRuntime::default();
    let changed = atm
        .runtime()
        .customize(&Customization::default(), None)
        .unwrap();
    assert!(changed.kept);
    assert!(atm.runtime().customization().kept);

    let newer = MemoryRuntime::default().customized(r#"{"layout":"compact"}"#);
    assert!(newer.runtime().customization().kept);
    // What isn't a record reads as nothing kept
    let broken = MemoryRuntime::default().customized("not json");
    assert!(!broken.runtime().customization().kept);
}

#[test]
fn a_change_from_what_was_read_is_kept_and_served_back_with_its_revision() {
    let atm = MemoryRuntime::default();
    let read = atm.runtime().customization();
    let changed = atm
        .runtime()
        .customize(&with_list(), Some(&read.revision))
        .unwrap();

    assert_eq!(changed.customization, with_list());
    assert_ne!(changed.revision, read.revision);
    // Another runtime of the same atm (another window) reads it
    assert_eq!(atm.runtime().customization(), changed);
    assert_eq!(
        changed.revision,
        Revision::of_text(&atm.customization().text())
    );
}

#[test]
fn a_change_from_a_copy_another_window_changed_is_refused() {
    let atm = MemoryRuntime::default();
    let read = atm.runtime().customization();
    atm.runtime()
        .customize(&with_list(), Some(&read.revision))
        .unwrap();

    let refused = atm
        .runtime()
        .customize(&Customization::default(), Some(&read.revision))
        .unwrap_err();
    assert!(matches!(refused, Error::Conflict(_)), "{refused}");
    assert_eq!(atm.runtime().customization().customization, with_list());
    // A revision no store gave is refused the same way
    let made_up = atm
        .runtime()
        .customize(
            &Customization::default(),
            Some(&Revision::from_client("nope")),
        )
        .unwrap_err();
    assert!(matches!(made_up, Error::Conflict(_)), "{made_up}");
}

#[test]
fn a_change_without_a_revision_is_kept_whatever_it_is_at() {
    let atm = MemoryRuntime::default();
    atm.runtime().customize(&with_list(), None).unwrap();
    let changed = atm
        .runtime()
        .customize(&Customization::default(), None)
        .unwrap();
    assert_eq!(changed.customization, Customization::default());
}

#[test]
fn a_view_that_cant_be_kept_is_refused_and_nothing_is_kept() {
    let atm = MemoryRuntime::default();
    let mut none_shown = Customization::default();
    none_shown.project_view[0].shown = false;
    let refused = atm.runtime().customize(&none_shown, None).unwrap_err();
    assert!(matches!(refused, Error::Invalid(_)), "{refused}");
    assert_eq!(atm.customization().text(), "");
}

#[test]
fn what_a_newer_atm_kept_stays_and_its_tabs_are_left_out_of_what_is_served() {
    let atm = MemoryRuntime::default().customized(
        r#"{"chips":["kind"],"project_view":[{"tab":"roadmap","shown":true},{"tab":"inbox","shown":true}]}"#,
    );
    let served = atm.runtime().customization();
    assert_eq!(served.customization.project_view[0].tab, "inbox");
    assert!(
        served
            .customization
            .project_view
            .iter()
            .all(|t| t.tab != "roadmap")
    );

    atm.runtime()
        .customize(&with_list(), Some(&served.revision))
        .unwrap();
    let kept: serde_json::Value = serde_json::from_str(&atm.customization().text()).unwrap();
    assert_eq!(kept["chips"], serde_json::json!(["kind"]));
}
