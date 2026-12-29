use sidedb::{
    FieldType, HealthCheck, InMemoryRepository, KindSchema, Repository, SchemaChange, Severity,
};

use super::{CheckedDatabase, findings, note};
use crate::sidedb::lines::{ImportLine, ItemOp, LineTarget, import};

const NOTES: CheckedDatabase = CheckedDatabase {
    what: "the notes",
    name: "notes",
};

fn notes(repo: &InMemoryRepository) -> sidedb::Database {
    let schema =
        SchemaChange::first().kind("note", KindSchema::new().field("n", FieldType::Scalar));
    repo.create_with("notes").schema(&schema).build().unwrap()
}

fn created() -> ImportLine {
    ImportLine {
        target: LineTarget::Create("note"),
        ops: vec![ItemOp::Set {
            field: "n".into(),
            value: sidedb::Scalar::Int(1),
        }],
    }
}

#[test]
fn a_sound_database_finds_nothing() {
    let repo = InMemoryRepository::new();
    let db = notes(&repo);
    import(&db, &[created(), created()]).unwrap();
    assert_eq!(
        findings(&repo, &NOTES),
        atm_common::StoreFindings::default()
    );
}

#[test]
fn a_database_that_isnt_there_is_an_error_naming_it() {
    let repo = InMemoryRepository::new();
    let gone = CheckedDatabase {
        what: "the task data",
        name: "gone",
    };
    let found = findings(&repo, &gone);
    assert_eq!(found.warnings, Vec::<String>::new());
    assert_eq!(found.errors.len(), 1, "{found:?}");
    assert!(
        found.errors[0].starts_with("the task data (sidedb database gone) can't be checked: "),
        "{found:?}"
    );
}

#[test]
fn an_error_finding_is_an_error_and_a_warning_a_warning_each_naming_the_part_checked() {
    let mut found = atm_common::StoreFindings::default();
    for (check, part) in [
        (HealthCheck::File, "its file"),
        (HealthCheck::Schema, "its schema"),
        (HealthCheck::Documents, "its documents"),
        (HealthCheck::Index, "its index"),
    ] {
        note(&mut found, &NOTES, (Severity::Error, check), "damaged");
        assert_eq!(
            found.errors.last().unwrap(),
            &format!("the notes (sidedb database notes), {part}: damaged")
        );
    }
    for (check, part) in [
        (HealthCheck::Links, "its links"),
        (HealthCheck::Sync, "its sync"),
        (HealthCheck::Clashes, "its clashes"),
    ] {
        note(&mut found, &NOTES, (Severity::Warning, check), "to know of");
        assert_eq!(
            found.warnings.last().unwrap(),
            &format!("the notes (sidedb database notes), {part}: to know of")
        );
    }
    assert_eq!((found.errors.len(), found.warnings.len()), (4, 3));
}
