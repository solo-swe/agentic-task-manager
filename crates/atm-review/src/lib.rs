//! Code reviews recorded in the project ([docs/code-review-design.md](../../docs/code-review-design.md)): a review (a
//! CR) is a change, the comments on it, and a decision.
//!
//! - [`model`]: the review, its statuses, rounds, chains of comments and anchors (§3.2 to §3.6), which are
//!   atm-common's ([`atm_common::review`]), as the other things atm keeps are;
//! - [`store`]: the [`ReviewStore`] trait, one method per thing a review does (§3.10), and what its methods take;
//! - [`rules`]: who may do what and when, above any store (§3.2's state diagram, §3.4's resolving);
//! - [`memory`]: a store in memory, for tests;
//! - [`sidedb`]: the reviews as items of a sidedb database (ATM-1084);
//! - [`code_review`]: the review as ADR-018 models it (rounds that are commits, diffs derived as recipes), built and
//!   unit-tested before the stores use it (§11.1).
//!
//! A component of its own (§3.1): it knows a task only as a key (a string), and depends on neither atm-db nor atm-lib.

#![cfg_attr(
    test,
    allow(clippy::disallowed_types, reason = "a test writes the JSON it means")
)]

pub mod code_review;
pub mod files;
pub mod folder;
pub mod memory;
pub mod merge;
pub mod open;
pub mod records;
pub mod rounds;
pub mod rules;
mod sidedb;
pub mod store;
pub mod waiting;
pub mod wire;

#[cfg(test)]
mod store_contract;
#[cfg(test)]
mod test_support;

pub use atm_common::review as model;
pub use model::{
    Actor, Anchor, Chain, ChainId, Comment, CommentId, FileChange, FileStatus, Patch, Review,
    ReviewHeader, ReviewId, ReviewRef, Round, RoundKind, Side, Status, Takeover,
};
pub use rules::Reviews;
#[cfg(feature = "mock")]
pub use store::MockReviewStore;
pub use store::{
    CommentFilter, ReviewFilter, ReviewOutline, ReviewReach, ReviewStore, RewriteRecording,
};
