//! What a task's life writes on it: each step of its status's way (started, blocked, sent for review, decided, done,
//! skipped) as one change, its fields written in the order the task file has always had them. Whether a step may
//! happen is the state machine's to say (atm-lib's `state`); these only record it.

use serde_json::{Map, Value, json};

use super::Task;
use crate::coordination::WaitingEntry;
use crate::py::truthy;
use crate::vocabulary::{Kind, Vocabulary};
use crate::{Actor, Instant};

/// The fields an attempt at a task leaves, which going back to to do clears (DM-4.4).
const ATTEMPT_FIELDS: [&str; 13] = [
    "started_at",
    "completed_at",
    "skipped_at",
    "started_by",
    "completed_by",
    "agent",
    "review_requested_at",
    "waiting_on",
    "questions",
    "blocked_at",
    "sprint_review",
    "resolution",
    "duplicate_of",
];

impl Task {
    /// Every change records when, and by whom when someone is named (CLI-3.5).
    pub fn touch(&mut self, by: Option<&Actor>, at: Instant) {
        self.insert("updated_at".into(), json!(at));
        if let Some(by) = by.map(ToString::to_string).filter(|b| !b.is_empty()) {
            self.insert("updated_by".into(), json!(by));
        }
    }

    /// Back to the project's first to-do status at `at`, by `by`: its attempt is kept in `attempts`, ended where its
    /// work stopped, and the attempt's timestamps and actors go. Its commit goes too, unless `keep_commit`: an expired
    /// lease or a release leaves the work in git, to be finished later.
    pub fn back_to_todo(
        &mut self,
        vocab: &Vocabulary,
        by: Option<&Actor>,
        at: Instant,
        keep_commit: bool,
    ) {
        let todo = vocab
            .statuses_of(Kind::Todo)
            .first()
            .map_or_else(|| "todo".into(), |s| (*s).to_string());
        // The attempt ended where its work stopped: when it was done, skipped, sent for review or blocked; at `at`
        // while an agent was still at it
        let stopped = match vocab.kind_of(self.get("status")) {
            Some(Kind::Done) => "completed_at",
            Some(Kind::Skipped) => "skipped_at",
            Some(Kind::Review) => "review_requested_at",
            Some(Kind::Blocked) => "blocked_at",
            _ => "",
        };
        let end = self
            .get(stopped)
            .and_then(Value::as_str)
            .and_then(Instant::parse)
            .unwrap_or(at);
        self.end_attempt(end, None);
        self.insert("status".into(), json!(todo));
        self.touch(by, at);
        for field in ATTEMPT_FIELDS {
            self.shift_remove(field);
        }
        if !keep_commit {
            self.shift_remove("commit");
        }
    }

    /// Its attempt as it ends (ATM-721): `{from, to, by[, outcome]}` in `attempts`, from its `started_at` to `to`, by
    /// who started it, so its work still counts once going back to to do clears the attempt's fields. A task never
    /// started records none, nor one already recorded (a lapse ends it at its last update, before
    /// [`Task::back_to_todo`]).
    pub fn end_attempt(&mut self, to: Instant, outcome: Option<&str>) {
        let Some(from) = self.get("started_at").filter(|v| truthy(v)).cloned() else {
            return;
        };
        let recorded = self
            .get("attempts")
            .and_then(Value::as_array)
            .is_some_and(|list| list.iter().any(|a| a.get("from") == Some(&from)));
        if recorded {
            return;
        }
        let by = self
            .get("started_by")
            .or_else(|| self.get("agent"))
            .filter(|v| truthy(v))
            .cloned();
        let to = if from
            .as_str()
            .and_then(Instant::parse)
            .is_some_and(|f| f > to)
        {
            from.clone()
        } else {
            json!(to)
        };
        self.add_interval("attempts", &from, &to, None, outcome);
        if let (Some(by), Some(Value::Array(list))) = (by, self.get_mut("attempts"))
            && let Some(Value::Object(last)) = list.last_mut()
        {
            last.insert("by".into(), by);
        }
    }

    /// `{from, to[, on][, outcome]}` appended to its list `field`: `blocks` (with who it waited on), `reviews` (with
    /// what the review decided) or `attempts` (how the attempt ended).
    fn add_interval(
        &mut self,
        field: &str,
        start: &Value,
        end: &Value,
        on: Option<&Value>,
        outcome: Option<&str>,
    ) {
        let mut interval = Map::new();
        interval.insert("from".into(), start.clone());
        interval.insert("to".into(), end.clone());
        if let Some(on) = on.filter(|v| truthy(v)) {
            interval.insert("on".into(), on.clone());
        }
        if let Some(outcome) = outcome {
            interval.insert("outcome".into(), json!(outcome));
        }
        let list = self.entry(field).or_insert_with(|| json!([]));
        if !list.is_array() {
            *list = json!([]);
        }
        if let Value::Array(items) = list {
            items.push(Value::Object(interval));
        }
    }

    /// Its status becomes `status` (one of the project's own).
    pub fn set_status(&mut self, status: &str) {
        self.insert("status".into(), json!(status));
    }

    /// Its wait on a question ended at `at`: the block is kept in `blocks` with who it waited on, so waiting time can
    /// be measured. Nothing for a task that records no block.
    pub fn end_block(&mut self, at: Instant) {
        let Some(from) = self.get("blocked_at").filter(|v| truthy(v)).cloned() else {
            return;
        };
        let on = self.get("waiting_on").cloned();
        self.add_interval("blocks", &from, &json!(at), on.as_ref(), None);
    }

    /// Its round of review ended: kept in `reviews`, from when it was asked for to when it was decided (`at` for one
    /// never decided), with the decision when it is one of `decisions`. Nothing for a task no review was asked for.
    pub fn end_review_round(&mut self, at: Instant, decisions: &[&str]) {
        let Some(from) = self
            .get("review_requested_at")
            .filter(|v| truthy(v))
            .cloned()
        else {
            return;
        };
        let decided = self
            .text("review_state")
            .filter(|state| decisions.contains(state))
            .map(String::from);
        let to = self
            .get("reviewed_at")
            .filter(|v| truthy(v))
            .cloned()
            .unwrap_or_else(|| json!(at));
        self.add_interval("reviews", &from, &to, None, decided.as_deref());
    }

    /// The last review's decision goes: a new round, or work, starts without it.
    pub fn forget_review_decision(&mut self) {
        self.shift_remove("review_state");
        self.shift_remove("reviewed_at");
    }

    /// Blocked at `at`, waiting on `waiting_on` with `questions`.
    pub fn block(&mut self, waiting_on: Option<&str>, questions: &[String], at: Instant) {
        self.insert("waiting_on".into(), json!(waiting_on));
        self.insert("questions".into(), json!(questions));
        self.insert("blocked_at".into(), json!(at));
    }

    /// A review of it was asked for at `at`: it waits for the reviewer.
    pub fn request_review(&mut self, at: Instant) {
        self.insert("review_requested_at".into(), json!(at));
        self.insert("review_state".into(), json!("waiting"));
    }

    /// Its review was decided at `at` (`approved`, `changes_requested` or `rejected`).
    pub fn decide_review(&mut self, decision: Option<&str>, at: Instant) {
        self.insert("review_state".into(), json!(decision));
        self.insert("reviewed_at".into(), json!(at));
    }

    /// Skipped at `at`: it waits on nothing any more. `resolution` says why when it isn't the default (won't do),
    /// `duplicate_of` the task it duplicates.
    pub fn skip(&mut self, at: Instant, resolution: Option<&str>, duplicate_of: Option<&str>) {
        for field in ["waiting_on", "questions", "blocked_at"] {
            self.shift_remove(field);
        }
        self.insert("skipped_at".into(), json!(at));
        if let Some(resolution) = resolution {
            self.insert("resolution".into(), json!(resolution));
        }
        if let Some(duplicate_of) = duplicate_of {
            self.insert("duplicate_of".into(), json!(duplicate_of));
        }
    }

    /// Its work started at `at`, by `by` when someone is named: a new round of work, so what the last one left (its
    /// review asked for, its completion) goes.
    pub fn start(&mut self, at: Instant, by: Option<&str>) {
        self.insert("started_at".into(), json!(at));
        for field in [
            "review_requested_at",
            "completed_at",
            "completed_by",
            "agent",
        ] {
            self.shift_remove(field);
        }
        if let Some(by) = by {
            self.insert("started_by".into(), json!(by));
        }
    }

    /// Done at `at`, by `by` when someone is named, with its `commit` when one is given.
    pub fn complete(&mut self, at: Instant, by: Option<&str>, commit: Option<&str>) {
        self.insert("completed_at".into(), json!(at));
        if let Some(by) = by {
            self.insert("completed_by".into(), json!(by));
        }
        if let Some(commit) = commit {
            self.insert("commit".into(), json!(commit));
        }
    }

    /// The commit of its work is `sha`.
    pub fn record_commit(&mut self, sha: &str) {
        self.insert("commit".into(), json!(sha));
    }

    /// Its work is in pull request `number` at `url`: one not merged yet, whatever an earlier one was.
    pub fn record_pull_request(&mut self, number: i64, url: &str) {
        self.insert("pr".into(), json!({"number": number, "url": url}));
        self.shift_remove("merged_at");
    }

    /// Its pull request was merged at `at`.
    pub fn record_merge(&mut self, at: Instant) {
        self.insert("merged_at".into(), json!(at));
    }

    /// A code review of it: `review` (`{id, ref}`) joins its reviews, or leaves them with `linked` false; a task with
    /// none left names none.
    pub fn link_code_review(&mut self, review: &Value, linked: bool) {
        let mut links: Vec<Value> = self
            .get("code_reviews")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        links.retain(|link| link.get("id") != review.get("id"));
        if linked {
            links.push(review.clone());
        }
        if links.is_empty() {
            self.shift_remove("code_reviews");
        } else {
            self.insert("code_reviews".into(), Value::Array(links));
        }
    }

    /// It came from the inbox item `item`: named in `from`, once.
    pub fn record_source(&mut self, item: &str) {
        let from = self.entry("from").or_insert_with(|| json!([]));
        if !from.is_array() {
            *from = json!([]);
        }
        if let Value::Array(items) = from
            && !items.iter().any(|i| i == item)
        {
            items.push(json!(item));
        }
    }

    /// It waits for its sprint's end-of-sprint review.
    pub fn await_sprint_review(&mut self) {
        self.insert("sprint_review".into(), json!("pending"));
    }

    /// Its sprint's end-of-sprint review looked at it.
    pub fn pass_sprint_review(&mut self) {
        self.insert("sprint_review".into(), json!("reviewed"));
    }

    /// It waits as `record` says another working copy left it (the clone's shared record of a task blocked or in
    /// review there): its status there, and who it waits on, its questions and its review's state when the record
    /// has them.
    pub fn wait_as(&mut self, record: &WaitingEntry) {
        self.insert("status".into(), json!(record.status()));
        if let Some(on) = record.waiting_on().filter(|on| !on.is_empty()) {
            self.insert("waiting_on".into(), json!(on));
        }
        let questions: Vec<&str> = record.questions().collect();
        if !questions.is_empty() {
            self.insert("questions".into(), json!(questions));
        }
        if let Some(state) = record.review_state().filter(|s| !s.is_empty()) {
            self.insert("review_state".into(), json!(state));
        }
    }
}

#[cfg(test)]
mod tests;
