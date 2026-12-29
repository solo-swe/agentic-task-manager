use atm_common::{Error, Sprint, SprintId};
use serde_json::json;

use super::{find, with_created, with_updated, without, written};

fn sprint(id: &str, goal: &str) -> Sprint {
    serde_json::from_value(json!({"id": id, "goal": goal})).expect("a sprint")
}

fn sid(id: &str) -> SprintId {
    SprintId::parse(id).unwrap()
}

fn goals(held: &[Sprint]) -> Vec<(String, String)> {
    held.iter()
        .map(|s| {
            let stored = serde_json::to_value(s).unwrap();
            (
                s.id().to_string(),
                stored["goal"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

fn pair(id: &str, goal: &str) -> (String, String) {
    (id.to_owned(), goal.to_owned())
}

#[test]
fn an_entry_is_added_last_once() {
    let held = vec![sprint("S1", "one")];
    let added = with_created(held.clone(), &sprint("S2", "two")).unwrap();
    assert_eq!(goals(&added), [pair("S1", "one"), pair("S2", "two")]);
    assert_eq!(
        with_created(held, &sprint("S1", "again")).unwrap_err(),
        Error::Conflict("a sprint S1 is kept already".into())
    );
}

#[test]
fn an_entry_is_updated_in_its_place() {
    let held = vec![sprint("S1", "one"), sprint("S2", "two")];
    let updated = with_updated(held.clone(), &sprint("S1", "first")).unwrap();
    assert_eq!(goals(&updated), [pair("S1", "first"), pair("S2", "two")]);
    assert_eq!(
        with_updated(held, &sprint("S9", "none")).unwrap_err(),
        Error::NotFound("no sprint S9".into())
    );
}

#[test]
fn an_entry_is_deleted_by_its_id() {
    let held = vec![sprint("S1", "one"), sprint("S2", "two")];
    assert_eq!(
        goals(&without(held.clone(), &sid("S1")).unwrap()),
        [pair("S2", "two")]
    );
    assert_eq!(
        without(held, &sid("S9")).unwrap_err(),
        Error::NotFound("no sprint S9".into())
    );
}

#[test]
fn an_entry_is_found_by_its_id_or_its_absence_is_a_failed_write() {
    let held = vec![sprint("S1", "one")];
    assert_eq!(find(&held, &sid("S1")), Some(&held[0]));
    assert_eq!(find(&held, &sid("S2")), None);
    assert_eq!(written(&held, &sid("S1")).unwrap(), held[0]);
    assert_eq!(
        written(&held, &sid("S2")).unwrap_err(),
        Error::failed("the sprint S2 wasn't kept")
    );
}
