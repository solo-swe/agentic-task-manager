use serde::Deserialize;

use crate::json_record::lenient_elements;
use crate::{ConfigEntry, ConfigValues, WorkspaceId};

const ORDER: &str = "order";

/// The workspaces in the order the user put them; those it doesn't name come after, as their reader places them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct WorkspaceOrder {
    #[serde(default, deserialize_with = "lenient_elements")]
    order: Vec<WorkspaceId>,
}

impl WorkspaceOrder {
    /// The order of `workspaces`.
    #[must_use]
    pub fn of(workspaces: &[WorkspaceId]) -> Self {
        Self {
            order: workspaces.to_vec(),
        }
    }

    /// What the file's config `values` holds.
    #[must_use]
    pub fn from_config(values: &ConfigValues) -> Self {
        Self {
            order: values
                .list(ORDER)
                .iter()
                .filter_map(|entry| WorkspaceId::parse(entry.value.as_deref()?).ok())
                .collect(),
        }
    }

    /// What `.order.json`'s text holds, read leniently to move it: nothing when it isn't such an object.
    #[must_use]
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    /// Its config, as its file holds it.
    #[must_use]
    pub fn to_config(&self) -> ConfigValues {
        let entries: Vec<ConfigEntry> = self
            .order
            .iter()
            .map(|workspace| ConfigEntry {
                value: Some(workspace.to_string()),
                keys: ConfigValues::default(),
            })
            .collect();
        let mut values = ConfigValues::default();
        let _ = values.set_list(ORDER, &entries);
        values
    }

    /// The workspaces, in its order.
    #[must_use]
    pub fn workspaces(&self) -> &[WorkspaceId] {
        &self.order
    }
}

#[cfg(test)]
mod tests;
