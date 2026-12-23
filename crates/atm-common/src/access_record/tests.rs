//! What the user opened is read from its config, in the order they opened it, and written back so; `recent.json`, from
//! before ADR-013 and after, is read to be moved.

use super::{AccessRecord, KEPT};
use crate::{ConfigValues, ProjectId, WorkspaceId};

fn w(id: &str) -> WorkspaceId {
    WorkspaceId::parse(id).unwrap()
}

fn p(id: &str) -> ProjectId {
    ProjectId::parse(id).unwrap()
}

fn config(pairs: &[(&str, &str)]) -> ConfigValues {
    ConfigValues::of(pairs).unwrap()
}

#[test]
fn nothing_was_opened_in_an_empty_file_or_one_without_ids() {
    for values in [
        config(&[]),
        config(&[("recent.0", ".x")]),
        config(&[("recent.0.projects.0", "p1")]),
        config(&[("other", "x")]),
    ] {
        let record = AccessRecord::from_config(&values);
        assert_eq!(record.workspaces(), Vec::<WorkspaceId>::new(), "{values:?}");
        assert_eq!(record.projects_in(&w("default")), Vec::<ProjectId>::new());
    }
}

#[test]
fn what_is_opened_goes_first_once() {
    let mut record = AccessRecord::default();
    record.open(&w("work"), Some(&p("a")));
    record.open(&w("work"), Some(&p("b")));
    record.open(&w("home"), None);
    record.open(&w("work"), Some(&p("a")));
    assert_eq!(record.workspaces(), vec![w("work"), w("home")]);
    assert_eq!(record.projects_in(&w("work")), vec![p("a"), p("b")]);
    assert_eq!(record.projects_in(&w("home")), Vec::<ProjectId>::new());
}

#[test]
fn a_workspace_renamed_keeps_its_place_and_projects_and_one_deleted_drops_them() {
    let mut record = AccessRecord::default();
    record.open(&w("lab"), Some(&p("x")));
    record.open(&w("work"), Some(&p("a")));
    record.moved(&w("lab"), Some(&w("research")));
    assert_eq!(record.workspaces(), vec![w("work"), w("research")]);
    assert_eq!(record.projects_in(&w("research")), vec![p("x")]);
    record.moved(&w("work"), None);
    assert_eq!(record.workspaces(), vec![w("research")]);
    assert_eq!(record.projects_in(&w("work")), Vec::<ProjectId>::new());
    record.moved(&w("research"), None);
    assert!(record.to_config().is_empty(), "none opened, none written");
}

#[test]
fn it_is_written_as_a_list_of_workspaces_with_their_projects() {
    let mut record = AccessRecord::default();
    record.open(&w("lab"), Some(&p("x")));
    record.open(&w("work"), Some(&p("b")));
    record.open(&w("work"), Some(&p("a")));
    let written = record.to_config();
    assert_eq!(
        written.to_text(),
        "recent.0 = work\nrecent.0.projects.0 = a\nrecent.0.projects.1 = b\nrecent.1 = lab\nrecent.1.projects.0 = x\n"
    );
    assert_eq!(AccessRecord::from_config(&written), record);
}

#[test]
fn ids_that_arent_ids_are_left_out_and_old_ones_fall_off_the_end() {
    let record = AccessRecord::from_config(&config(&[
        ("recent.0", ".x"),
        ("recent.1", "work"),
        ("recent.1.projects.0", "a b"),
        ("recent.1.projects.1", "a"),
    ]));
    assert_eq!(record.workspaces(), vec![w("work")]);
    assert_eq!(record.projects_in(&w("work")), vec![p("a")]);
    let mut record = AccessRecord::default();
    for n in 0..=KEPT {
        record.open(&w(&format!("w{n}")), None);
    }
    let kept = record.workspaces();
    assert_eq!(kept.len(), KEPT);
    assert_eq!(kept[0], w(&format!("w{KEPT}")));
    assert!(!kept.contains(&w("w0")), "the oldest fell off");
}

/// `recent.json` is read to be moved: its lists, or, from before ADR-013, each workspace's last project and the last
/// workspace; what isn't an ID, or text that isn't such an object, holds nothing
#[test]
fn a_json_file_is_read_to_be_moved() {
    let lists = AccessRecord::from_json(
        r#"{"workspace": "work", "accessed": {"workspaces": ["work", 3, "lab"],
            "projects": {"lab": ["x"], "work": ["a", "b"], "home": ["h"]}}}"#,
    );
    assert_eq!(lists.workspaces(), vec![w("work"), w("lab"), w("home")]);
    assert_eq!(lists.projects_in(&w("work")), vec![p("a"), p("b")]);
    assert_eq!(lists.projects_in(&w("home")), vec![p("h")]);

    let before = AccessRecord::from_json(
        r#"{"workspace": "home", "projects": {"home": "p2", "work": "p1"}}"#,
    );
    assert_eq!(before.workspaces(), vec![w("home"), w("work")]);
    assert_eq!(before.projects_in(&w("work")), vec![p("p1")]);

    for nothing in [
        "null",
        "[]",
        "{}",
        r#"{"workspace": 7, "projects": "all"}"#,
        "not json",
    ] {
        assert_eq!(
            AccessRecord::from_json(nothing),
            AccessRecord::default(),
            "{nothing}"
        );
    }
}
