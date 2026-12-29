use serde::{Deserialize, Serialize};

use crate::json_record::lenient;
use crate::review::{ReviewId, ReviewRef};

/// A link to a code review, as the task file has it, each field read leniently.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
pub struct CodeReviewLink {
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReviewId)]
    id: Option<ReviewId>,
    #[serde(
        rename = "ref",
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReviewRef)]
    reference: Option<ReviewRef>,
}

impl CodeReviewLink {
    /// The link to the review `id`, read as `reference`.
    #[must_use]
    pub fn new(id: &ReviewId, reference: &ReviewRef) -> Self {
        Self {
            id: Some(id.clone()),
            reference: Some(reference.clone()),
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
