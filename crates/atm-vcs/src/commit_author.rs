//! Who wrote a commit, and when: what an older atm's review folder left only in the history (who checked a comment's
//! resolved box), read when `atm db migrate` converts it (ADR-018).

use atm_common::{Instant, Person};

/// What git's `log` is asked to write: the author's name, email and time (strict ISO 8601), apart by NULs.
pub(crate) const FORMAT: &str = "--format=%an%x00%ae%x00%aI";

/// Who wrote a commit, and when, as the commit records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitAuthor {
    pub person: Person,
    pub at: Instant,
}

impl CommitAuthor {
    /// The author [`FORMAT`] wrote; none for what isn't one (a blank name, a time that isn't one).
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let mut parts = text.trim_end_matches('\n').splitn(3, '\0');
        let (name, email, at) = (parts.next()?, parts.next()?, parts.next()?);
        Some(Self {
            person: Person::of(name, Some(email))?,
            at: Instant::parse_rfc3339(at)?,
        })
    }
}

#[cfg(test)]
mod tests;
