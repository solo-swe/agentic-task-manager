//! `atm doctor`'s warnings as printed: those saying the same of several tasks grouped, and what a task reference is.

use super::{is_task_reference, warning_lines};

#[test]
fn warnings_saying_the_same_of_several_tasks_are_grouped() {
    let w: Vec<String> = [
        "T-1: its files match no component",
        "meta.x: something",
        "T-2: its files match no component",
        "T-3: another thing",
        "T-4: its files match no component",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(
        warning_lines(&w, None),
        [
            "warning: its files match no component: 3 tasks",
            "  T-1 T-2 T-4",
            "warning: meta.x: something",
            "warning: T-3: another thing",
        ]
    );
    assert_eq!(warning_lines(&w, Some(10))[1..3], ["  T-1 T-2", "  T-4"]);
}

#[test]
fn task_references_are_ids_keys_and_uuids() {
    for yes in [
        "T-1",
        "ATM-538",
        "~ATM-540",
        "T-P1-03",
        "0195f0a4-1b2c-7d3e-8f40-0123456789ab",
    ] {
        assert!(is_task_reference(yes), "{yes}");
    }
    for no in ["meta.x", "tasks.json", "-1", "T-", "a b-1"] {
        assert!(!is_task_reference(no), "{no}");
    }
}
