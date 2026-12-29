use atm_common::{Collection, TaskId};
use sidedb::{Query, Scalar};

use super::schema;

pub(super) fn of_collection(collection: Collection) -> Query {
    let task = Query::kind(schema::TASK);
    match collection {
        Collection::Tasks => task.is_in(
            schema::COLLECTION,
            [Scalar::from(collection.name()), Scalar::Null],
        ),
        Collection::Inbox => task.eq(schema::COLLECTION, collection.name()),
    }
}

pub(super) fn task_ids(items: &[sidedb::Item]) -> Vec<TaskId> {
    items
        .iter()
        .filter_map(|item| match item.field("id")? {
            sidedb::Value::Scalar(Scalar::String(id)) => TaskId::parse(id).ok(),
            _ => None,
        })
        .collect()
}
