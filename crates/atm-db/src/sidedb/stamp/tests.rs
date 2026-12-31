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

fn interval(from: &str, to: Option<&str>) -> Scalar {
    match to {
        Some(to) => map(&[("from", text(from)), ("to", text(to))]),
        None => map(&[("from", text(from))]),
    }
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
    fn add_only_lists_should_merge_by_entry_text_by_character_and_the_rest_by_the_latest_value() {
        let merge = |name: &str| STAMPED.iter().find(|f| f.clock_name == name).unwrap().merge;
        assert_eq!(merge("notes"), FieldMerge::Entries(EntryIdentity::Whole));
        assert_eq!(merge("commits"), FieldMerge::Entries(EntryIdentity::Whole));
        assert_eq!(merge("blocks"), FieldMerge::Entries(EntryIdentity::Start));
        assert_eq!(
            merge("sprint_history"),
            FieldMerge::Entries(EntryIdentity::Start)
        );
        assert_eq!(merge("description"), FieldMerge::Text);
        assert_eq!(merge("status"), FieldMerge::LatestValue);
        assert_eq!(
            merge("related"),
            FieldMerge::LatestValue,
            "taken out of too"
        );
        let added: Vec<&str> = STAMPED.iter().filter_map(|f| f.added.as_deref()).collect();
        assert_eq!(
            added,
            [
                "commits_added",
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
        assert!(!is_bookkeeping("related_added"));
        assert!(!is_bookkeeping("status") && !is_bookkeeping("clocks"));
    }

    #[test]
    fn the_rule_should_keep_the_stamp_whose_clock_no_other_passes() {
        assert_eq!(
            stamp_rule(),
            "values.filter(v, v != null && type(v) == map && has(v.at) && type(v.at) == string).size() == 0 ? \
             null : values.filter(v, v != null && type(v) == map && has(v.at) && type(v.at) == string)\
             .filter(v, values.filter(v, v != null && type(v) == map && has(v.at) && type(v.at) == string)\
             .all(o, v.at >= o.at))[0]"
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
        let before = fields(&[("commits", Scalar::List(vec![text("a")]))]);
        let after = fields(&[
            ("commits", Scalar::List(vec![text("a"), text("b")])),
            ("notes", Scalar::List(vec![text("n")])),
        ]);
        assert_eq!(
            list_ops(&before, &after),
            [
                ItemOp::Push {
                    field: "commits_added".into(),
                    value: text("b")
                },
                ItemOp::Push {
                    field: "notes_added".into(),
                    value: text("n")
                },
            ]
        );
        assert_eq!(list_ops(&after, &after), []);
    }

    #[test]
    fn related_tasks_taken_out_should_push_nothing_as_they_are_kept_by_their_stamp() {
        let before = fields(&[("related", Scalar::List(vec![text("T-2")]))]);
        let after = fields(&[("related", Scalar::List(vec![text("T-2"), text("T-3")]))]);
        assert_eq!(list_ops(&before, &after), []);
        assert_eq!(list_ops(&after, &before), []);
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
        assert_eq!(clocks.of("sprint"), None, "a clock that can't be read is missing");
    }

    #[test]
    fn an_add_only_list_should_hold_its_entries_then_those_pushed_each_once() {
        let held = fields(&[
            ("commits", Scalar::List(vec![text("a"), text("b")])),
            ("commits_added", Scalar::List(vec![text("b"), text("c")])),
            ("notes_added", Scalar::List(vec![text("n")])),
        ]);
        let read = read_in_place(&held);
        assert_eq!(
            read["commits"],
            Scalar::List(vec![text("a"), text("b"), text("c")])
        );
        assert_eq!(read["notes"], Scalar::List(vec![text("n")]));
        assert!(!read.contains_key("clocks"));
    }
}

mod entries_united {
    use super::*;

    #[test]
    fn the_same_whole_entry_should_be_kept_once_where_it_came_first() {
        let held = [text("b"), text("a")];
        let pushed = [text("c"), text("b"), text("c")];
        assert_eq!(
            united(&held, &pushed, EntryIdentity::Whole),
            [text("b"), text("a"), text("c")]
        );
        assert_eq!(united(&[], &[], EntryIdentity::Whole), []);
    }

    #[test]
    fn an_interval_that_ended_should_take_the_place_of_the_same_one_still_open() {
        let held = [interval("t1", None), interval("t2", Some("t3"))];
        let pushed = [
            interval("t1", Some("t4")),
            interval("t2", None),
            interval("t5", None),
            text("no start"),
            text("no start"),
        ];
        assert_eq!(
            united(&held, &pushed, EntryIdentity::Start),
            [
                interval("t1", Some("t4")),
                interval("t2", Some("t3")),
                interval("t5", None),
                text("no start"),
            ]
        );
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
            ("notes", Scalar::List(vec![text("a")])),
            ("notes_added", Scalar::List(vec![text("a"), text("b")])),
            ("commits", Scalar::List(vec![text("c")])),
            ("commits_added", Scalar::List(vec![text("c")])),
            ("blocks_added", Scalar::List(vec![interval("t1", None)])),
        ]);
        assert_eq!(
            repair_ops(&held, &none()),
            [
                ItemOp::Unset {
                    field: "blocks".into()
                },
                ItemOp::Set {
                    field: "blocks".into(),
                    value: Scalar::List(vec![interval("t1", None)])
                },
                ItemOp::Unset {
                    field: "notes".into()
                },
                ItemOp::Set {
                    field: "notes".into(),
                    value: Scalar::List(vec![text("a"), text("b")])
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
