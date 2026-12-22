//! Who a review is, and a review of either kind (CR-520 c21): what a store gives back when asked for a review by its
//! reference, before the caller knows which kind it is.

use atm_common::review::{CommentId, ReviewId, ReviewRef};

use super::{Chain, CodeReview, Comment, CommentKind, CommentState, LiveReview, ReviewData, Round};

/// A review's ID, which never changes, its number (`7` of `CR-7`), and the reference its store gives it now: `CR-7`, or
/// `CR-7.1` while two reviews have its number (two clones opened one each, §3.10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewIdentity {
    pub id: ReviewId,
    pub number: u32,
    pub reference: ReviewRef,
}

impl ReviewIdentity {
    /// Review `id`, numbered `number`, referred to as `CR-<number>`.
    #[must_use]
    pub fn numbered(id: ReviewId, number: u32) -> Self {
        Self {
            id,
            number,
            reference: ReviewRef::numbered(number),
        }
    }
}

/// A review in ADR-018's model: a code review, or a live review of the working copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewModel {
    Code(CodeReview),
    Live(LiveReview),
}

impl ReviewModel {
    #[must_use]
    pub fn identity(&self) -> &ReviewIdentity {
        match self {
            Self::Code(code) => code.identity(),
            Self::Live(live) => &live.identity,
        }
    }

    /// Referred to as `reference` from now: what its store calls it while another review has its number.
    pub fn refer_to_as(&mut self, reference: ReviewRef) {
        match self {
            Self::Code(code) => code.refer_to_as(reference),
            Self::Live(live) => live.identity.reference = reference,
        }
    }

    /// What it says about itself.
    #[must_use]
    pub fn data(&self) -> &ReviewData {
        match self {
            Self::Code(code) => &code.data,
            Self::Live(live) => &live.data,
        }
    }

    /// What it says about itself, to change.
    pub fn data_mut(&mut self) -> &mut ReviewData {
        match self {
            Self::Code(code) => &mut code.data,
            Self::Live(live) => &mut live.data,
        }
    }

    /// Its chains, oldest first, drafts included.
    #[must_use]
    pub fn chains(&self) -> &[Chain] {
        match self {
            Self::Code(code) => code.chains(),
            Self::Live(live) => &live.chains,
        }
    }

    /// The tasks it covers: none for a live review, which covers no task.
    #[must_use]
    pub fn covers(&self) -> &[atm_common::TaskHandle] {
        match self {
            Self::Code(code) => &code.covers,
            Self::Live(_) => &[],
        }
    }

    /// Its rounds, round 1 first: none for a live review, the working copy as it is.
    #[must_use]
    pub fn rounds(&self) -> &[Round] {
        match self {
            Self::Code(code) => code.rounds(),
            Self::Live(_) => &[],
        }
    }

    /// Its rounds made those of `other` (ATM-1159: a review read from another commit, whose chains were made in the
    /// rounds this clone has); a live review has none to take.
    pub(crate) fn take_rounds_of(&mut self, other: &ReviewModel) {
        if let Self::Code(code) = self {
            code.rounds = other.rounds().to_vec();
        }
    }

    /// Comment `id`, published (a draft is its author's alone), with the chain it is in: its first comment or a reply.
    #[must_use]
    pub fn published_comment(&self, id: &CommentId) -> Option<(&Chain, &Comment)> {
        self.chains().iter().find_map(|chain| {
            chain
                .comments()
                .find(|c| &c.id == id && c.state == CommentState::Published)
                .map(|c| (chain, c))
        })
    }

    /// The first comments of its open chains: published remarks with no resolution (a poke has nothing to resolve; a
    /// chain begun by a draft isn't open to anyone yet).
    pub fn open_comments(&self) -> impl Iterator<Item = &Comment> {
        self.chains()
            .iter()
            .filter(|chain| {
                chain.resolution.is_none()
                    && chain.first.state == CommentState::Published
                    && chain.first.kind == CommentKind::Remark
            })
            .map(|chain| &chain.first)
    }
}

#[cfg(test)]
mod tests;
