//! What a task's life writes on it: each step of its status's way (started, blocked, sent for review, decided, done,
//! skipped) as one change, its fields written in the order the task file has always had them. Whether a step may
//! happen is the state machine's to say (atm-lib's `state`); these only record it.

use super::{CodeReviewLink, HistoryEntry, Question, Task};
use crate::coordination::WaitingEntry;
use crate::json_record::Layout;
use crate::vocabulary::{Kind, Vocabulary};
use crate::{Actor, Instant, PullRequestRef, StatusId};

/// The name the task stores of who acted: none when no one is, or one with an empty name.
pub(super) fn named(by: Option<&Actor>) -> Option<String> {
    by.map(ToString::to_string).filter(|b| !b.is_empty())
}

/// A list field gains `entry` at its end: its first, when the task has none, or none that is a list.
fn push<T>(list: &mut Option<Vec<T>>, layout: &mut Layout, name: &str, entry: T) {
    list.get_or_insert_with(Vec::new).push(entry);
    layout.place(name);
}

impl Task {
    /// Every change records when, and by whom when someone is named (CLI-3.5).
    pub fn touch(&mut self, by: Option<&Actor>, at: Instant) {
        Self::put(&mut self.updated_at, &mut self.layout, "updated_at", at);
        if let Some(by) = named(by) {
            Self::put(&mut self.updated_by, &mut self.layout, "updated_by", by);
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
        // A project with no to-do status: the defaults' (todo)
        let todo = vocab
            .statuses_of(Kind::Todo)
            .first()
            .copied()
            .or_else(|| {
                crate::vocabulary::default_statuses()
                    .iter()
                    .find(|s| s.kind == Kind::Todo)
                    .map(|s| &s.id)
            })
            .cloned();
        // The attempt ended where its work stopped: when it was done, skipped, sent for review or blocked; at `at`
        // while an agent was still at it
        let stopped = match self.kind(vocab) {
            Some(Kind::Done) => self.completed_at,
            Some(Kind::Skipped) => self.skipped_at,
            Some(Kind::Review) => self.review_requested_at,
            Some(Kind::Blocked) => self.blocked_at,
            _ => None,
        };
        self.end_attempt(stopped.unwrap_or(at), None);
        if let Some(todo) = todo {
            self.set_status(&todo);
        }
        self.touch(by, at);
        self.clear_attempt();
        if !keep_commit {
            Self::take(&mut self.commit, &mut self.layout, "commit");
        }
    }

    /// The fields an attempt at it leaves go (DM-4.4).
    fn clear_attempt(&mut self) {
        let layout = &mut self.layout;
        Self::take(&mut self.started_at, layout, "started_at");
        Self::take(&mut self.completed_at, layout, "completed_at");
        Self::take(&mut self.skipped_at, layout, "skipped_at");
        Self::take(&mut self.started_by, layout, "started_by");
        Self::take(&mut self.completed_by, layout, "completed_by");
        Self::take(&mut self.agent, layout, "agent");
        Self::take(&mut self.review_requested_at, layout, "review_requested_at");
        Self::take(&mut self.waiting_on, layout, "waiting_on");
        Self::take(&mut self.questions, layout, "questions");
        Self::take(&mut self.blocked_at, layout, "blocked_at");
        Self::take(&mut self.sprint_review, layout, "sprint_review");
        Self::take(&mut self.resolution, layout, "resolution");
        Self::take(&mut self.duplicate_of, layout, "duplicate_of");
    }

    /// Its attempt as it ends (ATM-721): `{from, to, by[, outcome]}` in `attempts`, from its `started_at` to `to`, by
    /// who started it, so its work still counts once going back to to do clears the attempt's fields. A task never
    /// started records none, nor one already recorded (a lapse ends it at its last update, before
    /// [`Task::back_to_todo`]).
    pub fn end_attempt(&mut self, to: Instant, outcome: Option<&str>) {
        let Some(from) = self.started_at else {
            return;
        };
        if self.attempts().any(|attempt| attempt.from() == Some(from)) {
            return;
        }
        let by = self
            .started_by
            .as_ref()
            .or(self.agent.as_ref())
            .filter(|by| !by.is_empty())
            .cloned();
        let mut attempt = HistoryEntry::interval(from, to.max(from), None, outcome);
        if let Some(by) = by {
            attempt.worked_by(by);
        }
        push(&mut self.attempts, &mut self.layout, "attempts", attempt);
    }

    /// Its status becomes `status` (one of the project's own).
    pub fn set_status(&mut self, status: &StatusId) {
        Self::put(
            &mut self.status,
            &mut self.layout,
            "status",
            status.as_str().to_string(),
        );
    }

    /// Its wait on a question ended at `at`: the block is kept in `blocks` with who it waited on, so waiting time can
    /// be measured. Nothing for a task that records no block.
    pub fn end_block(&mut self, at: Instant) {
        let Some(from) = self.blocked_at else {
            return;
        };
        let on = self.waiting_on.as_deref().filter(|on| !on.is_empty());
        let block = HistoryEntry::interval(from, at, on, None);
        push(&mut self.blocks, &mut self.layout, "blocks", block);
    }

    /// Its round of review ended: kept in `reviews`, from when it was asked for to when it was decided (`at` for one
    /// never decided), with the decision when it is one of `decisions`. Nothing for a task no review was asked for.
    pub fn end_review_round(&mut self, at: Instant, decisions: &[&str]) {
        let Some(from) = self.review_requested_at else {
            return;
        };
        let decided = self
            .review_state()
            .filter(|state| decisions.contains(state));
        let round = HistoryEntry::interval(from, self.reviewed_at.unwrap_or(at), None, decided);
        push(&mut self.review_rounds, &mut self.layout, "reviews", round);
    }

    /// The last review's decision goes: a new round, or work, starts without it.
    pub fn forget_review_decision(&mut self) {
        Self::take(&mut self.review_state, &mut self.layout, "review_state");
        Self::take(&mut self.reviewed_at, &mut self.layout, "reviewed_at");
    }

    /// Blocked at `at`, waiting on `waiting_on` with `questions`.
    pub fn block(&mut self, waiting_on: &str, questions: &[Question], at: Instant) {
        let layout = &mut self.layout;
        Self::put(
            &mut self.waiting_on,
            layout,
            "waiting_on",
            waiting_on.to_string(),
        );
        Self::put(&mut self.questions, layout, "questions", questions.to_vec());
        Self::put(&mut self.blocked_at, layout, "blocked_at", at);
    }

    /// A review of it was asked for at `at`: it waits for the reviewer.
    pub fn request_review(&mut self, at: Instant) {
        let layout = &mut self.layout;
        Self::put(
            &mut self.review_requested_at,
            layout,
            "review_requested_at",
            at,
        );
        Self::put(
            &mut self.review_state,
            layout,
            "review_state",
            "waiting".into(),
        );
    }

    /// Its review was decided at `at` (`approved`, `changes_requested` or `rejected`).
    pub fn decide_review(&mut self, decision: &str, at: Instant) {
        let layout = &mut self.layout;
        Self::put(
            &mut self.review_state,
            layout,
            "review_state",
            decision.to_string(),
        );
        Self::put(&mut self.reviewed_at, layout, "reviewed_at", at);
    }

    /// Skipped at `at`: it waits on nothing any more. `resolution` says why when it isn't the default (won't do),
    /// `duplicate_of` the task it duplicates.
    pub fn skip(&mut self, at: Instant, resolution: Option<&str>, duplicate_of: Option<&str>) {
        let layout = &mut self.layout;
        Self::take(&mut self.waiting_on, layout, "waiting_on");
        Self::take(&mut self.questions, layout, "questions");
        Self::take(&mut self.blocked_at, layout, "blocked_at");
        Self::put(&mut self.skipped_at, layout, "skipped_at", at);
        if let Some(resolution) = resolution {
            Self::put(
                &mut self.resolution,
                layout,
                "resolution",
                resolution.to_string(),
            );
        }
        if let Some(duplicate_of) = duplicate_of {
            Self::put(
                &mut self.duplicate_of,
                layout,
                "duplicate_of",
                duplicate_of.to_string(),
            );
        }
    }

    /// Its work started at `at`, by `by` when someone is named: a new round of work, so what the last one left (its
    /// review asked for, its completion) goes.
    pub fn start(&mut self, at: Instant, by: Option<&Actor>) {
        let layout = &mut self.layout;
        Self::put(&mut self.started_at, layout, "started_at", at);
        Self::take(&mut self.review_requested_at, layout, "review_requested_at");
        Self::take(&mut self.completed_at, layout, "completed_at");
        Self::take(&mut self.completed_by, layout, "completed_by");
        Self::take(&mut self.agent, layout, "agent");
        if let Some(by) = named(by) {
            Self::put(&mut self.started_by, layout, "started_by", by);
        }
    }

    /// Done at `at`, by `by` when someone is named, with its `commit` when one is given.
    pub fn complete(&mut self, at: Instant, by: Option<&Actor>, commit: Option<&str>) {
        let layout = &mut self.layout;
        Self::put(&mut self.completed_at, layout, "completed_at", at);
        if let Some(by) = named(by) {
            Self::put(&mut self.completed_by, layout, "completed_by", by);
        }
        if let Some(commit) = commit {
            Self::put(&mut self.commit, layout, "commit", commit.to_string());
        }
    }

    /// The commit of its work is `sha`.
    pub fn record_commit(&mut self, sha: &str) {
        Self::put(
            &mut self.commit,
            &mut self.layout,
            "commit",
            sha.to_string(),
        );
    }

    /// Its work is in pull request `number` at `url`: one not merged yet, whatever an earlier one was.
    pub fn record_pull_request(&mut self, number: i64, url: &str) {
        let pr = PullRequestRef::new(number, Some(url));
        Self::put(&mut self.pr, &mut self.layout, "pr", pr);
        Self::take(&mut self.merged_at, &mut self.layout, "merged_at");
    }

    /// Its pull request was merged at `at`.
    pub fn record_merge(&mut self, at: Instant) {
        Self::put(&mut self.merged_at, &mut self.layout, "merged_at", at);
    }

    /// The pull request links on the `old` repository address point at the `new` one (the repository moved): only
    /// the link changes. Whether it did.
    pub fn move_pull_request(&mut self, old: &str, new: &str) -> bool {
        let Some(pr) = self.pr.as_mut() else {
            return false;
        };
        let Some(link) = pr
            .url()
            .filter(|link| *link == old || link.starts_with(&format!("{old}/")))
        else {
            return false;
        };
        let moved = format!("{new}{}", &link[old.len()..]);
        pr.move_to(&moved);
        true
    }

    /// A code review of it: `review` joins its reviews (in the place of a link to the same review, last), or leaves
    /// them with `linked` false; a task with none left names none.
    pub fn link_code_review(&mut self, review: &CodeReviewLink, linked: bool) {
        let mut links: Vec<CodeReviewLink> = self.code_reviews().cloned().collect();
        links.retain(|link| link.id() != review.id());
        if linked {
            links.push(review.clone());
        }
        if links.is_empty() {
            Self::take(&mut self.code_reviews, &mut self.layout, "code_reviews");
        } else {
            Self::put(
                &mut self.code_reviews,
                &mut self.layout,
                "code_reviews",
                links,
            );
        }
    }

    /// It came from the inbox item `item`: named in `from`, once.
    pub fn record_source(&mut self, item: &str) {
        if !self.sources().any(|source| source == item) {
            push(
                &mut self.sources,
                &mut self.layout,
                "from",
                item.to_string(),
            );
        }
    }

    /// It waits for its sprint's end-of-sprint review.
    pub fn await_sprint_review(&mut self) {
        Self::put(
            &mut self.sprint_review,
            &mut self.layout,
            "sprint_review",
            "pending".into(),
        );
    }

    /// Its sprint's end-of-sprint review looked at it.
    pub fn pass_sprint_review(&mut self) {
        Self::put(
            &mut self.sprint_review,
            &mut self.layout,
            "sprint_review",
            "reviewed".into(),
        );
    }

    /// It waits as `record` says another working copy left it (the clone's shared record of a task blocked or in
    /// review there): its status there, and who it waits on, its questions and its review's state when the record
    /// has them. Questions longer than a note are left out (the record reads only those a question may be).
    pub fn wait_as(&mut self, record: &WaitingEntry) {
        // The status there, as that copy's task file has it: one that is no status ID is none
        if let Some(status) = record.status().and_then(|s| StatusId::parse(s).ok()) {
            self.set_status(&status);
        }
        let layout = &mut self.layout;
        if let Some(on) = record.waiting_on().filter(|on| !on.is_empty()) {
            Self::put(&mut self.waiting_on, layout, "waiting_on", on.to_string());
        }
        let questions: Vec<Question> = record.questions().cloned().collect();
        if !questions.is_empty() {
            Self::put(&mut self.questions, layout, "questions", questions);
        }
        if let Some(state) = record.review_state().filter(|s| !s.is_empty()) {
            Self::put(
                &mut self.review_state,
                layout,
                "review_state",
                state.to_string(),
            );
        }
    }
}

#[cfg(test)]
mod tests;
