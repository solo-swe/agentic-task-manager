//! The schema built from atm's JSON Schemas: each kind's fields, and sidedb taking it for a new database.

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
    // The store's own fields are none of a task's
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
