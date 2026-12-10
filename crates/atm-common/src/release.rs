//! A release of the project (`meta.releases`, docs/sprints-and-releases-design.md §3.3): what sprints and tasks
//! deliver to. A [`Release`] is one the project's vocabulary checked, so its ID is a short ID, its state one of the
//! three, its target a date and its name and release time texts; read leniently ([`crate::json_record`]), it is written
//! back as the task file had it ([`Release::serialize_entry`]), and served with its state said (its `Serialize`).

use serde::{Deserialize, Serialize, Serializer};

use crate::Instant;
use crate::date::Date;
use crate::ids::ReleaseId;
use crate::json_record::{Layout, json_record, lenient, lenient_object, set_field};

/// Where a release stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct PullRequestRef {
    number: i64,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    url: Option<String>,
    #[serde(skip)]
    layout: Layout,
}

json_record!(PullRequestRef, Serialize);

impl PullRequestRef {
    /// Pull request `number`, at `url` when its address is known.
    #[must_use]
    pub fn new(number: i64, url: Option<&str>) -> Self {
        Self {
            number,
            url: url.map(String::from),
            layout: Layout::default(),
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Release {
    id: ReleaseId,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    state: Option<ReleaseState>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    name: Option<String>,
    /// The day it is planned for.
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    target: Option<Date>,
    #[serde(
        default,
        deserialize_with = "lenient_object",
        skip_serializing_if = "Option::is_none"
    )]
    pr: Option<PullRequestRef>,
    #[serde(
        default,
        deserialize_with = "lenient",
        skip_serializing_if = "Option::is_none"
    )]
    released_at: Option<Instant>,
    #[serde(skip)]
    layout: Layout,
}

// Read from an object whose `id` is a release's ID; the vocabulary checks what else it refused
json_record!(Release);

/// The release as atm serves and prints it: as the task file has it, with its state said.
impl Serialize for Release {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.layout.write_saying(
            Self::serialize(self, serde_json::value::Serializer),
            ("state", self.state()),
            serializer,
        )
    }
}

impl Release {
    /// Writes the entry as the task file keeps it (`meta.releases`).
    ///
    /// # Errors
    /// The serializer's.
    pub(crate) fn serialize_entry<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.layout.write(
            Self::serialize(self, serde_json::value::Serializer),
            serializer,
        )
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
            layout: Layout::default(),
        }
    }

    /// People call it `name` now (none: by its ID). Whether that changed it.
    pub fn set_name(&mut self, name: Option<String>) -> bool {
        set_field(&mut self.name, &mut self.layout, "name", name)
    }

    /// It is planned for `target` now (none: for no day). Whether that changed it.
    pub fn set_target(&mut self, target: Option<Date>) -> bool {
        set_field(&mut self.target, &mut self.layout, "target", target)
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
        self.layout.forget("released_at");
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
