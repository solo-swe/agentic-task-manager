//! A task's link to one of its code reviews (docs/code-review-design.md §3.8, ATM-565): `{id, ref}`, the review's UUID
//! the link follows and the reference people read.

use serde::{Deserialize, Serialize};

use crate::stored::{StoredLayout, lenient, stored_record};

/// A link to a code review, as the task file has it, each field read leniently.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct CodeReviewLink {
    /// The review's UUID: a CR's number can change on a clash, this can't.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    id: Option<String>,
    /// What people read: `CR-7` (or `CR-8.1`).
    #[serde(
        rename = "ref",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    reference: Option<String>,
    #[serde(skip)]
    layout: StoredLayout,
}

stored_record!(CodeReviewLink, Serialize);

impl CodeReviewLink {
    /// The link to the review `id`, read as `reference`.
    #[must_use]
    pub fn new(id: &str, reference: &str) -> Self {
        Self {
            id: Some(id.to_string()),
            reference: Some(reference.to_string()),
            layout: StoredLayout::default(),
        }
    }

    /// The review's UUID.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The review as people read it: `CR-7`.
    #[must_use]
    pub fn reference(&self) -> Option<&str> {
        self.reference.as_deref()
    }
}
