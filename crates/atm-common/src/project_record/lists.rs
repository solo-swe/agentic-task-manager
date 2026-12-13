//! The project's sprints and releases as its record keeps them (`meta.sprints`, `meta.releases`): a command takes
//! them from the vocabulary it checked, changes them, and stores them again here, each entry as the task file had it
//! but for what was changed. The vocabulary checks them once more when the record is next read.

use super::ProjectRecord;
use crate::project_info::put;
use crate::{Component, Release, Sprint};

/// Each of `records`, in its place.
fn entries<T: Clone>(records: &[T]) -> Vec<Option<T>> {
    records.iter().cloned().map(Some).collect()
}

impl ProjectRecord {
    /// The project's components are `components`, in that order.
    pub fn set_components(&mut self, components: &[Component]) {
        let info = self.info_mut();
        put(
            &mut info.components,
            &mut info.layout,
            "components",
            entries(components),
        );
    }

    /// The project's releases are `releases`, in that order.
    pub fn set_releases(&mut self, releases: &[Release]) {
        let info = self.info_mut();
        put(
            &mut info.releases,
            &mut info.layout,
            "releases",
            entries(releases),
        );
    }

    /// The project's sprints are `sprints`, in that order.
    pub fn set_sprints(&mut self, sprints: &[Sprint]) {
        let info = self.info_mut();
        put(
            &mut info.sprints,
            &mut info.layout,
            "sprints",
            entries(sprints),
        );
    }
}

#[cfg(test)]
mod tests;
