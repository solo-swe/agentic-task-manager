//! A task's link to one of its code reviews (docs/code-review-design.md §3.8, ATM-565): `{id, ref}`, the review's UUID
//! the link follows and the reference people read.

use serde::{Deserialize, Serialize};

use crate::json_record::{Layout, json_record, lenient};
use crate::review::{ReviewId, ReviewRef};

/// A link to a code review, as the task file has it, each field read leniently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(remote = "Self")]
pub struct CodeReviewLink {
    /// The review's UUID: a CR's number can change on a clash, this can't.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<ReviewId>)]
    id: Option<ReviewId>,
    /// What people read: `CR-7` (or `CR-8.1`).
    #[serde(
        rename = "ref",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Option<ReviewRef>)]
    reference: Option<ReviewRef>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(CodeReviewLink, Serialize);

impl CodeReviewLink {
    /// The link to the review `id`, read as `reference`.
    #[must_use]
    pub fn new(id: &ReviewId, reference: &ReviewRef) -> Self {
        Self {
            id: Some(id.clone()),
            reference: Some(reference.clone()),
            layout: Layout::default(),
        }
    }

    /// The review's UUID.
    #[must_use]
    pub fn id(&self) -> Option<&ReviewId> {
        self.id.as_ref()
    }

    /// The review as people read it: `CR-7`.
    #[must_use]
    pub fn reference(&self) -> Option<&ReviewRef> {
        self.reference.as_ref()
    }
}
