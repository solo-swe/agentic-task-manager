//! The project's sprints and releases as its record keeps them (`meta.sprints`, `meta.releases`): a command takes
//! them from the vocabulary it checked, changes them, and stores them again here, each entry as the task file had it
//! but for what was changed. The vocabulary checks them once more when the record is next read.

use serde_json::Value;

use super::ProjectRecord;
use crate::{Component, Release, Sprint};

impl ProjectRecord {
    /// The project's components are `components`, in that order.
    pub fn set_components(&mut self, components: &[Component]) {
        let stored = components
            .iter()
            .map(|component| Value::Object(component.stored().clone()))
            .collect();
        self.meta_mut()
            .insert("components".into(), Value::Array(stored));
    }

    /// The project's releases are `releases`, in that order.
    pub fn set_releases(&mut self, releases: &[Release]) {
        let stored = releases
            .iter()
            .map(|release| Value::Object(release.stored().clone()))
            .collect();
        self.meta_mut()
            .insert("releases".into(), Value::Array(stored));
    }

    /// The project's sprints are `sprints`, in that order.
    pub fn set_sprints(&mut self, sprints: &[Sprint]) {
        let stored = sprints
            .iter()
            .map(|sprint| Value::Object(sprint.stored().clone()))
            .collect();
        self.meta_mut()
            .insert("sprints".into(), Value::Array(stored));
    }
}

#[cfg(test)]
mod tests;
