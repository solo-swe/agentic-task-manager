use serde::{Deserialize, Serialize};

use crate::date::Date;
use crate::ids::ReleaseId;
use crate::json_record::{changed, lenient, lenient_object};
use crate::manual_order::{ManualOrder, ManuallyOrdered};
use crate::record_version::VersionSlot;
use crate::{Instant, RecordVersion};

/// Where a release stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum ReleaseState {
    /// Still to come.
    Planned,
    /// Out: every task of it merged, or marked so by hand.
    Released,
    /// Kept for the record, off the lists.
    Archived,
}

impl ReleaseState {
    /// The states, as the task file names them.
    pub const NAMES: [&'static str; 3] = ["planned", "released", "archived"];

    /// The state's name in the task file.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Released => "released",
            Self::Archived => "archived",
        }
    }
}

/// A pull request as a release (the one whose merge released it) or a task (the one its work is in) names it: its
/// number, and its address when it is known; read leniently, what else the file has of it kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct PullRequestRef {
    number: i64,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    url: Option<String>,
}

impl PullRequestRef {
    /// Pull request `number`, at `url` when its address is known.
    #[must_use]
    pub fn new(number: i64, url: Option<&str>) -> Self {
        Self {
            number,
            url: url.map(String::from),
        }
    }

    /// Its number.
    #[must_use]
    pub fn number(&self) -> i64 {
        self.number
    }

    /// Its address, when it is known.
    #[must_use]
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Its address is `url` from now on (the repository moved).
    pub fn move_to(&mut self, url: &str) {
        self.url = Some(url.to_string());
    }
}

/// A release as the project's vocabulary checked it. One without a state is planned, and says so where it is served,
/// not in the file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
pub struct Release {
    id: ReleaseId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ReleaseState)]
    state: Option<ReleaseState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = String)]
    name: Option<String>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Date)]
    target: Option<Date>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = PullRequestRef)]
    pr: Option<PullRequestRef>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = Instant)]
    released_at: Option<Instant>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    #[specta(type = ManualOrder)]
    manual_order: Option<ManualOrder>,
    #[serde(rename = "read_version", default, skip_serializing)]
    #[specta(skip)]
    version: VersionSlot,
}

crate::record_fields::record_fields!(
    Release, ReleaseField {
        Id => id,
        State => state,
        Name => name,
        Target => target,
        Pr => pr,
        ReleasedAt => released_at,
        ManualOrder => manual_order,
    }
    stamps []
);

impl ManuallyOrdered for Release {
    fn manual_order(&self) -> Option<ManualOrder> {
        self.manual_order
    }
}

impl Release {
    /// The version its store gave when it was read, which a write of it names; none when it wasn't read from a store
    /// that keeps versions.
    #[must_use]
    pub fn version(&self) -> Option<&RecordVersion> {
        self.version.get()
    }

    /// Whether its entry in the task file says its state: one that doesn't (or says one atm can't read) is planned,
    /// and what atm serves of it says so.
    #[must_use]
    pub fn stores_state(&self) -> bool {
        self.state.is_some()
    }

    /// A new release `id`, planned. Whether the ID may be used is the releases' rules' to check, and the vocabulary's
    /// when the project is read again.
    #[must_use]
    pub fn planned(id: ReleaseId) -> Self {
        Self {
            id,
            state: Some(ReleaseState::Planned),
            name: None,
            target: None,
            pr: None,
            released_at: None,
            manual_order: None,
            version: VersionSlot::default(),
        }
    }

    /// It goes at `order` among the releases put in order by hand.
    pub fn set_manual_order(&mut self, order: ManualOrder) {
        self.manual_order = Some(order);
    }

    /// People call it `name` now (none: by its ID). Whether that changed it.
    pub fn set_name(&mut self, name: Option<String>) -> bool {
        changed(&mut self.name, name)
    }

    /// It is planned for `target` now (none: for no day). Whether that changed it.
    pub fn set_target(&mut self, target: Option<Date>) -> bool {
        changed(&mut self.target, target)
    }

    /// Its ID is `id` from now on (the tasks and sprints that name it follow in the same change).
    pub fn rename(&mut self, id: ReleaseId) {
        self.id = id;
    }

    /// It is released, at `at`.
    pub fn release(&mut self, at: Instant) {
        self.state = Some(ReleaseState::Released);
        self.released_at = Some(at);
    }

    /// It is planned again: when it was released goes.
    pub fn plan_again(&mut self) {
        self.state = Some(ReleaseState::Planned);
        self.released_at = None;
    }

    /// It leaves the open releases, kept for the record.
    pub fn archive(&mut self) {
        self.state = Some(ReleaseState::Archived);
    }

    /// It is released by the merge of pull request `number` (at `url`, when its address is known), at `at`.
    pub fn release_by_pull_request(&mut self, number: i64, url: Option<&str>, at: Instant) {
        self.record_pull_request(number, url);
        self.release(at);
    }

    /// The pull request that released it is `number`, at `url` when its address is known.
    pub fn record_pull_request(&mut self, number: i64, url: Option<&str>) {
        self.pr = Some(PullRequestRef::new(number, url));
    }

    /// What sprints and tasks name it by, exactly as written (`1.0`, `Beta`).
    #[must_use]
    pub fn id(&self) -> &ReleaseId {
        &self.id
    }

    /// What people call it, when that isn't its ID.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Where it stands.
    #[must_use]
    pub fn state(&self) -> ReleaseState {
        self.state.unwrap_or(ReleaseState::Planned)
    }

    /// The day it is planned for.
    #[must_use]
    pub fn target(&self) -> Option<&Date> {
        self.target.as_ref()
    }

    /// When it was released; none when that isn't a time.
    #[must_use]
    pub fn released_at(&self) -> Option<Instant> {
        self.released_at
    }

    /// The pull request that released it.
    #[must_use]
    pub fn pull_request(&self) -> Option<&PullRequestRef> {
        self.pr.as_ref()
    }
}

#[cfg(test)]
mod tests;
