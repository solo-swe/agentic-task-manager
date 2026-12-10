//! How the working copies of a clone coordinate (docs/parallel-agents-design.md): which agent works on which task until
//! when (`claims`), what was finished (`completed`), waits (`waiting`) or was decided (`resolved`) in some working copy
//! and isn't merged yet, and when each hint was last shown (`hints`). One record is shared by every working copy of a
//! clone, outside version control, so each sees a change at once (atm-db keeps it in the claims store's file); atm-lib's
//! rules change it. Each section is keyed by task (a hint by its name) and keeps its insertion order, which decides the
//! order expired claims and decisions are applied in.

mod entry;

pub use entry::{Claim, Completion, Decision, Resolution, Wait, WaitingEntry};

use serde::de::DeserializeOwned;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::json_record::{from_object, lenient_fields};
use crate::{Instant, MalformedField};

/// The record, each section in this order whatever the file's, every one written; what else the file holds is dropped.
/// Read from any object (a section that isn't one is empty) and nothing else; its reader takes anything else as an
/// empty record.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct CoordinationRecord {
    #[serde(default)]
    claims: Section<Claim>,
    #[serde(default)]
    completed: Section<Completion>,
    #[serde(default)]
    waiting: Section<WaitingEntry>,
    #[serde(default)]
    resolved: Section<Resolution>,
    /// When each hint was last shown, as written.
    #[serde(default)]
    hints: Section<String>,
}

impl<'de> Deserialize<'de> for CoordinationRecord {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        from_object(deserializer, Self::deserialize)
    }
}

impl Serialize for CoordinationRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

/// One section of the record: its entries by key, in the order they were added. Read leniently: a section that isn't
/// an object is empty, an entry that isn't an object reads as one with no fields, and a hint that isn't a text is left
/// out. Two sections with the same entries in another order are the same.
#[derive(Debug, Clone)]
struct Section<T>(Vec<(String, T)>);

impl<T> Default for Section<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: PartialEq> PartialEq for Section<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len()
            && self
                .0
                .iter()
                .all(|(key, entry)| other.get(key) == Some(entry))
    }
}

impl<T> Section<T> {
    fn get(&self, key: &str) -> Option<&T> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, entry)| entry)
    }

    fn contains_key(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    fn keys(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(key, _)| key.as_str())
    }

    /// `entry` is `key`'s, in its place when it had one, else last.
    fn insert(&mut self, key: &str, entry: T) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some((_, own)) => *own = entry,
            None => self.0.push((key.to_string(), entry)),
        }
    }

    fn remove(&mut self, key: &str) -> Option<T> {
        let at = self.0.iter().position(|(k, _)| k == key)?;
        Some(self.0.remove(at).1)
    }
}

impl<T: Serialize> Serialize for Section<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, entry) in &self.0 {
            map.serialize_entry(key, entry)?;
        }
        map.end()
    }
}

impl<'de, T: DeserializeOwned> Deserialize<'de> for Section<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // An entry that isn't one reads as one with no fields, when the section's are objects
        let empty = || serde_json::from_str::<T>("{}").ok();
        Ok(Self(
            lenient_fields(deserializer)?
                .unwrap_or_default()
                .into_iter()
                .filter_map(|(key, entry)| Some((key, entry.or_else(empty)?)))
                .collect(),
        ))
    }
}

impl CoordinationRecord {
    /// The claim on `task`, any of its entries read as one.
    #[must_use]
    pub fn claim(&self, task: &str) -> Option<Claim> {
        self.claims.get(task).cloned()
    }

    /// Every claim, in the order they were taken.
    #[must_use]
    pub fn claims(&self) -> Vec<Claim> {
        self.claims
            .0
            .iter()
            .map(|(_, claim)| claim.clone())
            .collect()
    }

    /// The tasks claimed, whatever their entries hold.
    pub fn claimed(&self) -> impl Iterator<Item = &str> {
        self.claims.keys()
    }

    pub fn set_claim(&mut self, task: &str, claim: &Claim) {
        self.claims.insert(task, claim.clone());
    }

    /// The claim on `task` taken away, if there was one.
    pub fn remove_claim(&mut self, task: &str) -> Option<Claim> {
        self.claims.remove(task)
    }

    /// The claims whose lease ran out by `now` taken away, each with the task it was kept under, in the order they
    /// were taken.
    pub fn take_expired(&mut self, now: Instant) -> Vec<(String, Claim)> {
        let (kept, expired) = std::mem::take(&mut self.claims.0)
            .into_iter()
            .partition(|(_, claim)| claim.runs_at(now));
        self.claims.0 = kept;
        expired
    }

    /// The record as the loop's rule reads it: only its claims held at `now` (a lease running, an agent holding it).
    #[must_use]
    pub fn live(&self, now: Instant) -> Self {
        let mut live = self.clone();
        live.claims
            .0
            .retain(|(_, claim)| claim.holder(now).is_some());
        live
    }

    /// The record as a page shows it: its claims without their leases' ends and last renewals.
    #[must_use]
    pub fn without_leases(&self) -> Self {
        let mut shown = self.clone();
        for (_, claim) in &mut shown.claims.0 {
            *claim = claim.without_lease();
        }
        shown
    }

    /// Whether `task` was finished in some working copy.
    #[must_use]
    pub fn is_completed(&self, task: &str) -> bool {
        self.completed.contains_key(task)
    }

    /// The tasks finished in some working copy.
    pub fn completed(&self) -> impl Iterator<Item = &str> {
        self.completed.keys()
    }

    pub fn set_completion(&mut self, task: &str, completion: &Completion) {
        self.completed.insert(task, completion.clone());
    }

    pub fn remove_completion(&mut self, task: &str) {
        self.completed.remove(task);
    }

    /// Where `task` waits, if it waits in some working copy.
    #[must_use]
    pub fn waiting(&self, task: &str) -> Option<WaitingEntry> {
        self.waiting.get(task).cloned()
    }

    /// Every waiting task by its key, in the order they began to wait.
    #[must_use]
    pub fn waiting_entries(&self) -> Vec<(String, WaitingEntry)> {
        self.waiting.0.clone()
    }

    pub fn set_waiting(&mut self, task: &str, entry: &WaitingEntry) {
        self.waiting.insert(task, entry.clone());
    }

    pub fn remove_waiting(&mut self, task: &str) {
        self.waiting.remove(task);
    }

    /// Every decision waiting to be applied, by task, in the order they were made.
    #[must_use]
    pub fn resolutions(&self) -> Vec<(String, Resolution)> {
        self.resolved.0.clone()
    }

    /// The decision on `task` taken away, if there was one.
    pub fn take_resolution(&mut self, task: &str) -> Option<Resolution> {
        self.resolved.remove(task)
    }

    /// `resolution` for `task`, after any made before.
    pub fn set_resolution(&mut self, task: &str, resolution: &Resolution) {
        self.resolved.insert(task, resolution.clone());
    }

    /// The fields its entries have but couldn't read ([`MalformedField`]), each with the section its entry is in, as the
    /// file names it (`claims`, `completed`, `waiting`, `resolved`), and the task the entry is kept under: section by
    /// section, each in its order.
    #[must_use]
    pub fn malformed_fields(&self) -> Vec<(&'static str, &str, MalformedField)> {
        let mut found = Vec::new();
        malformed_in("claims", &self.claims, Claim::malformed_fields, &mut found);
        malformed_in(
            "completed",
            &self.completed,
            Completion::malformed_fields,
            &mut found,
        );
        malformed_in(
            "waiting",
            &self.waiting,
            WaitingEntry::malformed_fields,
            &mut found,
        );
        malformed_in(
            "resolved",
            &self.resolved,
            Resolution::malformed_fields,
            &mut found,
        );
        found
    }

    /// When hint `name` was last shown, as written.
    #[must_use]
    pub fn hint(&self, name: &str) -> Option<&str> {
        self.hints.get(name).map(String::as_str)
    }

    pub fn set_hint(&mut self, name: &str, shown: &str) {
        self.hints.insert(name, shown.to_string());
    }
}

/// The malformed fields of `section`'s entries (named `name`), as `fields` gives each entry's, added to `found`.
fn malformed_in<'r, T>(
    name: &'static str,
    section: &'r Section<T>,
    fields: fn(&T) -> Vec<MalformedField>,
    found: &mut Vec<(&'static str, &'r str, MalformedField)>,
) {
    for (task, entry) in &section.0 {
        found.extend(
            fields(entry)
                .into_iter()
                .map(|field| (name, task.as_str(), field)),
        );
    }
}

#[cfg(test)]
mod tests;
