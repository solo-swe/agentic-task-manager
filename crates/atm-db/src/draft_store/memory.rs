//! The drafts in memory: a test's, and a runtime's that keeps nothing.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use atm_common::Result;
use atm_common::review_draft::DraftList;

use super::{DraftChange, DraftKey, DraftStore};

/// The drafts kept in memory, by key.
#[derive(Debug, Default)]
pub struct MemoryDraftStore {
    lists: Mutex<HashMap<String, DraftList>>,
}

impl DraftStore for MemoryDraftStore {
    fn drafts(&self, key: &DraftKey) -> Result<DraftList> {
        let lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(lists.get(&key.text()).cloned().unwrap_or_default())
    }

    fn update(&self, key: &DraftKey, change: DraftChange<'_>) -> Result<()> {
        let mut lists = self.lists.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kept = lists.get(&key.text()).cloned().unwrap_or_default();
        change(&mut kept)?;
        lists.insert(key.text(), kept);
        Ok(())
    }
}
