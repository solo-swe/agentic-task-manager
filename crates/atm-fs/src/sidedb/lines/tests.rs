use sidedb::{FieldType, InMemoryRepository, KindSchema, Query, Repository, SchemaChange};

use super::*;

fn fields(pairs: &[(&str, Scalar)]) -> BTreeMap<String, Scalar> {
    pairs
        .iter()
        .map(|(field, value)| ((*field).to_owned(), value.clone()))
        .collect()
}

fn text(t: &str) -> Scalar {
    Scalar::String(t.to_owned())
}

fn item_id(n: usize) -> ItemId {
    format!("01900000-0000-7000-8000-{n:012}").parse().unwrap()
}

fn version(text: &str) -> ItemVersion {
    text.parse().unwrap()
}

fn read_at(db: &Database, id: ItemId) -> ItemVersion {
    db.items()
        .show(&[id])
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .version()
        .clone()
}

fn notes() -> Database {
    let schema = SchemaChange::first().kind(
        "note",
        KindSchema::new()
            .field("body", FieldType::Text)
            .field("title", FieldType::Scalar)
            .field("n", FieldType::Scalar)
            .field("tags", FieldType::List),
    );
    InMemoryRepository::new()
        .create_with("notes")
        .schema(&schema)
        .build()
        .unwrap()
}

#[test]
fn only_what_changed_is_written_and_what_is_gone_unset() {
    let before = fields(&[
        ("body", text("old")),
        ("title", text("same")),
        ("n", Scalar::Int(1)),
    ]);
    let after = fields(&[
        ("body", text("new")),
        ("title", text("same")),
        ("added", Scalar::Bool(true)),
    ]);
    let ops = field_ops(&before, &after, |field| field == "body");
    assert_eq!(
        ops,
        [
            ItemOp::Set {
                field: "added".into(),
                value: Scalar::Bool(true)
            },
            ItemOp::SetText {
                field: "body".into(),
                text: "new".into()
            },
            ItemOp::Unset { field: "n".into() },
        ]
    );
    assert_eq!(field_ops(&after, &after, |_| true), []);
    assert_eq!(
        field_ops(&BTreeMap::new(), &fields(&[("title", text("t"))]), |_| {
            false
        }),
        [ItemOp::Set {
            field: "title".into(),
            value: text("t")
        }]
    );
}

#[test]
fn each_line_is_as_sidedbs_import_reads_it() {
    let json = |line: &ImportLine| atm_common::json_text::to_json_line(line);
    assert_eq!(
        json(&ImportLine {
            target: LineTarget::Create("note"),
            ops: vec![ItemOp::Set {
                field: "n".into(),
                value: Scalar::Int(1)
            }],
        }),
        "{\"create\":\"note\",\"ops\":[{\"op\":\"set\",\"field\":\"n\",\"value\":1}]}\n"
    );
    let link: LinkId = "01900000-0000-7000-9000-000000000002".parse().unwrap();
    assert_eq!(
        json(&ImportLine {
            target: LineTarget::Update(item_id(1), version("7:12")),
            ops: vec![
                ItemOp::Link {
                    rel: "in",
                    target: item_id(3)
                },
                ItemOp::Unlink { link },
                ItemOp::Push {
                    field: "tags".into(),
                    value: text("a")
                },
                ItemOp::Delete,
            ],
        }),
        format!(
            "{{\"update\":\"{}\",\"read_at\":\"7:12\",\"ops\":[{{\"op\":\"link\",\"rel\":\"in\",\"target\":\"{}\"}},\
             {{\"op\":\"unlink\",\"link\":\"{link}\"}},{{\"op\":\"push\",\"field\":\"tags\",\"value\":\"a\"}},\
             {{\"op\":\"delete\"}}]}}\n",
            item_id(1),
            item_id(3)
        )
    );
}

#[test]
fn a_batch_gives_what_its_work_gives() {
    let db = notes();
    let failed = |e: &sidedb::Error| atm_common::Error::failed(format!("the notes: {e}"));
    let line = ImportLine {
        target: LineTarget::Create("note"),
        ops: vec![ItemOp::Set {
            field: "n".into(),
            value: Scalar::Int(1),
        }],
    };
    let ids = in_one_batch(&db, failed, |db| {
        let first = import(db, std::slice::from_ref(&line)).map_err(|e| failed(&e))?;
        let second = import(db, std::slice::from_ref(&line)).map_err(|e| failed(&e))?;
        Ok([first, second].concat())
    })
    .unwrap();
    assert_eq!(ids.len(), 2);
    let refused = in_one_batch(&db, failed, |_| {
        Err::<(), _>(atm_common::Error::Invalid("refused".into()))
    });
    assert!(matches!(refused, Err(atm_common::Error::Invalid(_))));
}

#[test]
fn an_import_creates_and_changes_its_items_in_one_or_writes_nothing() {
    let db = notes();
    assert_eq!(import(&db, &[]).unwrap(), [], "no lines, nothing written");
    let create = |n: i64| ImportLine {
        target: LineTarget::Create("note"),
        ops: field_ops(
            &BTreeMap::new(),
            &fields(&[("n", Scalar::Int(n)), ("body", text("words"))]),
            |f| f == "body",
        ),
    };
    let ids = import(&db, &[create(1), create(2)]).unwrap();
    assert_eq!(ids.len(), 2, "the items created, in their lines' order");
    import(
        &db,
        &[ImportLine {
            target: LineTarget::Update(ids[1], read_at(&db, ids[1])),
            ops: vec![ItemOp::Set {
                field: "n".into(),
                value: Scalar::Int(20),
            }],
        }],
    )
    .unwrap();
    let held = |db: &Database| -> Vec<Scalar> {
        db.items()
            .list(&Query::kind("note"))
            .unwrap()
            .into_iter()
            .map(|item| crate::sidedb::scalar::field_scalar(item.field("n").unwrap()))
            .collect()
    };
    assert_eq!(held(&db), [Scalar::Int(1), Scalar::Int(20)]);
    let refused = import(
        &db,
        &[
            create(3),
            ImportLine {
                target: LineTarget::Update(item_id(99), version("1:1")),
                ops: vec![ItemOp::Delete],
            },
        ],
    );
    assert!(refused.is_err());
    assert_eq!(held(&db).len(), 2, "nothing written");
    let mixed = import(
        &db,
        &[
            ImportLine {
                target: LineTarget::Update(ids[0], read_at(&db, ids[0])),
                ops: vec![ItemOp::Set {
                    field: "n".into(),
                    value: Scalar::Int(10),
                }],
            },
            create(4),
        ],
    )
    .unwrap();
    assert_eq!(
        mixed.len(),
        2,
        "an ID for each line, an update's its item's"
    );
    assert_eq!(mixed[0], ids[0]);
}

#[test]
fn entries_pushed_to_a_list_field_should_read_back_in_the_order_pushed() {
    let db = notes();
    let push = |tag: &str| ItemOp::Push {
        field: "tags".into(),
        value: text(tag),
    };
    let ids = import(
        &db,
        &[ImportLine {
            target: LineTarget::Create("note"),
            ops: vec![push("a")],
        }],
    )
    .unwrap();
    import(
        &db,
        &[ImportLine {
            target: LineTarget::Update(ids[0], read_at(&db, ids[0])),
            ops: vec![push("b"), push("a")],
        }],
    )
    .unwrap();
    let item = db.items().show(&ids).unwrap().next().unwrap().unwrap();
    assert_eq!(
        crate::sidedb::scalar::field_scalar(item.field("tags").unwrap()),
        Scalar::List(vec![text("a"), text("b"), text("a")])
    );
}
