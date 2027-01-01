use serde_json::json;

use super::*;
use atm_fs::sidedb::scalar::to_scalar;

const EARLY: &str = "1798617977000.0@aa";
const LATE: &str = "1798617977000.1@bb";

fn text(t: &str) -> Scalar {
    Scalar::String(t.to_owned())
}

fn ordered(clock: &str) -> Scalar {
    text(&Hlc::parse(clock).unwrap().ordered_text())
}

fn map(pairs: &[(&str, Scalar)]) -> Scalar {
    Scalar::Map(
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    )
}

fn fields(pairs: &[(&str, Scalar)]) -> BTreeMap<String, Scalar> {
    match map(pairs) {
        Scalar::Map(fields) => fields,
        _ => unreachable!(),
    }
}

fn stamp(clock: &str, value: Scalar) -> Scalar {
    map(&[("at", ordered(clock)), ("v", value)])
}

fn at(minute: u32) -> String {
    format!("2026-12-31T10:{minute:02}:00Z")
}

fn interval(from: u32, to: Option<u32>) -> Scalar {
    let entry: HistoryEntry = serde_json::from_value(match to {
        Some(to) => json!({"from": at(from), "to": at(to)}),
        None => json!({"from": at(from)}),
    })
    .unwrap();
    to_scalar(&entry).unwrap()
}

fn note(minute: u32, words: &str) -> Scalar {
    let note: Note =
        serde_json::from_value(json!({"at": at(minute), "kind": "note", "text": words})).unwrap();
    to_scalar(&note).unwrap()
}

fn task(value: serde_json::Value) -> Task {
    serde_json::from_value(value).unwrap()
}

fn written(task: &Task) -> BTreeMap<String, Scalar> {
    match to_scalar(task).unwrap() {
        Scalar::Map(fields) => fields,
        _ => unreachable!(),
    }
}

mod the_stamped_fields {
    use super::*;

    #[test]
    fn every_task_field_but_its_clocks_and_deletion_should_have_a_stamp_named_after_its_written_name()
     {
        let named: Vec<&str> = STAMPED.iter().map(|f| f.clock_name).collect();
        assert!(!named.contains(&"clocks") && !named.contains(&"deleted"));
        assert_eq!(named.len() + 2, Task::FIELDS.len());
        let kind = STAMPED.iter().find(|f| f.clock_name == "type_id").unwrap();
        assert_eq!((kind.written, kind.stamp.as_str()), ("type", "type_stamp"));
    }

    #[test]
    fn no_stamp_or_pushed_list_should_share_a_name_with_a_field_the_store_writes() {
        let mut held: Vec<String> = schema::task_fields();
        held.extend(schema::TASK_STORE_FIELDS.map(str::to_owned));
        held.extend([schema::RANK, schema::EXTRA].map(str::to_owned));
        for field in STAMPED.iter() {
            assert!(!held.contains(&field.stamp), "{}", field.stamp);
            assert!(
                field.added.as_ref().is_none_or(|a| !held.contains(a)),
                "{:?}",
                field.added
            );
        }
    }

    #[test]
    fn add_only_lists_should_merge_by_atms_union_text_by_character_and_the_rest_by_the_latest_value()
     {
        let merge = |name: &str| STAMPED.iter().find(|f| f.clock_name == name).unwrap().merge;
        assert_eq!(merge("notes"), FieldMerge::Entries(ListUnion::Dated));
        assert_eq!(merge("blocks"), FieldMerge::Entries(ListUnion::Intervals));
        assert_eq!(
            merge("sprint_history"),
            FieldMerge::Entries(ListUnion::Intervals)
        );
        assert_eq!(merge("description"), FieldMerge::Text);
        assert_eq!(merge("status"), FieldMerge::LatestValue);
        assert_eq!(merge("related"), FieldMerge::LatestValue, "taken out of");
        assert_eq!(
            merge("commits"),
            FieldMerge::LatestValue,
            "cleared on a reopening"
        );
        let added: Vec<&str> = STAMPED.iter().filter_map(|f| f.added.as_deref()).collect();
        assert_eq!(
            added,
            [
                "blocks_added",
                "reviews_added",
                "attempts_added",
                "notes_added",
                "sprint_history_added"
            ]
        );
    }

    #[test]
    fn a_stamp_or_pushed_list_should_show_as_its_field_and_count_as_bookkeeping() {
        assert_eq!(field_shown("status_stamp"), "status");
        assert_eq!(field_shown("notes_added"), "notes");
        assert_eq!(field_shown("status"), "status");
        assert!(is_bookkeeping("type_stamp") && is_bookkeeping("reviews_added"));
        assert!(!is_bookkeeping("related_added") && !is_bookkeeping("commits_added"));
        assert!(!is_bookkeeping("status") && !is_bookkeeping("clocks"));
    }

    #[test]
    fn the_rule_should_keep_the_stamp_whose_clock_no_other_passes() {
        assert_eq!(
            stamp_rule(),
            "values.filter(v, values.all(o, v.at >= o.at))[0]"
        );
    }
}

mod a_task_written {
    use super::*;

    #[test]
    fn each_field_with_a_clock_should_get_its_stamp_holding_its_stored_value_and_no_clocks_field() {
        let task = task(json!({
            "id": "T-1",
            "name": "One",
            "status": "done",
            "priority": "P1",
            "description": "Words",
            "notes": [{"at": "2026-12-31T10:00:00Z", "text": "a"}],
            "clocks": {"status": LATE, "name": EARLY, "description": EARLY, "notes": LATE, "sprint": EARLY}
        }));
        let mut fields = written(&task);
        fields.insert(
            "status".into(),
            map(&[("id", text("done")), ("kind", text("done"))]),
        );
        put_stamps(&task, &mut fields);
        assert!(!fields.contains_key("clocks"));
        assert_eq!(
            fields["status_stamp"],
            stamp(LATE, map(&[("id", text("done")), ("kind", text("done"))]))
        );
        assert_eq!(fields["name_stamp"], stamp(EARLY, text("One")));
        assert_eq!(
            fields["sprint_stamp"],
            stamp(EARLY, Scalar::Null),
            "cleared: v null"
        );
        assert_eq!(fields["description_stamp"], map(&[("at", ordered(EARLY))]));
        assert_eq!(fields["notes_stamp"], map(&[("at", ordered(LATE))]));
        assert!(!fields.contains_key("priority_stamp"), "no clock, no stamp");
    }

    #[test]
    fn a_task_without_clocks_should_get_no_stamps() {
        let task = task(json!({"id": "T-1", "name": "One"}));
        let mut fields = written(&task);
        put_stamps(&task, &mut fields);
        assert!(fields.keys().all(|f| !f.ends_with(STAMP_END)));
    }

    #[test]
    fn entries_a_list_gains_should_be_pushed_to_its_added_field() {
        let before = fields(&[("blocks", Scalar::List(vec![interval(1, None)]))]);
        let after = fields(&[
            ("blocks", Scalar::List(vec![interval(1, Some(2))])),
            ("notes", Scalar::List(vec![note(3, "n")])),
        ]);
        assert_eq!(
            list_ops(&before, &after),
            [
                ItemOp::Push {
                    field: "blocks_added".into(),
                    value: interval(1, Some(2))
                },
                ItemOp::Push {
                    field: "notes_added".into(),
                    value: note(3, "n")
                },
            ]
        );
        assert_eq!(list_ops(&after, &after), []);
    }

    #[test]
    fn related_tasks_and_commits_should_push_nothing_as_they_are_kept_by_their_stamp() {
        for list in ["related", "commits"] {
            let before = fields(&[(list, Scalar::List(vec![text("a")]))]);
            let after = fields(&[(list, Scalar::List(vec![text("a"), text("b")]))]);
            assert_eq!(list_ops(&before, &after), [], "{list}");
            assert_eq!(list_ops(&after, &before), [], "{list}");
        }
    }
}

mod a_task_read {
    use super::*;

    #[test]
    fn fields_without_stamps_or_pushed_entries_should_be_read_as_they_hold() {
        let held = fields(&[
            ("name", text("One")),
            ("clocks", map(&[("name", text(EARLY))])),
        ]);
        assert_eq!(read_in_place(&held), BTreeMap::new());
    }

    #[test]
    fn its_clocks_should_be_its_stamps_or_its_clocks_fields_where_that_is_later() {
        let held = fields(&[
            (
                "clocks",
                map(&[("name", text(LATE)), ("status", text(EARLY))]),
            ),
            ("name_stamp", stamp(EARLY, text("One"))),
            ("status_stamp", stamp(LATE, text("done"))),
            ("type_stamp", stamp(EARLY, text("bug"))),
            ("sprint_stamp", map(&[("at", text("not a clock"))])),
        ]);
        let read = read_in_place(&held);
        assert_eq!(read.keys().collect::<Vec<_>>(), ["clocks"]);
        assert_eq!(
            read["clocks"],
            map(&[
                ("name", text(LATE)),
                ("sprint", text("not a clock")),
                ("status", ordered(LATE)),
                ("type_id", ordered(EARLY))
            ])
        );
        let task: Task = atm_fs::sidedb::scalar::from_fields(
            read.iter()
                .map(|(k, v)| (k.as_str(), v))
                .chain([("id", &text("T-1"))]),
        )
        .unwrap();
        let clocks = task.clocks().unwrap();
        assert_eq!(clocks.of("status"), Hlc::parse(LATE).as_ref());
        assert_eq!(clocks.of("name"), Hlc::parse(LATE).as_ref());
        assert_eq!(
            clocks.of("sprint"),
            None,
            "a clock that can't be read is missing"
        );
    }

    #[test]
    fn an_add_only_list_should_hold_its_entries_with_those_pushed_by_atms_union() {
        let held = fields(&[
            ("notes", Scalar::List(vec![note(2, "b")])),
            (
                "notes_added",
                Scalar::List(vec![note(2, "b"), note(1, "a")]),
            ),
            ("blocks", Scalar::List(vec![interval(1, None)])),
            ("blocks_added", Scalar::List(vec![interval(1, None)])),
        ]);
        let read = read_in_place(&held);
        assert_eq!(
            read["notes"],
            Scalar::List(vec![note(1, "a"), note(2, "b")])
        );
        assert!(
            !read.contains_key("blocks"),
            "every pushed entry held: read as it is"
        );
        assert!(!read.contains_key("clocks"));
    }
}

mod entries_united {
    use super::*;

    fn typed<T: serde::de::DeserializeOwned>(entries: &[Scalar]) -> Vec<T> {
        entries.iter().map(|e| from_scalar(e).unwrap()).collect()
    }

    #[test]
    fn notes_should_be_atms_dated_union_ordered_by_when_written_each_once() {
        let held = [note(2, "b"), note(1, "a")];
        let pushed = [note(3, "c"), note(2, "b")];
        let mine = united(&held, &pushed, ListUnion::Dated).unwrap();
        let atms = dated_union(
            Some(&typed::<Note>(&held)),
            Some(&typed::<Note>(&pushed)),
            Note::at,
        );
        assert_eq!(typed::<Note>(&mine), atms);
        assert_eq!(mine, [note(1, "a"), note(2, "b"), note(3, "c")]);
    }

    #[test]
    fn intervals_should_be_atms_interval_union_an_ended_one_over_the_same_one_open() {
        let held = [interval(1, None), interval(2, Some(3))];
        let pushed = [interval(1, Some(4)), interval(2, None), interval(5, None)];
        let mine = united(&held, &pushed, ListUnion::Intervals).unwrap();
        let atms = interval_union(
            Some(&typed::<HistoryEntry>(&held)),
            Some(&typed::<HistoryEntry>(&pushed)),
            HistoryEntry::from,
            |e| e.to().is_some(),
        );
        assert_eq!(typed::<HistoryEntry>(&mine), atms);
        assert_eq!(
            mine,
            [
                interval(1, Some(4)),
                interval(2, Some(3)),
                interval(5, None)
            ]
        );
    }

    #[test]
    fn a_list_holding_every_pushed_entry_or_one_atm_cant_read_should_be_left_as_it_is() {
        let held = [note(1, "a"), note(2, "b")];
        assert_eq!(united(&held, &[note(2, "b")], ListUnion::Dated), None);
        assert_eq!(united(&[], &[], ListUnion::Dated), None);
        assert_eq!(united(&held, &[text("not a note")], ListUnion::Dated), None);
    }
}

mod after_a_sync {
    use super::*;

    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn a_clash_on_a_stamp_should_be_settled_by_the_latest_clock() {
        let early = stamp(EARLY, text("todo"));
        let late = stamp(LATE, text("done"));
        let broken = text("not a stamp");
        assert_eq!(
            latest_stamp([Some(&late), None, Some(&broken), Some(&early)]),
            Some(late.clone())
        );
        assert_eq!(latest_stamp([Some(&broken), None]), None);
    }

    #[test]
    fn a_clash_on_a_deletion_should_be_settled_by_the_latest_clock() {
        let early = text("1000.0@aa");
        let late = text("2000.0@bb");
        let broken = text("not a clock");
        assert_eq!(
            latest_deletion([Some(&early), Some(&broken), None, Some(&late)]),
            Some(late.clone())
        );
        assert_eq!(latest_deletion([Some(&broken), None]), None);
    }

    #[test]
    fn a_field_that_differs_from_its_stamp_should_be_unset_and_set_to_the_stamps_value() {
        let held = fields(&[
            ("name", text("Old")),
            ("name_stamp", stamp(LATE, text("New"))),
            ("type", text("bug")),
            ("type_stamp", stamp(EARLY, text("bug"))),
            ("priority", text("P1")),
        ]);
        assert_eq!(
            repair_ops(&held, &none()),
            [
                ItemOp::Unset {
                    field: "name".into()
                },
                ItemOp::Set {
                    field: "name".into(),
                    value: text("New")
                },
            ]
        );
    }

    #[test]
    fn a_field_that_clashes_should_be_written_again_even_holding_its_stamps_value() {
        let held = fields(&[
            ("type", text("bug")),
            ("type_stamp", stamp(EARLY, text("bug"))),
        ]);
        let clashing = BTreeSet::from(["type".to_owned()]);
        assert_eq!(
            repair_ops(&held, &clashing),
            [
                ItemOp::Unset {
                    field: "type".into()
                },
                ItemOp::Set {
                    field: "type".into(),
                    value: text("bug")
                },
            ]
        );
    }

    #[test]
    fn a_field_its_stamp_says_was_cleared_should_be_unset() {
        let held = fields(&[
            ("sprint", text("S1")),
            ("sprint_stamp", stamp(LATE, Scalar::Null)),
        ]);
        assert_eq!(
            repair_ops(&held, &none()),
            [ItemOp::Unset {
                field: "sprint".into()
            }]
        );
        let cleared = fields(&[("sprint_stamp", stamp(LATE, Scalar::Null))]);
        assert_eq!(repair_ops(&cleared, &none()), []);
    }

    #[test]
    fn a_list_lacking_a_pushed_entry_should_be_written_whole() {
        let held = fields(&[
            ("notes", Scalar::List(vec![note(1, "a")])),
            (
                "notes_added",
                Scalar::List(vec![note(1, "a"), note(2, "b")]),
            ),
            ("attempts", Scalar::List(vec![interval(4, None)])),
            ("attempts_added", Scalar::List(vec![interval(4, None)])),
            ("blocks_added", Scalar::List(vec![interval(1, None)])),
        ]);
        assert_eq!(
            repair_ops(&held, &none()),
            [
                ItemOp::Unset {
                    field: "blocks".into()
                },
                ItemOp::Set {
                    field: "blocks".into(),
                    value: Scalar::List(vec![interval(1, None)])
                },
                ItemOp::Unset {
                    field: "notes".into()
                },
                ItemOp::Set {
                    field: "notes".into(),
                    value: Scalar::List(vec![note(1, "a"), note(2, "b")])
                },
            ]
        );
    }

    #[test]
    fn a_field_an_older_atm_wrote_since_its_stamp_should_be_left_as_it_is() {
        let held = fields(&[
            ("priority", text("P0")),
            ("priority_stamp", stamp(EARLY, text("P1"))),
            ("clocks", map(&[("priority", text(LATE))])),
            ("name", text("Old")),
            ("name_stamp", stamp(LATE, text("New"))),
        ]);
        assert_eq!(
            repair_ops(&held, &none()),
            [
                ItemOp::Unset {
                    field: "name".into()
                },
                ItemOp::Set {
                    field: "name".into(),
                    value: text("New")
                },
            ]
        );
    }

    #[test]
    fn text_fields_without_stamps_or_with_unreadable_ones_should_be_left_as_they_are() {
        let held = fields(&[
            ("description", text("Merged words")),
            ("description_stamp", map(&[("at", ordered(LATE))])),
            ("name", text("One")),
            (
                "name_stamp",
                map(&[("at", text("not a clock")), ("v", text("Two"))]),
            ),
            ("priority", text("P1")),
        ]);
        assert_eq!(repair_ops(&held, &none()), []);
    }
}
