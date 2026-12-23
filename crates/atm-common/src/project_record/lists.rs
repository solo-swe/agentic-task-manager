//! The project's sprints and releases as its record keeps them (`meta.sprints`, `meta.releases`): a command takes
//! them from the vocabulary it checked, changes them, and stores them again here. The vocabulary checks them once more
//! when the record is next read.

use super::ProjectRecord;
use crate::project_info::put;
use crate::{Component, Release, Sprint};

impl ProjectRecord {
    /// The project's components are `components`, in that order.
    pub fn set_components(&mut self, components: &[Component]) {
        put(&mut self.info_mut().components, components.to_vec());
    }

    /// The project's releases are `releases`, in that order.
    pub fn set_releases(&mut self, releases: &[Release]) {
        put(&mut self.info_mut().releases, releases.to_vec());
    }

    /// The project's sprints are `sprints`, in that order.
    pub fn set_sprints(&mut self, sprints: &[Sprint]) {
        put(&mut self.info_mut().sprints, sprints.to_vec());
    }
}

#[cfg(test)]
mod tests;
