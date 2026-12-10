//! How the working copies of a clone coordinate (docs/parallel-agents-design.md): which agent works on which task until
//! when (`claims`), what was finished (`completed`), waits (`waiting`) or was decided (`resolved`) in some working copy
//! and isn't merged yet, and when each hint was last shown (`hints`). One record is shared by every working copy of a
//! clone, outside version control, so each sees a change at once (atm-db keeps it in the claims store's file); atm-lib's
//! rules change it. Each section is keyed by task (a hint by its name) and keeps its insertion order, which decides the
//! order expired claims and decisions are applied in.

mod entry;

pub use entry::{Claim, Completion, Decision, Resolution, Wait, WaitingEntry};

use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::Instant;

/// The sections, in the order the record keeps them.
const SECTIONS: [&str; 5] = ["claims", "completed", "waiting", "resolved", "hints"];

/// Owns its stored object: each section an object, in [`SECTIONS`]' order.
#[derive(Debug, Clone, PartialEq)]
pub struct CoordinationRecord {
    fields: Map<String, Value>,
}

impl Default for CoordinationRecord {
    fn default() -> Self {
        Self::from_map(&Map::new())
    }
}

impl CoordinationRecord {
    /// The record a file's object holds: each section as it is when an object, else empty; anything else in it is
    /// dropped.
    #[must_use]
    pub fn from_map(stored: &Map<String, Value>) -> Self {
        let fields = SECTIONS
            .iter()
            .map(|name| {
                let section = stored
                    .get(*name)
                    .filter(|s| s.is_object())
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                ((*name).to_string(), section)
            })
            .collect();
        Self { fields }
    }

    /// The record as its file keeps it.
    #[must_use]
    pub fn to_map(&self) -> Map<String, Value> {
        self.fields.clone()
    }

    fn section(&self, name: &str) -> &Map<String, Value> {
        self.fields
            .get(name)
            .and_then(Value::as_object)
            .expect("from_map made every section an object")
    }

    fn section_mut(&mut self, name: &str) -> &mut Map<String, Value> {
        self.fields
            .get_mut(name)
            .and_then(Value::as_object_mut)
            .expect("from_map made every section an object")
    }

    /// The claim on `task`, any of its entries read as one.
    #[must_use]
    pub fn claim(&self, task: &str) -> Option<Claim> {
        self.section("claims").get(task).map(Claim::from_value)
    }

    /// Every claim, in the order they were taken.
    #[must_use]
    pub fn claims(&self) -> Vec<Claim> {
        self.section("claims")
            .values()
            .map(Claim::from_value)
            .collect()
    }

    /// The tasks claimed, whatever their entries hold.
    pub fn claimed(&self) -> impl Iterator<Item = &str> {
        self.section("claims").keys().map(String::as_str)
    }

    pub fn set_claim(&mut self, task: &str, claim: &Claim) {
        self.section_mut("claims")
            .insert(task.into(), claim.to_value());
    }

    /// The claim on `task` taken away, if there was one.
    pub fn remove_claim(&mut self, task: &str) -> Option<Claim> {
        self.section_mut("claims")
            .shift_remove(task)
            .map(|c| Claim::from_value(&c))
    }

    /// The claims whose lease ran out by `now` taken away, each with the task it was kept under, in the order they
    /// were taken.
    pub fn take_expired(&mut self, now: Instant) -> Vec<(String, Claim)> {
        let claims = self.section_mut("claims");
        let mut expired = Vec::new();
        claims.retain(|task, stored| {
            let claim = Claim::from_value(stored);
            let runs = claim.runs_at(now);
            if !runs {
                expired.push((task.clone(), claim));
            }
            runs
        });
        expired
    }

    /// The record as the loop's rule reads it: only its claims held at `now` (a lease running, an agent holding it).
    #[must_use]
    pub fn live(&self, now: Instant) -> Self {
        let mut live = self.clone();
        live.section_mut("claims")
            .retain(|_, stored| Claim::from_value(stored).holder(now).is_some());
        live
    }

    /// The record as a page shows it: its claims without their leases' ends and last renewals.
    #[must_use]
    pub fn without_leases(&self) -> Self {
        let mut shown = self.clone();
        for stored in shown.section_mut("claims").values_mut() {
            if stored.is_object() {
                *stored = Claim::from_value(stored).without_lease().to_value();
            }
        }
        shown
    }

    /// Whether `task` was finished in some working copy.
    #[must_use]
    pub fn is_completed(&self, task: &str) -> bool {
        self.section("completed").contains_key(task)
    }

    /// The tasks finished in some working copy.
    pub fn completed(&self) -> impl Iterator<Item = &str> {
        self.section("completed").keys().map(String::as_str)
    }

    pub fn set_completion(&mut self, task: &str, completion: &Completion) {
        self.section_mut("completed")
            .insert(task.into(), completion.to_value());
    }

    pub fn remove_completion(&mut self, task: &str) {
        self.section_mut("completed").shift_remove(task);
    }

    /// Where `task` waits, if it waits in some working copy.
    #[must_use]
    pub fn waiting(&self, task: &str) -> Option<WaitingEntry> {
        self.section("waiting")
            .get(task)
            .map(WaitingEntry::from_value)
    }

    /// Every waiting task by its key, in the order they began to wait.
    #[must_use]
    pub fn waiting_entries(&self) -> Vec<(String, WaitingEntry)> {
        self.section("waiting")
            .iter()
            .map(|(task, stored)| (task.clone(), WaitingEntry::from_value(stored)))
            .collect()
    }

    pub fn set_waiting(&mut self, task: &str, entry: &WaitingEntry) {
        self.section_mut("waiting")
            .insert(task.into(), entry.to_value());
    }

    pub fn remove_waiting(&mut self, task: &str) {
        self.section_mut("waiting").shift_remove(task);
    }

    /// Every decision waiting to be applied, by task, in the order they were made.
    #[must_use]
    pub fn resolutions(&self) -> Vec<(String, Resolution)> {
        self.section("resolved")
            .iter()
            .map(|(task, stored)| (task.clone(), Resolution::from_value(stored)))
            .collect()
    }

    /// The decision on `task` taken away, if there was one.
    pub fn take_resolution(&mut self, task: &str) -> Option<Resolution> {
        self.section_mut("resolved")
            .shift_remove(task)
            .map(|r| Resolution::from_value(&r))
    }

    /// `resolution` for `task`, after any made before.
    pub fn set_resolution(&mut self, task: &str, resolution: &Resolution) {
        self.section_mut("resolved")
            .insert(task.into(), resolution.to_value());
    }

    /// When hint `name` was last shown, as written.
    #[must_use]
    pub fn hint(&self, name: &str) -> Option<&str> {
        self.section("hints").get(name).and_then(Value::as_str)
    }

    pub fn set_hint(&mut self, name: &str, shown: &str) {
        self.section_mut("hints").insert(name.into(), json!(shown));
    }
}

impl Serialize for CoordinationRecord {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.fields.serialize(serializer)
    }
}

#[cfg(test)]
mod tests;
