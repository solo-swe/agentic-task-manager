//! What atm reads of a task, field by field: each as its own type, absent when the task doesn't have it or holds
//! something else there (`atm doctor` says so). The rules read a task through these, never by a field's name.

use serde_json::{Map, Value};

use super::{HistoryEntry, Task};
use crate::Instant;
use crate::py::truthy;
use crate::vocabulary::{Kind, Vocabulary};

impl Task {
    /// Its number in its project (`ATM-527`'s 527), with task keys.
    #[must_use]
    pub fn number(&self) -> Option<u64> {
        self.fields.get("number").and_then(Value::as_u64)
    }

    /// The key a served task carries beside its ID ([`crate::keys::with_key`] gives it one): the task file stores
    /// none, a task's key being its project's prefix and its number.
    #[must_use]
    pub fn key(&self) -> Option<&str> {
        self.text("key")
    }

    /// What its status means in `vocab` (to do, active, in review, blocked, done, skipped): what every rule acts on.
    #[must_use]
    pub fn kind(&self, vocab: &Vocabulary) -> Option<Kind> {
        vocab.kind_of(self.fields.get("status"))
    }

    /// Whether it is finished in `vocab`: done or skipped.
    #[must_use]
    pub fn is_finished(&self, vocab: &Vocabulary) -> bool {
        matches!(self.kind(vocab), Some(Kind::Done | Kind::Skipped))
    }

    /// Whether it still names a phase: a file from before sprints, which `atm db migrate` turns into them.
    #[must_use]
    pub fn has_phase(&self) -> bool {
        self.fields.contains_key("phase")
    }

    /// Its type, one of the project's own (`meta.types`).
    #[must_use]
    pub fn task_type(&self) -> Option<&str> {
        self.text("type")
    }

    /// Its own priority, as written on it (the project's default applies without one: [`Vocabulary::priority_of`]).
    #[must_use]
    pub fn priority(&self) -> Option<&str> {
        self.text("priority")
    }

    /// How urgent it is in `vocab`, the most urgent first (0): its own priority's place in the project's, the
    /// default's without one.
    #[must_use]
    pub fn priority_rank(&self, vocab: &Vocabulary) -> usize {
        vocab.priority_rank(self.fields.get("priority"))
    }

    /// Its description.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.text("description")
    }

    /// Its own release, as written on it (its sprint's applies without one: [`Vocabulary::effective_release`]).
    #[must_use]
    pub fn release(&self) -> Option<&str> {
        self.text("release")
    }

    /// Its own review mode, as written on it.
    #[must_use]
    pub fn review_mode(&self) -> Option<&str> {
        self.text("review")
    }

    /// Where its review stands (`approved`, `changes_requested`, `rejected`), once decided.
    #[must_use]
    pub fn review_state(&self) -> Option<&str> {
        self.text("review_state")
    }

    /// Whether it waits for its sprint's end-of-sprint review (a `batch` task done, not reviewed yet).
    #[must_use]
    pub fn awaits_sprint_review(&self) -> bool {
        self.text("sprint_review") == Some("pending")
    }

    /// Whether its work is done together with the user (`with: user`).
    #[must_use]
    pub fn is_with_user(&self) -> bool {
        self.text("with") == Some("user")
    }

    /// Who or what a blocked task waits on (`user`, `agent`).
    #[must_use]
    pub fn waiting_on(&self) -> Option<&str> {
        self.text("waiting_on")
    }

    /// The task it duplicates, when it was skipped as a duplicate.
    #[must_use]
    pub fn duplicate_of(&self) -> Option<&str> {
        self.text("duplicate_of").filter(|d| !d.is_empty())
    }

    /// How it ended, when that isn't its kind's default (`duplicate`, `obsolete`, …): atm stores no other.
    #[must_use]
    pub fn resolution(&self) -> Option<&str> {
        self.text("resolution").filter(|r| !r.is_empty())
    }

    /// The commit recorded for its work.
    #[must_use]
    pub fn commit(&self) -> Option<&str> {
        self.text("commit").filter(|c| !c.is_empty())
    }

    /// Who started this round of its work, as written on it (gone once it goes back to to do).
    #[must_use]
    pub fn started_by(&self) -> Option<&str> {
        self.text("started_by")
    }

    /// Who created it.
    #[must_use]
    pub fn created_by(&self) -> Option<&str> {
        self.text("created_by")
    }

    /// Who completed it.
    #[must_use]
    pub fn completed_by(&self) -> Option<&str> {
        self.text("completed_by")
    }

    /// Who works or worked on it: who started it, or the `agent` of a file written before v4.
    #[must_use]
    pub fn worker(&self) -> Option<&str> {
        self.fields
            .get("started_by")
            .filter(|v| truthy(v))
            .or_else(|| self.fields.get("agent"))
            .and_then(Value::as_str)
    }

    /// The code reviews of it, each as stored (`{id, ref}`).
    pub fn code_reviews(&self) -> impl Iterator<Item = &Map<String, Value>> {
        self.objects("code_reviews")
    }

    /// The phase it named before sprints, as text (a file not migrated yet).
    #[must_use]
    pub fn phase(&self) -> Option<String> {
        self.fields.get("phase").map(crate::py::py_str)
    }

    /// The tasks it waits for, by ID.
    pub fn dependencies(&self) -> impl Iterator<Item = &str> {
        self.texts("dependencies")
    }

    /// Its labels.
    pub fn labels(&self) -> impl Iterator<Item = &str> {
        self.texts("labels")
    }

    /// The components it belongs to, by ID.
    pub fn components(&self) -> impl Iterator<Item = &str> {
        self.texts("components")
    }

    /// The files its work touches.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.texts("files")
    }

    /// The keys and IDs it had before (a number that moved at a merge, an ID from before task keys).
    pub fn aliases(&self) -> impl Iterator<Item = &str> {
        self.texts("aliases")
    }

    /// The tasks it is related to, by ID.
    pub fn related(&self) -> impl Iterator<Item = &str> {
        self.texts("related")
    }

    /// The questions a blocked task asks.
    pub fn questions(&self) -> impl Iterator<Item = &str> {
        self.texts("questions")
    }

    /// Its notes, oldest first, each as stored (`{at, kind, text, by}`).
    pub fn notes(&self) -> impl Iterator<Item = &Map<String, Value>> {
        self.objects("notes")
    }

    /// Why its last attempt failed, in a file from before notes (`{at, reason}`): a failure is a note now.
    #[must_use]
    pub fn last_failure(&self) -> Option<HistoryEntry<'_>> {
        self.fields
            .get("last_failure")
            .and_then(Value::as_object)
            .filter(|failure| !failure.is_empty())
            .map(HistoryEntry::new)
    }

    /// The sprints it was in, oldest first (`{sprint, from, to}`).
    pub fn sprint_history(&self) -> impl Iterator<Item = HistoryEntry<'_>> {
        self.objects("sprint_history").map(HistoryEntry::new)
    }

    /// Each round of work on it, oldest first (`{from, to, by, outcome}`): one still going has no `to`.
    pub fn attempts(&self) -> impl Iterator<Item = HistoryEntry<'_>> {
        self.objects("attempts").map(HistoryEntry::new)
    }

    /// Each time it was blocked, oldest first (`{from, to, on}`).
    pub fn blocks(&self) -> impl Iterator<Item = HistoryEntry<'_>> {
        self.objects("blocks").map(HistoryEntry::new)
    }

    /// Each round of its review that ended, oldest first (`{from, to, decision}`).
    pub fn review_rounds(&self) -> impl Iterator<Item = HistoryEntry<'_>> {
        self.objects("reviews").map(HistoryEntry::new)
    }

    /// The requirements it meets, as written (an ID, or a link to where one is defined).
    pub fn requirements(&self) -> impl Iterator<Item = &str> {
        self.texts("requirements")
    }

    /// The use cases it serves, as written.
    pub fn use_cases(&self) -> impl Iterator<Item = &str> {
        self.texts("use_cases")
    }

    /// The pull request its work is in (`{number, url}`).
    #[must_use]
    pub fn pull_request(&self) -> Option<&Map<String, Value>> {
        self.fields.get("pr").and_then(Value::as_object)
    }

    /// The number of the pull request its work is in.
    #[must_use]
    pub fn pull_request_number(&self) -> Option<i64> {
        self.pull_request()?.get("number").and_then(Value::as_i64)
    }

    /// Whether its pull request was merged.
    #[must_use]
    pub fn is_merged(&self) -> bool {
        self.fields.get("merged_at").is_some_and(truthy)
    }

    /// Whether its work is in a pull request that isn't merged yet.
    #[must_use]
    pub fn in_open_pull_request(&self) -> bool {
        self.pull_request().is_some() && !self.is_merged()
    }

    /// When it was created. Like every time on a task, none when the field holds text that isn't a time.
    #[must_use]
    pub fn created_at(&self) -> Option<Instant> {
        self.instant("created_at")
    }

    /// When it was last changed.
    #[must_use]
    pub fn updated_at(&self) -> Option<Instant> {
        self.instant("updated_at")
    }

    /// When its work started.
    #[must_use]
    pub fn started_at(&self) -> Option<Instant> {
        self.instant("started_at")
    }

    /// When it was blocked, while it is.
    #[must_use]
    pub fn blocked_at(&self) -> Option<Instant> {
        self.instant("blocked_at")
    }

    /// When its review was asked for, this round.
    #[must_use]
    pub fn review_requested_at(&self) -> Option<Instant> {
        self.instant("review_requested_at")
    }

    /// When it was done.
    #[must_use]
    pub fn completed_at(&self) -> Option<Instant> {
        self.instant("completed_at")
    }

    /// When it was skipped.
    #[must_use]
    pub fn skipped_at(&self) -> Option<Instant> {
        self.instant("skipped_at")
    }

    /// When its pull request was merged.
    #[must_use]
    pub fn merged_at(&self) -> Option<Instant> {
        self.instant("merged_at")
    }

    /// When its review was decided.
    #[must_use]
    pub fn reviewed_at(&self) -> Option<Instant> {
        self.instant("reviewed_at")
    }

    /// When a finished task finished: when it was completed (done) or skipped, else when it was last changed, for
    /// files from before those were written.
    #[must_use]
    pub fn finished_at(&self) -> Option<Instant> {
        ["completed_at", "skipped_at", "updated_at"]
            .into_iter()
            .find_map(|field| self.instant(field))
    }

    /// A time field's time; none when it is missing or holds anything else.
    fn instant(&self, field: &str) -> Option<Instant> {
        self.text(field).and_then(Instant::parse)
    }

    /// A list field's entries that are text (the others are left out).
    fn texts(&self, field: &str) -> impl Iterator<Item = &str> {
        self.fields
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
    }

    /// A list field's entries that are objects.
    fn objects(&self, field: &str) -> impl Iterator<Item = &Map<String, Value>> {
        self.fields
            .get(field)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
    }
}

#[cfg(test)]
mod tests;
