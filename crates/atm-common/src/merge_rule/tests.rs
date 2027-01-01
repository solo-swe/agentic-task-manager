use serde_json::{Value, json};

use super::{ClockedRecord, resolve, resolve_from_base};
use crate::task::TaskField;
use crate::{Hlc, Instant, RecordFields, ReplicaId, StatusId, Task};

fn task(value: Value) -> Task {
    serde_json::from_value(value).unwrap()
}

fn clock(text: &str) -> Hlc {
    Hlc::parse(text).unwrap()
}

fn written(task: &Task) -> Value {
    serde_json::to_value(task).unwrap()
}

#[test]
fn each_field_should_take_the_value_with_the_later_clock_on_its_own() {
    let a = task(json!({
        "id": "T-1", "status": "done", "name": "Old name",
        "clocks": {"status": "3000.0@aa", "name": "1000.0@aa"}
    }));
    let b = task(json!({
        "id": "T-1", "status": "todo", "name": "New name",
        "clocks": {"status": "2000.0@bb", "name": "2000.0@bb"}
    }));
    let merged = resolve(&a, &b);
    assert_eq!(merged.status().map(StatusId::as_str), Some("done"));
    assert_eq!(merged.name(), Some("New name"));
    assert_eq!(
        written(&merged)["clocks"],
        json!({"id": "0.0@", "status": "3000.0@aa", "name": "2000.0@bb"})
    );
}

#[test]
fn a_field_one_version_holds_and_the_other_has_no_clock_for_should_be_kept() {
    let a =
        task(json!({"id": "T-1", "description": "Kept", "clocks": {"description": "1000.0@aa"}}));
    let b = task(json!({"id": "T-1", "name": "Named", "clocks": {"name": "2000.0@bb"}}));
    let merged = resolve(&a, &b);
    assert_eq!(written(&merged)["description"], json!("Kept"));
    assert_eq!(merged.name(), Some("Named"));
}

#[test]
fn a_field_unset_with_a_later_clock_should_lose_its_value() {
    let a =
        task(json!({"id": "T-1", "description": "Old", "clocks": {"description": "1000.0@aa"}}));
    let b = task(json!({"id": "T-1", "clocks": {"description": "2000.0@bb"}}));
    let merged = resolve(&a, &b);
    assert_eq!(written(&merged).get("description"), None);
    assert_eq!(
        written(&merged)["clocks"]["description"],
        json!("2000.0@bb")
    );
}

#[test]
fn fields_written_before_clocks_should_take_their_records_updated_at_and_have_it_written_out() {
    let old = task(json!({"id": "T-1", "status": "done", "updated_at": "2026-12-30T10:00:00Z"}));
    let newer = task(json!({
        "id": "T-1", "status": "todo", "clocks": {"status": "1798624800000.0@bb"}
    }));
    let older = task(json!({
        "id": "T-1", "status": "todo", "clocks": {"status": "1798624799000.0@bb"}
    }));
    assert_eq!(
        resolve(&old, &newer).status().map(StatusId::as_str),
        Some("todo"),
        "a clocked change of the same second is later"
    );
    let merged = resolve(&old, &older);
    assert_eq!(merged.status().map(StatusId::as_str), Some("done"));
    assert_eq!(
        written(&merged)["clocks"]["status"],
        json!("1798624800000.0@")
    );
}

#[test]
fn equal_clocks_should_be_settled_by_the_greater_value_whichever_side_holds_it() {
    let a = task(json!({"id": "T-1", "name": "Alpha", "updated_at": "2026-12-30T10:00:00Z"}));
    let b = task(json!({"id": "T-1", "name": "Beta", "updated_at": "2026-12-30T10:00:00Z"}));
    assert_eq!(resolve(&a, &b).name(), Some("Beta"));
    assert_eq!(resolve(&b, &a).name(), Some("Beta"));
}

#[test]
fn the_later_deletion_should_be_kept_and_only_a_later_change_should_undelete() {
    let alive = task(
        json!({"id": "T-1", "status": "todo", "clocks": {"id": "1000.0@aa", "status": "1000.0@aa"}}),
    );
    let gone = task(json!({
        "id": "T-1", "status": "todo", "clocks": {"id": "1000.0@aa", "status": "1000.0@aa"},
        "deleted": "2000.0@bb"
    }));
    let merged = resolve(&alive, &gone);
    assert_eq!(merged.deleted(), Some(&clock("2000.0@bb")));
    assert!(merged.is_deleted());
    let changed_after =
        task(json!({"id": "T-1", "status": "done", "clocks": {"status": "3000.0@aa"}}));
    assert!(!resolve(&merged, &changed_after).is_deleted());
    let changed_before =
        task(json!({"id": "T-1", "status": "done", "clocks": {"status": "1500.0@aa"}}));
    assert!(resolve(&merged, &changed_before).is_deleted());
    assert!(!alive.is_deleted());
}

#[test]
fn a_deletion_earlier_than_a_change_should_be_dropped_as_it_can_decide_no_later_meeting() {
    let gone = task(json!({
        "id": "T-1", "status": "todo", "clocks": {"status": "1000.0@aa"}, "deleted": "2000.0@bb"
    }));
    let changed_after =
        task(json!({"id": "T-1", "status": "done", "clocks": {"status": "3000.0@aa"}}));
    assert_eq!(resolve(&gone, &changed_after).deleted(), None);
    assert_eq!(resolve(&changed_after, &gone).deleted(), None);
}

#[test]
fn deleting_should_take_a_clock_later_than_every_one_the_record_holds() {
    let mut record = task(json!({"id": "T-1", "clocks": {"status": "9000.4@aa"}}));
    record.delete_at(
        Instant::from_unix_seconds(5),
        &ReplicaId::parse("bb").unwrap(),
    );
    assert_eq!(record.deleted(), Some(&clock("9000.5@bb")));
    assert!(record.is_deleted());
}

#[test]
fn stamping_should_give_every_changed_field_one_clock_later_than_any_the_record_holds() {
    let mut changed = task(json!({
        "id": "T-1", "status": "todo", "clocks": {"status": "9000.4@aa"}, "updated_at": "1970-01-01T00:00:05Z"
    }));
    let replica = ReplicaId::parse("bb").unwrap();
    changed.stamp(
        &[TaskField::Status, TaskField::Name, TaskField::Clocks],
        Instant::from_unix_seconds(5),
        &replica,
    );
    assert_eq!(
        written(&changed)["clocks"],
        json!({"status": "9000.5@bb", "name": "9000.5@bb"})
    );
    changed.stamp(
        &[TaskField::Status],
        Instant::from_unix_seconds(20),
        &replica,
    );
    assert_eq!(written(&changed)["clocks"]["status"], json!("20000.0@bb"));
}

#[test]
fn stamping_no_field_or_only_the_clocks_should_change_nothing() {
    let read = task(json!({"id": "T-1", "status": "todo"}));
    let mut stamped = read.clone();
    let replica = ReplicaId::parse("bb").unwrap();
    stamped.stamp(&[], Instant::from_unix_seconds(5), &replica);
    stamped.stamp(
        &[TaskField::Clocks, TaskField::Deleted],
        Instant::from_unix_seconds(5),
        &replica,
    );
    assert_eq!(written(&stamped), written(&read));
}

fn at(second: u32) -> String {
    format!("2026-12-30T10:00:{second:02}Z")
}

fn note(second: u32, text: &str) -> Value {
    json!({"at": at(second), "text": text})
}

fn interval(from: u32, to: Option<u32>) -> Value {
    match to {
        Some(to) => json!({"from": at(from), "to": at(to)}),
        None => json!({"from": at(from)}),
    }
}

#[test]
fn notes_added_on_both_sides_should_all_be_kept_once_oldest_first_whatever_the_clocks() {
    let a = task(json!({
        "id": "T-1", "notes": [note(1, "a"), note(3, "c")], "clocks": {"notes": "3000.0@aa"}
    }));
    let b = task(json!({
        "id": "T-1", "notes": [note(1, "a"), note(2, "b")], "clocks": {"notes": "2000.0@bb"}
    }));
    for merged in [resolve(&a, &b), resolve(&b, &a)] {
        assert_eq!(
            written(&merged)["notes"],
            json!([note(1, "a"), note(2, "b"), note(3, "c")])
        );
        assert_eq!(written(&merged)["clocks"]["notes"], json!("3000.0@aa"));
    }
}

#[test]
fn intervals_should_be_kept_one_per_start_an_ended_one_over_one_still_open() {
    for field in ["blocks", "reviews", "attempts", "sprint_history"] {
        let a = task(json!({
            "id": "T-1", field: [interval(1, None)], "clocks": {field: "3000.0@aa"}
        }));
        let b = task(json!({
            "id": "T-1", field: [interval(1, Some(2)), interval(3, None)],
            "clocks": {field: "2000.0@bb"}
        }));
        for merged in [resolve(&a, &b), resolve(&b, &a)] {
            assert_eq!(
                written(&merged)[field],
                json!([interval(1, Some(2)), interval(3, None)]),
                "{field}"
            );
        }
    }
}

#[test]
fn commits_and_related_should_be_kept_once_each_in_one_order_whatever_the_clocks() {
    let a = task(json!({
        "id": "T-1", "commits": ["aaa1", "bbb2"], "related": ["T-2"],
        "clocks": {"commits": "3000.0@aa", "related": "1000.0@aa"}
    }));
    let b = task(json!({
        "id": "T-1", "commits": ["aaa1", "ccc3"], "related": ["T-3", "T-2"],
        "clocks": {"commits": "2000.0@bb", "related": "2000.0@bb"}
    }));
    for merged in [resolve(&a, &b), resolve(&b, &a)] {
        assert_eq!(written(&merged)["commits"], json!(["aaa1", "bbb2", "ccc3"]));
        assert_eq!(written(&merged)["related"], json!(["T-2", "T-3"]));
    }
}

#[test]
fn a_list_only_one_side_holds_or_both_hold_alike_should_come_through_as_it_is() {
    let a = task(json!({"id": "T-1", "notes": [note(2, "b")], "clocks": {"notes": "1000.0@aa"}}));
    let b = task(json!({"id": "T-1", "name": "Named", "clocks": {"name": "2000.0@bb"}}));
    assert_eq!(written(&resolve(&a, &b))["notes"], json!([note(2, "b")]));
    let same =
        task(json!({"id": "T-1", "notes": [note(2, "b")], "clocks": {"notes": "3000.0@bb"}}));
    let merged = resolve(&a, &same);
    assert_eq!(written(&merged)["notes"], json!([note(2, "b")]));
    assert_eq!(written(&merged)["clocks"]["notes"], json!("3000.0@bb"));
}

#[test]
fn from_a_base_a_field_only_one_side_changed_should_be_that_sides_whatever_updated_at_says() {
    let base = task(json!({"id": "T-1", "name": "a", "description": "a"}));
    let ours = task(json!({
        "id": "T-1", "name": "b", "description": "a", "clocks": {"name": "1798624800000.0@aa"}
    }));
    let theirs = task(json!({
        "id": "T-1", "name": "a", "description": "c", "updated_at": "2026-12-31T00:00:00Z"
    }));
    for merged in [
        resolve_from_base(&base, &ours, &theirs),
        resolve_from_base(&base, &theirs, &ours),
    ] {
        assert_eq!(merged.name(), Some("b"));
        assert_eq!(written(&merged)["description"], json!("c"));
        assert_eq!(
            written(&merged)["clocks"]["name"],
            json!("1798624800000.0@aa")
        );
        assert_eq!(
            written(&merged)["clocks"]["description"],
            json!("1798675200000.0@")
        );
    }
}

#[test]
fn from_a_base_a_field_both_sides_changed_should_go_by_the_clocks_and_lists_be_united() {
    let base = task(json!({"id": "T-1", "name": "a", "notes": [note(1, "a")]}));
    let ours = task(json!({
        "id": "T-1", "name": "b", "notes": [note(1, "a"), note(3, "c")],
        "clocks": {"name": "1000.0@aa", "notes": "1000.0@aa"}
    }));
    let theirs = task(json!({
        "id": "T-1", "name": "c", "notes": [note(1, "a"), note(2, "b")],
        "clocks": {"name": "2000.0@bb", "notes": "2000.0@bb"}
    }));
    let merged = resolve_from_base(&base, &ours, &theirs);
    assert_eq!(merged.name(), Some("c"));
    assert_eq!(
        written(&merged)["notes"],
        json!([note(1, "a"), note(2, "b"), note(3, "c")])
    );
}

struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn pick<'a>(&mut self, choices: &[&'a str]) -> &'a str {
        let at = usize::try_from(self.next() % choices.len() as u64).unwrap();
        choices[at]
    }

    fn clock(&mut self) -> &'static str {
        self.pick(&[
            "1000.0@aa",
            "1000.0@bb",
            "1000.1@aa",
            "2000.0@cc",
            "2000.0@aa",
            "3000.0@bb",
        ])
    }

    fn record(&mut self) -> Task {
        let mut record = serde_json::Map::new();
        record.insert("id".into(), json!("T-1"));
        let mut clocks = serde_json::Map::new();
        for (field, values) in [
            ("status", &["todo", "in_progress", "done"][..]),
            ("name", &["Alpha", "Beta"][..]),
            ("priority", &["P0", "P1", "P2"][..]),
            ("description", &["One", "Two"][..]),
        ] {
            match self.next() % 4 {
                0 => {}
                1 => {
                    record.insert(field.into(), json!(self.pick(values)));
                }
                2 => {
                    record.insert(field.into(), json!(self.pick(values)));
                    clocks.insert(field.into(), json!(self.clock()));
                }
                _ => {
                    clocks.insert(field.into(), json!(self.clock()));
                }
            }
        }
        let lists = [
            ("notes", vec![note(1, "a"), note(1, "b"), note(2, "c")]),
            (
                "blocks",
                vec![interval(1, None), interval(1, Some(2)), interval(3, None)],
            ),
            ("commits", vec![json!("aaa1"), json!("bbb2"), json!("ccc3")]),
        ];
        for (field, choices) in lists {
            if self.next().is_multiple_of(2) {
                continue;
            }
            let mut held: Vec<Value> = choices
                .into_iter()
                .filter(|_| self.next().is_multiple_of(2))
                .collect();
            if self.next().is_multiple_of(2) {
                held.reverse();
            }
            record.insert(field.into(), Value::Array(held));
            if self.next().is_multiple_of(2) {
                clocks.insert(field.into(), json!(self.clock()));
            }
        }
        if self.next().is_multiple_of(2) {
            let at = self.pick(&["1970-01-01T00:00:01Z", "1970-01-01T00:00:02Z"]);
            record.insert("updated_at".into(), json!(at));
        }
        if !clocks.is_empty() {
            record.insert("clocks".into(), Value::Object(clocks));
        }
        if self.next().is_multiple_of(5) {
            record.insert("deleted".into(), json!(self.clock()));
        }
        task(Value::Object(record))
    }
}

fn generated(seed: u64, count: usize) -> Vec<(Task, Task, Task)> {
    let mut generator = Generator(seed);
    (0..count)
        .map(|_| (generator.record(), generator.record(), generator.record()))
        .collect()
}

#[test]
fn merging_generated_records_should_not_depend_on_their_order() {
    for (a, b, _) in generated(0x9e37_79b9_7f4a_7c15, 500) {
        assert_eq!(
            written(&resolve(&a, &b)),
            written(&resolve(&b, &a)),
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn merging_generated_records_should_not_depend_on_their_grouping() {
    for (a, b, c) in generated(0x2545_f491_4f6c_dd1d, 500) {
        assert_eq!(
            written(&resolve(&resolve(&a, &b), &c)),
            written(&resolve(&a, &resolve(&b, &c))),
            "{a:?} {b:?} {c:?}"
        );
    }
}

#[test]
fn merging_a_generated_record_again_should_change_nothing() {
    for (a, b, _) in generated(0x6a09_e667_f3bc_c909, 500) {
        let once = resolve(&a, &b);
        assert_eq!(written(&resolve(&once, &once)), written(&once), "{a:?}");
        assert_eq!(written(&resolve(&once, &b)), written(&once), "{a:?} {b:?}");
        assert_eq!(
            written(&resolve(&a, &a)),
            written(&resolve(&resolve(&a, &a), &a))
        );
    }
}

#[test]
fn merging_generated_records_should_keep_every_fields_latest_change() {
    for (a, b, _) in generated(0xbb67_ae85_84ca_a73b, 500) {
        let merged = resolve(&a, &b);
        for field in Task::FIELDS
            .iter()
            .copied()
            .filter(|field| !Task::BOOKKEEPING.contains(field))
        {
            let latest = a.field_clock(field).max(b.field_clock(field));
            assert_eq!(merged.field_clock(field), latest, "{field:?} {a:?} {b:?}");
            if Task::ADD_ONLY.contains(&field) {
                continue;
            }
            let winner = match (a.field_clock(field), b.field_clock(field)) {
                (Some(of_a), Some(of_b)) if of_a == of_b => {
                    a.field_text(field).max(b.field_text(field))
                }
                (of_a, of_b) if of_a >= of_b => a.field_text(field),
                _ => b.field_text(field),
            };
            assert_eq!(merged.field_text(field), winner, "{field:?} {a:?} {b:?}");
        }
        let latest = a.deleted().max(b.deleted());
        let mut deleted_last = merged.clone();
        deleted_last.set_deleted(latest.cloned());
        assert_eq!(
            merged.deleted(),
            latest.filter(|_| deleted_last.is_deleted()),
            "{a:?} {b:?}"
        );
    }
}

#[test]
fn merging_generated_records_should_keep_every_item_of_their_add_only_lists() {
    let starts = |task: &Task, field: &str| -> Vec<Value> {
        let items = written(task)[field].as_array().cloned().unwrap_or_default();
        if field == "blocks" {
            items.iter().map(|item| item["from"].clone()).collect()
        } else {
            items
        }
    };
    for (a, b, _) in generated(0x3c6e_f372_fe94_f82b, 500) {
        let merged = resolve(&a, &b);
        for field in ["notes", "blocks", "commits"] {
            let kept = starts(&merged, field);
            for item in starts(&a, field).iter().chain(&starts(&b, field)) {
                assert!(kept.contains(item), "{field} {item} {a:?} {b:?}");
            }
        }
    }
}
