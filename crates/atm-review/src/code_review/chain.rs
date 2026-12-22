//! A review's comments (ADR-018 §3, §4.1): chains, each a thread at one [`Anchor`]. A draft is a comment like any
//! other, kept in its chain with its state `Draft` and shown to its author only, so whatever asks the review (the page,
//! the approval rule, a command) sees one list of chains with nothing joined in from elsewhere (CR-467 c9).

use atm_common::review::{ChainId, CommentId};
use atm_common::{Actor, Error, Instant, Result};

use super::{Anchor, Markdown, RoundNumber, Snippet};

/// Whether a comment is shown to everyone or, still a draft, to its author only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommentState {
    Draft,
    Published,
}

/// What a comment is for: something said about the change, or a person's nudge on the whole review, asking whoever
/// answers it to see where it stands (a poke has nothing to resolve; its chain is anchored to the review).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommentKind {
    Remark,
    Poke,
}

/// What a comment says: its ID, what it is for, who wrote it, its text and whether it is shown yet. What a comment is
/// given as to its store, which stamps the time it keeps it (CR-520 c31).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentContent {
    pub id: CommentId,
    pub kind: CommentKind,
    pub author: Actor,
    pub body: Markdown,
    pub state: CommentState,
}

/// A comment in a chain, its first or a reply, as its store keeps it: what it says, and when the store kept it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub content: CommentContent,
    pub at: Instant,
}

/// Who resolved a chain, and when: the time its store resolved it at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    pub by: Actor,
    pub at: Instant,
}

/// Where a chain is: its anchor, the round it was made in, and the lines it was made on, as they were (none for a
/// chain about a whole file or the whole review).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainPlace {
    pub anchor: Anchor,
    pub made_in: RoundNumber,
    pub snippet: Option<Snippet>,
}

/// A thread of comments at one place. Its first comment is who began it, a draft until its author publishes it; an
/// open chain has no resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chain {
    pub id: ChainId,
    pub place: ChainPlace,
    pub first: Comment,
    /// The replies, oldest first.
    pub replies: Vec<Comment>,
    pub resolution: Option<Resolution>,
}

impl Chain {
    /// Every published chain to everyone, and a chain begun by a draft to that draft's author only.
    #[must_use]
    pub fn visible_to(&self, reader: &Actor) -> bool {
        self.first.content.state == CommentState::Published || &self.first.content.author == reader
    }

    /// Its comments, the first, then the replies.
    pub fn comments(&self) -> impl Iterator<Item = &Comment> {
        std::iter::once(&self.first).chain(&self.replies)
    }

    /// Its comments everyone sees, each with the one it answers: the first with none, each published reply with the
    /// first. None while the first is a draft: the chain is its author's alone until it is published.
    #[must_use]
    pub fn published(&self) -> Vec<(&Comment, Option<&Comment>)> {
        if self.first.content.state == CommentState::Draft {
            return Vec::new();
        }
        std::iter::once((&self.first, None))
            .chain(
                self.replies
                    .iter()
                    .filter(|r| r.content.state == CommentState::Published)
                    .map(|r| (r, Some(&self.first))),
            )
            .collect()
    }

    /// Publishes `comment`, a draft of `by`'s: shown to everyone from then on. Publishing a published comment changes
    /// nothing.
    ///
    /// # Errors
    /// `NotFound` when the chain hasn't the comment; `Refused` when it is another person's draft.
    pub fn publish(&mut self, comment: &CommentId, by: &Actor) -> Result<()> {
        let chain = self.id.clone();
        let found = std::iter::once(&mut self.first)
            .chain(&mut self.replies)
            .map(|c| &mut c.content)
            .find(|c| &c.id == comment)
            .ok_or_else(|| Error::NotFound(format!("{} has no comment {comment}", chain.0)))?;
        if found.state == CommentState::Draft && &found.author != by {
            return Err(Error::Refused(format!(
                "{comment} is {}'s draft: only they can publish it",
                found.author
            )));
        }
        found.state = CommentState::Published;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
