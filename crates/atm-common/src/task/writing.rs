//! What a task's life writes on it: each step of its status's way (started, blocked, sent for review, decided, done,
//! skipped) as one change. Whether a step may happen is the state machine's to say (atm-lib's `state`); these only
//! record it.

use super::{
    Assignment, BlockedOn, CodeReviewLink, Heartbeat, HistoryEntry, Outcome, Question, ReviewState,
    SprintReviewState, Task, TaskResolution,
};
use crate::coordination::WaitingEntry;
use crate::ids::{CommitSha, ProjectReference, Source, TaskReference};
use crate::vocabulary::{Kind, Vocabulary};
use crate::{Actor, Instant, Person, PullRequestRef, StatusId};

/// Who the task records as having acted: none when no one is, or one with an empty name.
pub(super) fn named(by: Option<&Actor>) -> Option<Actor> {
    by.filter(|by| **by != "").cloned()
}

/// A list field gains `entry` at its end: its first, when the task has none, or none that is a list.
fn push<T>(list: &mut Option<Vec<T>>, entry: T) {
    list.get_or_insert_with(Vec::new).push(entry);
}

impl Task {
    /// Every change records when, and by whom when someone is named (CLI-3.5).
    pub fn touch(&mut self, by: Option<&Actor>, at: Instant) {
        self.updated_at = Some(at);
        if let Some(by) = named(by) {
            self.updated_by = Some(by);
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
        // Its first to-do status: a vocabulary always has one (it refuses a list without)
        let todo = vocab.statuses_of(Kind::Todo).first().copied().cloned();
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
            self.commit = None;
        }
    }

    /// The fields an attempt at it leaves go (DM-4.4).
    fn clear_attempt(&mut self) {
        self.started_at = None;
        self.completed_at = None;
        self.skipped_at = None;
        self.started_by = None;
        self.completed_by = None;
        self.started_by_person = None;
        self.completed_by_person = None;
        self.agent = None;
        self.review_requested_at = None;
        self.waiting_on = None;
        self.questions = None;
        self.blocked_at = None;
        self.sprint_review = None;
        self.resolution = None;
        self.duplicate_of = None;
        self.release_worker();
    }

    /// No one works on it any more (back to do, done or skipped): its worker and heartbeat go.
    fn release_worker(&mut self) {
        self.worker = None;
        self.heartbeat = None;
    }

    /// Its worker was seen: by one of its commands, or its review watch.
    pub fn beat(&mut self, heartbeat: Heartbeat) {
        self.heartbeat = Some(heartbeat);
    }

    /// Its heartbeat goes, as a store that keeps it elsewhere writes it (`json-git`: on the machine).
    pub fn forget_heartbeat(&mut self) {
        self.heartbeat = None;
    }

    /// Its attempt as it ends (ATM-721): `{from, to, by[, outcome]}` in `attempts`, from its `started_at` to `to`, by
    /// who started it, so its work still counts once going back to to do clears the attempt's fields. A task never
    /// started records none, nor one already recorded (a lapse ends it at its last update, before
    /// [`Task::back_to_todo`]).
    pub fn end_attempt(&mut self, to: Instant, outcome: Option<Outcome>) {
        let Some(from) = self.started_at else {
            return;
        };
        if self.attempts().any(|attempt| attempt.from() == Some(from)) {
            return;
        }
        let by = named(self.started_by.as_ref().or(self.agent.as_ref()));
        let mut attempt = HistoryEntry::interval(from, to.max(from), None, outcome);
        if let Some(by) = by {
            attempt.worked_by(by);
        }
        push(&mut self.attempts, attempt);
    }

    /// Its status becomes `status` (one of the project's own).
    pub fn set_status(&mut self, status: &StatusId) {
        self.status = Some(status.clone());
    }

    /// Its wait on a question ended at `at`: the block is kept in `blocks` with who it waited on, so waiting time can
    /// be measured. Nothing for a task that records no block.
    pub fn end_block(&mut self, at: Instant) {
        let Some(from) = self.blocked_at else {
            return;
        };
        let block = HistoryEntry::interval(from, at, self.waiting_on, None);
        push(&mut self.blocks, block);
    }

    /// Its round of review ended: kept in `reviews`, from when it was asked for to when it was decided (`at` for one
    /// never decided), with the decision when there is one. Nothing for a task no review was asked for.
    pub fn end_review_round(&mut self, at: Instant) {
        let Some(from) = self.review_requested_at else {
            return;
        };
        let decided = self.review_state.and_then(ReviewState::outcome);
        let round = HistoryEntry::interval(from, self.reviewed_at.unwrap_or(at), None, decided);
        push(&mut self.review_rounds, round);
    }

    /// The last review's decision goes: a new round, or work, starts without it.
    pub fn forget_review_decision(&mut self) {
        self.review_state = None;
        self.reviewed_at = None;
    }

    /// Blocked at `at`, waiting on `waiting_on` with `questions`.
    pub fn block(&mut self, waiting_on: BlockedOn, questions: &[Question], at: Instant) {
        self.waiting_on = Some(waiting_on);
        self.questions = Some(questions.to_vec());
        self.blocked_at = Some(at);
    }

    /// A review of it was asked for at `at`: it waits for the reviewer.
    pub fn request_review(&mut self, at: Instant) {
        self.review_requested_at = Some(at);
        self.review_state = Some(ReviewState::Waiting);
    }

    /// Its review was decided at `at` (one of [`ReviewState::DECISIONS`]).
    pub fn decide_review(&mut self, decision: ReviewState, at: Instant) {
        self.review_state = Some(decision);
        self.reviewed_at = Some(at);
    }

    /// Its block settled by a person's decision (skipped, or done: ATM-1150): who it waited on, its questions and when it
    /// was blocked go; [`Task::end_block`] keeps the interval in its history.
    pub fn stop_waiting(&mut self) {
        self.waiting_on = None;
        self.questions = None;
        self.blocked_at = None;
    }

    /// Skipped at `at`: it waits on nothing any more. `resolution` says why when it isn't the default (won't do),
    /// `duplicate_of` the task it duplicates.
    pub fn skip(
        &mut self,
        at: Instant,
        resolution: Option<TaskResolution>,
        duplicate_of: Option<&TaskReference>,
    ) {
        self.stop_waiting();
        self.release_worker();
        self.skipped_at = Some(at);
        if let Some(resolution) = resolution {
            self.resolution = Some(resolution);
        }
        if let Some(duplicate_of) = duplicate_of {
            self.duplicate_of = Some(duplicate_of.clone());
        }
    }

    /// Its work started at `at`, by `by` when someone is named: a new round of work, so what the last one left (its
    /// review asked for, its completion) goes.
    pub fn start(&mut self, at: Instant, by: Option<&Actor>) {
        self.started_at = Some(at);
        self.review_requested_at = None;
        self.completed_at = None;
        self.completed_by = None;
        self.completed_by_person = None;
        self.agent = None;
        if let Some(by) = named(by) {
            self.started_by = Some(by.clone());
            self.worker = Some(Assignment::new(by, at));
            // The last worker's heartbeat was theirs: a store that keeps heartbeats beats for this one (ATM-1085)
            self.heartbeat = None;
        }
    }

    /// `person` started its work (ATM-900): the person whose agent, or who in a terminal, it was.
    pub fn record_person_at_start(&mut self, person: &Person) {
        self.started_by_person = Some(person.clone());
    }

    /// `person` finished it.
    pub fn record_person_at_done(&mut self, person: &Person) {
        self.completed_by_person = Some(person.clone());
    }

    /// Done at `at`, by `by` when someone is named, with its `commit` when one is given.
    pub fn complete(&mut self, at: Instant, by: Option<&Actor>, commit: Option<&CommitSha>) {
        self.release_worker();
        self.completed_at = Some(at);
        if let Some(by) = named(by) {
            self.completed_by = Some(by);
        }
        if let Some(commit) = commit {
            self.commit = Some(commit.clone());
        }
    }

    /// The commit of its work is `sha`.
    pub fn record_commit(&mut self, sha: &CommitSha) {
        self.commit = Some(sha.clone());
    }

    /// Its work is in pull request `number` at `url`: one not merged yet, whatever an earlier one was.
    pub fn record_pull_request(&mut self, number: i64, url: &str) {
        self.pr = Some(PullRequestRef::new(number, Some(url)));
        self.merged_at = None;
    }

    /// Its pull request was merged at `at`.
    pub fn record_merge(&mut self, at: Instant) {
        self.merged_at = Some(at);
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
        self.code_reviews = (!links.is_empty()).then_some(links);
    }

    /// It was made from `source` (an inbox item, a task): named in `from`, once.
    pub fn record_source(&mut self, source: &Source) {
        if !self.sources().any(|known| known == source) {
            push(&mut self.sources, source.clone());
        }
    }

    /// It was left here by another project's agent, from `project` (ATM-772).
    pub fn record_from_project(&mut self, project: &ProjectReference) {
        self.from_project = Some(project.clone());
    }

    /// It waits for its sprint's end-of-sprint review.
    pub fn await_sprint_review(&mut self) {
        self.sprint_review = Some(SprintReviewState::Pending);
    }

    /// Its sprint's end-of-sprint review looked at it.
    pub fn pass_sprint_review(&mut self) {
        self.sprint_review = Some(SprintReviewState::Reviewed);
    }

    /// It waits as `record` says another working copy left it (the clone's shared record of a task blocked or in
    /// review there): its status there, and who it waits on, its questions and its review's state when the record
    /// has them. Questions longer than a note are left out (the record reads only those a question may be).
    pub fn wait_as(&mut self, record: &WaitingEntry) {
        // The status there, as that copy's task file has it: one that is no status ID is none
        if let Some(status) = record.status() {
            self.set_status(status);
        }
        if let Some(on) = record.waiting_on() {
            self.waiting_on = Some(on);
        }
        let questions: Vec<Question> = record.questions().cloned().collect();
        if !questions.is_empty() {
            self.questions = Some(questions);
        }
        if let Some(state) = record.review_state() {
            self.review_state = Some(state);
        }
    }
}

#[cfg(test)]
mod tests;
