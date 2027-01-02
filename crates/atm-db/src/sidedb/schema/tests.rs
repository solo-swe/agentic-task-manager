use sidedb::{InMemoryRepository, Repository};

use super::*;

#[test]
fn each_kinds_fields_are_its_json_schemas_properties() {
    let task = task_fields();
    assert!(
        [
            "id",
            "name",
            "status",
            "description",
            "dependencies",
            "sprint"
        ]
        .iter()
        .all(|f| task.contains(&(*f).to_string()))
    );
    let project = project_fields();
    assert!(project.contains(&"key".to_string()));
    assert!(
        !project.iter().any(|f| META_LISTS.contains(&f.as_str())),
        "listed as items"
    );
    assert_eq!(listed_fields(STATUS), ["id", "label", "kind"]);
    assert!(listed_fields(SPRINT).contains(&"goal".to_string()));
    assert!(listed_fields(RELEASE).contains(&"released_at".to_string()));
    assert_eq!(LISTED.map(meta_list), ["statuses", "sprints", "releases"]);
    assert!(is_text("description"));
    assert!(!is_text("name"));
    assert!(
        TASK_STORE_FIELDS
            .iter()
            .all(|f| !task.contains(&(*f).to_string()))
    );
}

#[test]
fn sidedb_takes_the_schema_for_a_new_database() {
    let repo = InMemoryRepository::new();
    repo.create_with("atm").schema(&schema()).build().unwrap();
}

#[test]
fn each_version_keeps_the_id_it_was_released_with_as_a_step_once_written_is_never_changed() {
    let db = InMemoryRepository::new()
        .create_with("atm")
        .schema(&schema())
        .build()
        .unwrap();
    upgrade(&db).unwrap();
    let versions: Vec<_> = db.schema().list().unwrap().map(Result::unwrap).collect();
    let mut chain = Vec::new();
    let mut at = versions.iter().find(|v| v.parent.is_none());
    while let Some(version) = at {
        chain.push(version.id.to_string());
        at = versions.iter().find(|v| v.parent.as_ref() == Some(&version.id));
    }
    assert_eq!(
        chain,
        [
            "0937a511f46d497ee0db2c7f388f659e",
            "3262975c1c0011b32db80bd1a8343213",
            "0f41ec7e934ef5f3e052b3b620d91913",
            "b26fa93350a79148986a152f36935ce8",
            "48f7240e23f82cb6c4952bdc5ce231d6",
            "ea451a7da047deeadc8804102e804fca",
            "5ada6cfe1956b3c55eccd3b749e6f4e5",
            "406d05f2cbf2cab1e143c81335a3c151",
            "02e4d91640f34ce46abe88f9c4b22284",
            "d0ed1b5ca5487077fd5d29cc975208d7",
            "760baad0b9b41f692d2e08bacb359489",
        ],
        "a change to the first version or to a lens makes another version: add a lens after the last instead"
    );
}

const EARLIER_STAMP_RULE: &str = "values.filter(v, v != null && type(v) == map && has(v.at) && type(v.at) == string)\
    .size() == 0 ? null : values.filter(v, v != null && type(v) == map && has(v.at) && type(v.at) == string)\
    .filter(v, values.filter(v, v != null && type(v) == map && has(v.at) && type(v.at) == string)\
    .all(o, v.at >= o.at))[0]";

fn earlier_stamps_lens() -> Lens {
    let mut lens = Lens::new();
    for field in super::super::stamp::STAMPED.iter() {
        lens = lens
            .add_field(TASK, &field.stamp, FieldType::Scalar, None)
            .resolve(TASK, &field.stamp, EARLIER_STAMP_RULE);
        if let Some(added) = &field.added {
            lens = lens.add_field(TASK, added, FieldType::List, None);
        }
    }
    lens
}

fn live_tasks(db: &Database) -> usize {
    db.items()
        .count(&sidedb::Query::kind(TASK).is_in(DELETED, [sidedb::Scalar::Null]))
        .unwrap()
}

#[test]
fn a_database_whose_tasks_were_written_at_an_earlier_stamps_version_lists_them_once_upgraded() {
    use atm_fs::sidedb::lines::{ImportLine, ItemOp, LineTarget};
    let db = InMemoryRepository::new()
        .create_with("atm")
        .schema(&schema())
        .build()
        .unwrap();
    let mut parent = db.schema().list().unwrap().next().unwrap().unwrap().id;
    for lens in [
        search_lens(),
        page_lens(),
        holders_lens(),
        aliases_lens(),
        commits_lens(),
        manual_order_lens(),
        release_order_lens(),
        clocks_lens(),
        earlier_stamps_lens(),
    ] {
        parent = db
            .schema()
            .update(&SchemaChange::new(lens).parent(parent))
            .unwrap();
    }
    let task = ImportLine {
        target: LineTarget::Create(TASK),
        ops: vec![ItemOp::Set {
            field: "name".into(),
            value: sidedb::Scalar::String("written at the earlier stamps".into()),
        }],
    };
    super::super::write_lines(&db, &[task]).unwrap();
    assert_eq!(live_tasks(&db), 0, "no index on the deletion yet");
    upgrade(&db).unwrap();
    assert_eq!(live_tasks(&db), 1);
    let versions = || db.schema().list().unwrap().count();
    let after = versions();
    upgrade(&db).unwrap();
    assert_eq!(versions(), after, "a second upgrade adds nothing");
}
