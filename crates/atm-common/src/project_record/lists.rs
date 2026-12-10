//! The project's sprints and releases as its record keeps them (`meta.sprints`, `meta.releases`): a command takes
//! them from the vocabulary it checked, changes them, and stores them again here, each entry as the task file had it
//! but for what was changed. The vocabulary checks them once more when the record is next read.

use serde_json::Value;

use super::ProjectRecord;
use crate::{Component, Release, Sprint};

/// The entries, each written as the task file keeps it (`serialize_entry`).
fn entries<T>(
    records: &[T],
    serialize_entry: fn(&T, serde_json::value::Serializer) -> serde_json::Result<Value>,
) -> Value {
    Value::Array(
        records
            .iter()
            .map(|record| {
                serialize_entry(record, serde_json::value::Serializer)
                    .expect("an entry is written as an object")
            })
            .collect(),
    )
}

impl ProjectRecord {
    /// The project's components are `components`, in that order.
    pub fn set_components(&mut self, components: &[Component]) {
        let stored = entries(components, Component::serialize_entry);
        self.meta_mut().insert("components".into(), stored);
    }

    /// The project's releases are `releases`, in that order.
    pub fn set_releases(&mut self, releases: &[Release]) {
        let stored = entries(releases, Release::serialize_entry);
        self.meta_mut().insert("releases".into(), stored);
    }

    /// The project's sprints are `sprints`, in that order.
    pub fn set_sprints(&mut self, sprints: &[Sprint]) {
        let stored = entries(sprints, Sprint::serialize_entry);
        self.meta_mut().insert("sprints".into(), stored);
    }
}

#[cfg(test)]
mod tests;
