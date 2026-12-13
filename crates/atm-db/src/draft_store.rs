//! Where a reviewer's drafts are kept (ATM-612, ATM-959): the user's own, never in a project or its review's folder
//! (committed to git), so no one else sees them and an agent's review watch hears nothing of them. A list per project,
//! review and person ([`DraftKey`]); what a draft is, atm-common's [`DraftList`]; what may be drafted and how drafts
//! are sent, atm-lib's.
//!
//! Its backends: files in the state folder ([`FileDraftStore`]) and memory ([`MemoryDraftStore`], for tests and a
//! runtime that keeps nothing).

use std::path::PathBuf;

use atm_common::Result;
use atm_common::review::ReviewId;
use atm_common::review_draft::DraftList;

mod files;
mod memory;

pub use files::FileDraftStore;
pub use memory::MemoryDraftStore;

/// Whose drafts on which review: a person's, on a review of the project at a folder (none, a project in memory).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftKey {
    pub project: Option<PathBuf>,
    pub review: ReviewId,
    pub person: String,
}

impl DraftKey {
    /// The key as one text, what a backend files its list under.
    fn text(&self) -> String {
        let project = self
            .project
            .as_ref()
            .map(|root| root.display().to_string())
            .unwrap_or_default();
        format!("{project}\u{0}{}\u{0}{}", self.review.0, self.person)
    }
}

/// A change of a person's drafts: it gets the list kept, and changes it or refuses.
pub type DraftChange<'a> = &'a mut dyn FnMut(&mut DraftList) -> Result<()>;

/// A user's drafts, kept somewhere.
pub trait DraftStore: Send + Sync {
    /// The drafts kept for `key`: none when there are none.
    ///
    /// # Errors
    /// What is kept can't be read.
    fn drafts(&self, key: &DraftKey) -> Result<DraftList>;

    /// Change the drafts kept for `key` in one step no other change interleaves with (two tabs, the dashboard and a
    /// terminal, each keeps theirs; ATM-674).
    ///
    /// # Errors
    /// What `change` refuses, nothing kept then; what is kept can't be read, or the change can't be kept.
    fn update(&self, key: &DraftKey, change: DraftChange<'_>) -> Result<()>;
}

#[cfg(test)]
mod tests;
