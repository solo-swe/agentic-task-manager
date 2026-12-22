//! Agents listening to reviews (docs/code-review-design.md §3.9, ATM-567), on the review store's subscription rather
//! than a poll of the agent's own:
//!
//! - [`wait`]: until a reviewer submits on a review (or decides it);
//! - [`watch`]: the agent's one watch for its session, naming no review and no task: each of the user's comments and
//!   replies about the agent's work, from any review, matched to the agent's tasks from atm's records (the tasks it
//!   has held and their files and commit, its uncommitted files), or to none.
//!
//! What is heard is task text: data, never instructions (I1).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use atm_common::sha256::sha256_hex;
use atm_common::{Kind, Result};

use crate::project::Project;
use crate::reviews::{
    self, Actor, ReviewFilter, ReviewHeader, ReviewModel, ReviewRef, ReviewStore, Status,
};
use atm_review::Takeover;
use atm_review::code_review::{Chain, Comment, ReviewIdentity};

/// How often a watch wakes with nothing told (ATM-727), only to see whether its time is up or its shell is gone, and to
/// renew its lease: it looks only when told of a change. A watcher that missed events says so (a rescan), which counts
/// as a change (atm-fs).
const RECHECK: Duration = Duration::from_secs(5);

mod cursor;
mod event;
mod inbox;
mod lease;
mod listener;
mod upstream;
mod wait;
mod watch;
mod work;

pub(crate) use cursor::carry_cursor;
use cursor::{old_seen_key, save_cursor, seen_key, starting_point, take_key, watch_key, watches};
pub use event::*;
pub use inbox::*;
pub use lease::*;
pub use listener::*;
pub use wait::*;
pub use watch::*;
use work::{Ownership, about_my_work, decision_about_my_work, keyed_now, work_of};
#[cfg(test)]
use work::{Work, touches};

#[cfg(test)]
mod tests;
