//! The project's sprints as its record keeps them (`meta.sprints`): a command takes them from the vocabulary it
//! checked, changes them, and stores them again here, each entry as the task file had it but for what was changed.
//! The vocabulary checks them once more when the record is next read.

use serde_json::Value;

use super::ProjectRecord;
use crate::Sprint;

impl ProjectRecord {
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
