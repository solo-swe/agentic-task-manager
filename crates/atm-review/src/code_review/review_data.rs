//! What a review says about itself, for a code review and a live review alike (CR-520 c8): its title and summary,
//! where it stands, whose change it is and who answers it, who decides it, and when it was opened and last changed.

use atm_common::review::{Status, Takeover};
use atm_common::{Actor, Instant};

use super::Markdown;

/// A review's one line, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewTitle(String);

impl ReviewTitle {
    /// `text`, as written.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewData {
    pub title: ReviewTitle,
    /// What it is about, for its reviewers; empty when its author wrote none.
    pub summary: Markdown,
    pub status: Status,
    /// Whose change it is: none until it is known (a task covered, or the first round of the change, names it).
    pub author: Option<Actor>,
    /// The last take (ATM-1155): none until someone takes it, when its author answers it.
    pub worker: Option<Takeover>,
    /// Who decides it; empty: anyone but its author.
    pub reviewers: Vec<Actor>,
    pub created: Instant,
    pub updated: Instant,
}

impl ReviewData {
    /// Who answers it now: its worker, else its author.
    #[must_use]
    pub fn answered_by(&self) -> Option<&Actor> {
        self.worker
            .as_ref()
            .map(|take| &take.by)
            .or(self.author.as_ref())
    }
}

#[cfg(test)]
mod tests;
