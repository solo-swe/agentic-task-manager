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
#[cfg(test)]
use work::about_my_work;
use work::{Ownership, comment_for_me, decision_about_my_work, keyed_now, work_of};
#[cfg(test)]
use work::{Work, touches};

#[cfg(test)]
mod tests;
