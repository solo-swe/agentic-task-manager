use std::collections::HashMap;

use atm_common::{ProjectRecord, Vocabulary};
use serde_json::{Value, json};
use sidedb::{ItemId, LinkId};

use super::*;

fn record(document: Value) -> ProjectRecord {
    serde_json::from_value(document).unwrap()
}

fn json_of(scalar: &Scalar) -> Value {
    from_scalar(scalar).unwrap()
}

fn fields(value: &Value) -> BTreeMap<String, Scalar> {
    match to_scalar(value).unwrap() {
        Scalar::Map(fields) => fields,
        other => panic!("not an object: {other:?}"),
    }
}

fn line(line: &ImportLine) -> Value {
    serde_json::to_value(line).unwrap()
}

fn no_fields() -> BTreeMap<String, Scalar> {
    BTreeMap::new()
}

fn item_id(n: usize) -> ItemId {
    format!("01900000-0000-7000-8000-{n:012}").parse().unwrap()
}

fn version(n: usize) -> ItemVersion {
    format!("7:{n}").parse().unwrap()
}

fn update(n: usize) -> LineTarget {
    LineTarget::Update(item_id(n), version(n))
}

fn link_id(n: usize) -> LinkId {
    format!("01900000-0000-7000-9000-{n:012}").parse().unwrap()
}

fn in_context<T>(record: &ProjectRecord, test: impl FnOnce(RecordContext) -> T) -> T {
    let vocabulary = Vocabulary::of_record(record).unwrap();
    test(RecordContext {
        record,
        vocabulary: &vocabulary,
    })
}

fn stored(record: &ProjectRecord) -> ProjectItems {
    in_context(record, |context| {
        let wanted = record_items(record).unwrap();
        let ids: HashMap<&ItemName, ItemId> = wanted
            .iter()
            .enumerate()
            .map(|(n, (name, _))| (name, item_id(n + 1)))
            .collect();
        let mut items = ProjectItems::default();
        for (n, (name, item)) in wanted.iter().enumerate() {
            let links = item
                .links()
                .into_iter()
                .enumerate()
                .filter_map(|(l, (rel, target))| {
                    ids.get(&target).map(|t| StoredLink {
                        id: link_id(n * 10 + l),
                        rel: rel.to_string(),
                        target: *t,
                    })
                })
                .collect();
            let read_at = version(n + 1);
            let decoded = decode(name.kind, &item.fields(context), links, Some(&read_at));
            items.put(ids[name], read_at, decoded);
        }
        items
    })
}

fn plan_of(items: &ProjectItems, before: &ProjectRecord, after: &ProjectRecord) -> WritePlan {
    in_context(before, |stored| {
        in_context(after, |after| {
            items.plan(stored, after, &HashMap::new()).unwrap()
        })
    })
}

fn base() -> Value {
    json!({
        "meta": {"key": "ATM", "format": 2, "sprints": [{"id": "S1"}, {"id": "S2", "odd": 1}]},
        "tasks": [
            {"id": "T-1", "number": 1, "name": "one", "status": "done", "sprint": "S1"},
            {"id": "T-2", "number": 2, "name": "two", "status": "todo", "dependencies": ["T-1", "T-9", "p1:T-1"], "extra_field": "x"}
        ]
    })
}

fn ops_of(line: &ImportLine) -> Vec<&'static str> {
    line.ops
        .iter()
        .map(|op| match op {
            ItemOp::Set { .. } => "set",
            ItemOp::SetText { .. } => "set_text",
            ItemOp::Unset { .. } => "unset",
            ItemOp::Link { .. } => "link",
            ItemOp::Unlink { .. } => "unlink",
            ItemOp::Delete => "delete",
        })
        .collect()
}

#[test]
fn a_record_is_kept_as_its_project_its_listed_entries_and_its_tasks() {
    let record = record(base());
    let items = record_items(&record).unwrap();
    let names: Vec<(&str, &str)> = items
        .iter()
        .map(|(name, _)| (name.kind, name.id.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("project", ""),
            ("sprint", "S1"),
            ("sprint", "S2"),
            ("task", "T-1"),
            ("task", "T-2")
        ]
    );
    in_context(&record, |context| {
        let two = items[4].1.fields(context);
        assert_eq!(
            json_of(&two["status"]),
            json!({"id": "todo", "kind": "todo"})
        );
        assert_eq!(json_of(&two["key"]), "ATM-2");
        assert_eq!(json_of(&two["collection"]), "tasks");
        assert_eq!(two.get(EXTRA), None, "a record holds only what atm knows");
        let s2 = items[2].1.fields(context);
        assert_eq!(json_of(&s2[PLACE]), json!(1));
    });
    assert_eq!(
        items[4].1.links(),
        [
            ("depends_on", ItemName::of(TASK, "T-1")),
            ("depends_on", ItemName::of(TASK, "T-9"))
        ],
        "another project's dependency isn't linked"
    );
    assert_eq!(items[3].1.links(), [("in", ItemName::of("sprint", "S1"))]);
}

#[test]
fn the_items_decode_as_what_they_are_and_assemble_into_the_record_again() {
    let record = record(base());
    let items = stored(&record);
    assert!(matches!(items.task(&item_id(5)), Some(t) if t.name() == Some("two")));
    assert_eq!(items.task(&item_id(2)), None, "a sprint is no task");
    assert_eq!(
        serde_json::to_value(items.record()).unwrap(),
        serde_json::to_value(&record).unwrap()
    );
    assert!(
        plan_of(&items, &record, &record).is_empty(),
        "nothing to write"
    );
}

#[test]
fn only_a_tasks_description_is_written_as_text_the_projects_is_a_scalar() {
    let record = record(json!({
        "meta": {"key": "ATM", "format": 2, "description": "the project"},
        "tasks": [{"id": "T-1", "number": 1, "name": "one", "status": "todo", "description": "the task"}]
    }));
    let plan = plan_of(&ProjectItems::default(), &ProjectRecord::new(), &record);
    let [project, task] = plan.lines.as_slice() else {
        panic!("two lines: {:?}", plan.lines);
    };
    assert!(
        !ops_of(project).contains(&"set_text"),
        "{:?}",
        ops_of(project)
    );
    assert!(ops_of(task).contains(&"set_text"), "{:?}", ops_of(task));
}

#[test]
fn a_record_is_written_as_the_creates_it_needs_its_links_to_new_items_later() {
    let record = record(base());
    let plan = plan_of(&ProjectItems::default(), &ProjectRecord::new(), &record);
    assert_eq!(plan.lines.len(), 5);
    assert_eq!(plan.created.len(), 5);
    assert!(
        plan.lines
            .iter()
            .all(|l| matches!(l.target, LineTarget::Create(_)))
    );
    assert_eq!(
        plan.later_links,
        [
            (
                ItemName::of(TASK, "T-1"),
                "in",
                ItemName::of("sprint", "S1")
            ),
            (
                ItemName::of(TASK, "T-2"),
                "depends_on",
                ItemName::of(TASK, "T-1")
            )
        ],
        "T-9 isn't there: no link"
    );
    let described = self::record(json!({"meta": {}, "tasks": [{"id": "T-1", "description": "d"}]}));
    let lines = plan_of(&ProjectItems::default(), &ProjectRecord::new(), &described).lines;
    assert!(ops_of(&lines[1]).contains(&"set_text"), "{lines:?}");
}

#[test]
fn a_change_writes_only_what_it_changed_sets_unsets_links_unlinks_and_deletes() {
    let before = record(base());
    let items = stored(&before);
    let mut after = serde_json::to_value(&before).unwrap();
    after["tasks"][1]["name"] = json!("renamed");
    after["tasks"][1]["dependencies"] = json!([]);
    after["tasks"][1]["sprint"] = json!("S2");
    after["tasks"].as_array_mut().unwrap().remove(0);
    let plan = plan_of(&items, &before, &record(after));
    assert!(plan.created.is_empty() && plan.later_links.is_empty());
    assert_eq!(plan.lines.len(), 2, "{:?}", plan.lines);
    let two = &plan.lines[0];
    assert_eq!(two.target, update(5), "from the version item 5 was read at");
    assert_eq!(
        ops_of(two),
        ["set", "set", "set", "link", "unlink"],
        "{two:?}"
    );
    assert_eq!(
        line(&plan.lines[1]),
        json!({"update": item_id(4).to_string(), "read_at": "7:4", "ops": [{"op": "delete"}]})
    );
}

#[test]
fn a_new_key_rewrites_each_tasks_key_and_nothing_else_of_it() {
    let before = record(base());
    let items = stored(&before);
    let mut after = serde_json::to_value(&before).unwrap();
    after["meta"]["key"] = json!("NEW");
    let plan = plan_of(&items, &before, &record(after));
    let keys: Vec<(&LineTarget, Vec<&str>)> =
        plan.lines.iter().map(|l| (&l.target, ops_of(l))).collect();
    assert_eq!(keys.len(), 3, "the project and its two tasks: {keys:?}");
    assert_eq!(
        line(&plan.lines[1])["ops"],
        json!([{"op": "set", "field": "key", "value": "NEW-1"}])
    );
    assert_eq!(
        line(&plan.lines[2])["ops"],
        json!([{"op": "set", "field": "key", "value": "NEW-2"}])
    );
}

#[test]
fn later_links_name_their_items_once_created() {
    let later = vec![
        (
            ItemName::of(TASK, "a"),
            "depends_on",
            ItemName::of(TASK, "b"),
        ),
        (ItemName::of(TASK, "a"), "in", ItemName::of("sprint", "S")),
        (
            ItemName::of(TASK, "c"),
            "depends_on",
            ItemName::of(TASK, "missing"),
        ),
    ];
    let ids: HashMap<ItemName, ItemId> = [
        (ItemName::of(TASK, "a"), item_id(1)),
        (ItemName::of(TASK, "b"), item_id(2)),
        (ItemName::of("sprint", "S"), item_id(3)),
        (ItemName::of(TASK, "c"), item_id(4)),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        link_sources(&later, &ids),
        [item_id(1)],
        "c's target is missing"
    );
    let versions: HashMap<ItemId, ItemVersion> = [(item_id(1), version(1))].into_iter().collect();
    let lines = link_lines(&later, &ids, &versions);
    assert_eq!(
        lines.iter().map(line).collect::<Vec<_>>(),
        [
            json!({"update": item_id(1).to_string(), "read_at": "7:1", "ops": [
                {"op": "link", "rel": "depends_on", "target": item_id(2).to_string()},
                {"op": "link", "rel": "in", "target": item_id(3).to_string()}
            ]})
        ]
    );
    assert_eq!(
        link_lines(&later, &ids, &HashMap::<ItemId, ItemVersion>::new()),
        [],
        "an item read at no version isn't written"
    );
}

#[test]
fn an_item_of_a_kind_atm_doesnt_know_or_without_an_id_is_unreadable_and_deleted() {
    assert_eq!(decode("widget", &no_fields(), Vec::new(), None), None);
    assert_eq!(decode("task", &no_fields(), Vec::new(), None), None);
    assert_eq!(decode("sprint", &no_fields(), Vec::new(), None), None);
    let mut items = ProjectItems::default();
    items.put(item_id(1), version(1), None);
    items.put(
        item_id(2),
        version(2),
        decode("task", &no_fields(), Vec::new(), Some(&version(2))),
    );
    assert!(items.names().is_empty());
    let empty = ProjectRecord::new();
    let plan = plan_of(&items, &empty, &empty);
    let deleted: Vec<&LineTarget> = plan
        .lines
        .iter()
        .filter(|l| l.ops == [ItemOp::Delete])
        .map(|l| &l.target)
        .collect();
    assert_eq!(deleted, [&update(1), &update(2)]);
    items.remove(&item_id(1));
    items.clear();
    assert_eq!(items, ProjectItems::default());
}

#[test]
fn each_record_but_a_status_carries_the_version_it_was_read_at_and_a_field_of_that_name_is_not_it()
{
    let read_at = version(7);
    let mut held = fields(&json!({"id": "s1"}));
    held.insert(
        EXTRA.into(),
        Scalar::Map(BTreeMap::from([(
            atm_common::RecordVersion::READ_FIELD.to_string(),
            Scalar::String("forged".into()),
        )])),
    );
    let read = |kind| decode(kind, &held, Vec::new(), Some(&read_at));
    let versions = [PROJECT, SPRINT, RELEASE, TASK].map(|kind| match read(kind) {
        Some(ProjectItem::Project(info)) => info.version().cloned(),
        Some(ProjectItem::Sprint(sprint)) => sprint.entry.version().cloned(),
        Some(ProjectItem::Release(release)) => release.entry.version().cloned(),
        Some(ProjectItem::Task(item)) => item.task.version().cloned(),
        other => panic!("{kind}: {other:?}"),
    });
    let read_at = read_at.to_string();
    for (kind, version) in [PROJECT, SPRINT, RELEASE, TASK].iter().zip(versions) {
        assert_eq!(
            version.as_ref().map(atm_common::RecordVersion::as_str),
            Some(read_at.as_str()),
            "{kind}"
        );
    }
    let Some(ProjectItem::Task(unread)) = decode(TASK, &held, Vec::new(), None) else {
        panic!("a task");
    };
    assert_eq!(unread.task.version(), None, "read at no version");
}

#[test]
fn entries_and_tasks_the_store_cant_key_are_refused() {
    let refused = |document: Value| record_items(&record(document)).unwrap_err().to_string();
    assert!(
        refused(json!({"meta": {"statuses": [{"label": "x"}]}, "tasks": []}))
            .contains("statuses holds an entry without an id")
    );
    let unread =
        record(json!({"meta": {"sprints": [{"goal": "x"}], "releases": [3]}, "tasks": []}));
    assert_eq!(record_items(&unread).unwrap().len(), 1, "the project alone");
    assert!(refused(json!({"meta": {}, "tasks": [{"name": "x"}]})).contains("without an id"));
    assert!(
        refused(json!({"meta": {}, "tasks": [{"id": "T-1"}, {"id": "T-1"}]})).contains("two tasks")
    );
}

#[test]
fn a_malformed_value_reads_as_missing() {
    let held = fields(&json!({"format": "not a number"}));
    let Some(ProjectItem::Project(info)) = decode("project", &held, Vec::new(), None) else {
        panic!("a project item");
    };
    assert_eq!(serde_json::to_value(&info).unwrap().get("format"), None);
    assert_eq!(
        ProjectRecord::of(*info, Vec::new()).format(),
        Some(1),
        "a record without a format is of the first"
    );
}

#[test]
fn statuses_are_kept_in_their_places_with_their_collection() {
    let record = record(json!({
        "meta": {"statuses": [
            {"id": "open", "kind": "todo"}, {"id": "doing", "kind": "active"}, {"id": "shut", "kind": "done"}
        ]},
        "tasks": [{"id": "T-1", "status": "shut"}]
    }));
    let items = stored(&record);
    assert_eq!(
        serde_json::to_value(items.record()).unwrap(),
        serde_json::to_value(&record).unwrap()
    );
    in_context(&record, |context| {
        let shut = record_items(&record).unwrap()[3].1.fields(context);
        assert_eq!(
            (json_of(&shut[PLACE]), json_of(&shut[COLLECTION])),
            (json!(2), json!("tasks"))
        );
        let task = record_items(&record).unwrap()[4].1.fields(context);
        assert_eq!(
            json_of(&task["status"]),
            json!({"id": "shut", "kind": "done"})
        );
    });
}

#[test]
fn a_status_the_vocabulary_doesnt_know_is_held_without_a_kind() {
    let record = record(json!({"tasks": [{"id": "T-1", "status": "nowhere"}]}));
    let items = stored(&record);
    assert_eq!(
        serde_json::to_value(items.record()).unwrap()["tasks"],
        json!([{"id": "T-1", "status": "nowhere"}])
    );
    in_context(&record, |context| {
        let task = record_items(&record).unwrap()[1].1.fields(context);
        assert_eq!(json_of(&task["status"]), json!({"id": "nowhere"}));
    });
}

#[test]
fn an_items_collection_is_its_own_field_or_the_tasks() {
    let inbox = fields(&json!({"collection": "inbox"}));
    for (kind, held, collection) in [
        (TASK, inbox.clone(), Collection::Inbox),
        (STATUS, inbox.clone(), Collection::Inbox),
        (PROJECT, inbox.clone(), Collection::Inbox),
        (TASK, no_fields(), Collection::Tasks),
        (
            TASK,
            fields(&json!({"collection": "boards"})),
            Collection::Tasks,
        ),
        (TASK, fields(&json!({"collection": 7})), Collection::Tasks),
        (SPRINT, inbox.clone(), Collection::Tasks),
        (RELEASE, inbox.clone(), Collection::Tasks),
    ] {
        assert_eq!(collection_of(kind, &held), collection, "{kind} {held:?}");
    }
}
