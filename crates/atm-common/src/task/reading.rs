//! What atm reads of a task, field by field: each as its own type, absent when the task doesn't have it or holds
//! something else there (`atm doctor` says so). The rules read a task through these.

use super::mentions::mentioned_paths;
use super::{
    BlockedOn, CodeReviewLink, Collaborator, HistoryEntry, Note, Question, ReviewMode, ReviewState,
    SprintReviewState, Task, TaskResolution,
};
use crate::ids::{
    CommitSha, ComponentId, Label, PriorityId, ProjectPath, ProjectReference, ReleaseId, Source,
    TaskAlias, TaskKey, TaskReference, TypeId,
};
use crate::vocabulary::{Kind, Vocabulary};
use crate::{Actor, Instant, Person, PullRequestRef};

/// A list field's entries, none when the task has none.
fn entries<T>(list: Option<&Vec<T>>) -> std::slice::Iter<'_, T> {
    list.map_or([].iter(), |list| list.iter())
}

/// A list field's texts.
fn texts(list: Option<&Vec<String>>) -> impl Iterator<Item = &str> {
    entries(list).map(String::as_str)
}

/// Who did something, as written on the task: none for an empty name (no one).
fn someone(actor: Option<&Actor>) -> Option<&Actor> {
    actor.filter(|actor| *actor != "")
}

impl Task {
    /// Its number in its project (`ATM-527`'s 527), with task keys.
    #[must_use]
    pub fn number(&self) -> Option<u64> {
        self.number
    }

    /// The key a served task carries beside its ID ([`crate::keys::with_key`] gives it one): the task file stores
    /// none, a task's key being its project's prefix and its number.
    #[must_use]
    pub fn key(&self) -> Option<&TaskKey> {
        self.key.as_ref()
    }

    /// What its status means in `vocab` (to do, active, in review, blocked, done, skipped): what every rule acts on.
    #[must_use]
    pub fn kind(&self, vocab: &Vocabulary) -> Option<Kind> {
        vocab.kind_of_status(self.status()?)
    }

    /// Whether it is finished in `vocab`: done or skipped.
    #[must_use]
    pub fn is_finished(&self, vocab: &Vocabulary) -> bool {
        matches!(self.kind(vocab), Some(Kind::Done | Kind::Skipped))
    }

    /// Whether it still names a phase: a file from before sprints, which `atm db migrate` turns into them.
    #[must_use]
    pub fn has_phase(&self) -> bool {
        self.phase.is_some() || self.layout.had("phase")
    }

    /// Its type, one of the project's own (`meta.types`).
    #[must_use]
    pub fn task_type(&self) -> Option<&TypeId> {
        self.type_id.as_ref()
    }

    /// Its own priority, as written on it (the project's default applies without one: [`Vocabulary::priority_of`]).
    #[must_use]
    pub fn priority(&self) -> Option<&PriorityId> {
        self.priority.as_ref()
    }

    /// How urgent it is in `vocab`, the most urgent first (0): its own priority's place in the project's, the
    /// default's without one.
    #[must_use]
    pub fn priority_rank(&self, vocab: &Vocabulary) -> usize {
        vocab.priority_rank(self.priority())
    }

    /// Its description.
    #[must_use]
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// Its own release, as written on it (its sprint's applies without one: [`Vocabulary::effective_release`]); none
    /// when it names no release's ID.
    #[must_use]
    pub fn release(&self) -> Option<&ReleaseId> {
        self.release.as_ref()
    }

    /// Its own review mode, as written on it.
    #[must_use]
    pub fn review_mode(&self) -> Option<ReviewMode> {
        self.review_mode
    }

    /// Where its review stands: asked for (`waiting`), then decided.
    #[must_use]
    pub fn review_state(&self) -> Option<ReviewState> {
        self.review_state
    }

    /// Whether it waits for its sprint's end-of-sprint review (a `batch` task done, not reviewed yet).
    #[must_use]
    pub fn awaits_sprint_review(&self) -> bool {
        self.sprint_review == Some(SprintReviewState::Pending)
    }

    /// Who its work is done together with (`with`).
    #[must_use]
    pub fn with(&self) -> Option<Collaborator> {
        self.with
    }

    /// Whether its work is done together with the user (`with: user`).
    #[must_use]
    pub fn is_with_user(&self) -> bool {
        self.with == Some(Collaborator::User)
    }

    /// Who a blocked task waits on.
    #[must_use]
    pub fn waiting_on(&self) -> Option<BlockedOn> {
        self.waiting_on
    }

    /// The task it duplicates, when it was skipped as a duplicate.
    #[must_use]
    pub fn duplicate_of(&self) -> Option<&TaskReference> {
        self.duplicate_of.as_ref()
    }

    /// How it ended, when that isn't its kind's default (`duplicate`, `obsolete`, …): atm stores no other.
    #[must_use]
    pub fn resolution(&self) -> Option<TaskResolution> {
        self.resolution
    }

    /// The commit recorded for its work.
    #[must_use]
    pub fn commit(&self) -> Option<&CommitSha> {
        self.commit.as_ref()
    }

    /// Who started this round of its work, as written on it (gone once it goes back to to do).
    #[must_use]
    pub fn started_by(&self) -> Option<&Actor> {
        self.started_by.as_ref()
    }

    /// Who created it.
    #[must_use]
    pub fn created_by(&self) -> Option<&Actor> {
        self.created_by.as_ref()
    }

    /// Who changed it last, when someone was named.
    #[must_use]
    pub fn updated_by(&self) -> Option<&Actor> {
        self.updated_by.as_ref()
    }

    /// Who completed it.
    #[must_use]
    pub fn completed_by(&self) -> Option<&Actor> {
        self.completed_by.as_ref()
    }

    /// The person whose agent (or who) started this round of its work (ATM-900): none before atm recorded one, or
    /// where the working copy had no user.
    #[must_use]
    pub fn started_by_person(&self) -> Option<&Person> {
        self.started_by_person.as_ref()
    }

    /// The person whose agent (or who) finished it.
    #[must_use]
    pub fn completed_by_person(&self) -> Option<&Person> {
        self.completed_by_person.as_ref()
    }

    /// Who works or worked on it: who started it, or the `agent` of a file written before v4.
    #[must_use]
    pub fn worked_by(&self) -> Option<&Actor> {
        someone(self.started_by.as_ref()).or(self.agent.as_ref())
    }

    /// The person answerable for it (ADR-017 §4).
    #[must_use]
    pub fn owner(&self) -> Option<&super::Assignment> {
        self.owner.as_ref()
    }

    /// Who works on it now, and since when (ADR-017 §4).
    #[must_use]
    pub fn worker(&self) -> Option<&super::Assignment> {
        self.worker.as_ref()
    }

    /// When its worker was last seen, where its store keeps it.
    #[must_use]
    pub fn heartbeat(&self) -> Option<&super::Heartbeat> {
        self.heartbeat.as_ref()
    }

    /// Whether someone other than `me` works on it and was seen at `now` (ADR-017 §4: the loop skips it). A worker
    /// without a heartbeat doesn't count here: where the store keeps none (`json-git`'s are on the machine), its local
    /// claims say who works.
    #[must_use]
    pub fn worked_on_by_another(&self, me: Option<&Actor>, now: Instant) -> bool {
        let Some(worker) = self.worker.as_ref() else {
            return false;
        };
        me != Some(worker.who()) && self.heartbeat.is_some_and(|beat| beat.alive_at(now))
    }

    /// The code reviews of it, oldest first.
    pub fn code_reviews(&self) -> impl Iterator<Item = &CodeReviewLink> {
        entries(self.code_reviews.as_ref())
    }

    /// The phase it named before sprints, as text (a file not migrated yet).
    #[must_use]
    pub fn phase(&self) -> Option<String> {
        self.phase.as_ref().map(ToString::to_string)
    }

    /// The tasks it waits for.
    pub fn dependencies(&self) -> std::slice::Iter<'_, TaskReference> {
        entries(self.dependencies.as_ref())
    }

    /// Its labels.
    pub fn labels(&self) -> std::slice::Iter<'_, Label> {
        entries(self.labels.as_ref())
    }

    /// The components it belongs to.
    pub fn components(&self) -> std::slice::Iter<'_, ComponentId> {
        entries(self.components.as_ref())
    }

    /// The files listed on it (its `files`), as written: what editing it changes and `atm doctor` checks.
    pub fn listed_files(&self) -> std::slice::Iter<'_, ProjectPath> {
        entries(self.files.as_ref())
    }

    /// The files its work touches: those listed on it, then the paths of the project its description and its notes
    /// mention (in inline code or as a link's target, `atm docs tasks`) in the order they first appear; each once.
    #[must_use]
    pub fn files(&self) -> Vec<ProjectPath> {
        let texts = self
            .description()
            .into_iter()
            .chain(self.notes().filter_map(Note::text));
        let mentioned = texts.flat_map(mentioned_paths);
        let mut files: Vec<ProjectPath> = Vec::new();
        for path in self.listed_files().cloned().chain(mentioned) {
            if !files.contains(&path) {
                files.push(path);
            }
        }
        files
    }

    /// The keys and IDs it had before (a number that moved at a merge, an ID from before task keys).
    pub fn aliases(&self) -> std::slice::Iter<'_, TaskAlias> {
        entries(self.aliases.as_ref())
    }

    /// The tasks it is related to.
    pub fn related(&self) -> std::slice::Iter<'_, TaskReference> {
        entries(self.related.as_ref())
    }

    /// What it was made from: inbox items (`IN-<n>`) and tasks.
    pub fn sources(&self) -> std::slice::Iter<'_, Source> {
        entries(self.sources.as_ref())
    }

    /// The project that left it here, when another project's agent did (ATM-772).
    #[must_use]
    pub fn from_project(&self) -> Option<&ProjectReference> {
        self.from_project.as_ref()
    }

    /// The questions a blocked task asks.
    pub fn questions(&self) -> impl Iterator<Item = &Question> {
        entries(self.questions.as_ref())
    }

    /// Its notes, oldest first.
    pub fn notes(&self) -> impl DoubleEndedIterator<Item = &Note> + ExactSizeIterator {
        entries(self.notes.as_ref())
    }

    /// Why its last attempt failed, in a file from before notes (`{at, reason}`): a failure is a note now.
    #[must_use]
    pub fn last_failure(&self) -> Option<&HistoryEntry> {
        self.last_failure
            .as_ref()
            .filter(|failure| !failure.is_empty())
    }

    /// The sprints it was in, oldest first (`{sprint, from, to}`).
    pub fn sprint_history(&self) -> impl Iterator<Item = &HistoryEntry> {
        entries(self.sprint_history.as_ref())
    }

    /// Each round of work on it, oldest first (`{from, to, by, outcome}`): one still going has no `to`.
    pub fn attempts(&self) -> impl Iterator<Item = &HistoryEntry> {
        entries(self.attempts.as_ref())
    }

    /// Each time it was blocked, oldest first (`{from, to, on}`).
    pub fn blocks(&self) -> impl Iterator<Item = &HistoryEntry> {
        entries(self.blocks.as_ref())
    }

    /// Each round of its review that ended, oldest first (`{from, to, outcome}`).
    pub fn review_rounds(&self) -> impl Iterator<Item = &HistoryEntry> {
        entries(self.review_rounds.as_ref())
    }

    /// The requirements it meets, as written (an ID, or a link to where one is defined).
    pub fn requirements(&self) -> impl Iterator<Item = &str> {
        texts(self.requirements.as_ref())
    }

    /// The use cases it serves, as written.
    pub fn use_cases(&self) -> impl Iterator<Item = &str> {
        texts(self.use_cases.as_ref())
    }

    /// The pull request its work is in.
    #[must_use]
    pub fn pull_request(&self) -> Option<&PullRequestRef> {
        self.pr.as_ref()
    }

    /// The number of the pull request its work is in.
    #[must_use]
    pub fn pull_request_number(&self) -> Option<i64> {
        self.pull_request().map(PullRequestRef::number)
    }

    /// Whether its pull request was merged.
    #[must_use]
    pub fn is_merged(&self) -> bool {
        self.merged_at.is_some()
    }

    /// Whether its work is in a pull request that isn't merged yet.
    #[must_use]
    pub fn in_open_pull_request(&self) -> bool {
        self.pull_request().is_some() && !self.is_merged()
    }

    /// When it was created. Like every time on a task, none when the field holds text that isn't a time.
    #[must_use]
    pub fn created_at(&self) -> Option<Instant> {
        self.created_at
    }

    /// When it was last changed.
    #[must_use]
    pub fn updated_at(&self) -> Option<Instant> {
        self.updated_at
    }

    /// When its work started.
    #[must_use]
    pub fn started_at(&self) -> Option<Instant> {
        self.started_at
    }

    /// When it was blocked, while it is.
    #[must_use]
    pub fn blocked_at(&self) -> Option<Instant> {
        self.blocked_at
    }

    /// When its review was asked for, this round.
    #[must_use]
    pub fn review_requested_at(&self) -> Option<Instant> {
        self.review_requested_at
    }

    /// When it was done.
    #[must_use]
    pub fn completed_at(&self) -> Option<Instant> {
        self.completed_at
    }

    /// When it was skipped.
    #[must_use]
    pub fn skipped_at(&self) -> Option<Instant> {
        self.skipped_at
    }

    /// When its pull request was merged.
    #[must_use]
    pub fn merged_at(&self) -> Option<Instant> {
        self.merged_at
    }

    /// When its review was decided.
    #[must_use]
    pub fn reviewed_at(&self) -> Option<Instant> {
        self.reviewed_at
    }

    /// When a finished task finished: when it was completed (done) or skipped, else when it was last changed, for
    /// files from before those were written.
    #[must_use]
    pub fn finished_at(&self) -> Option<Instant> {
        self.completed_at.or(self.skipped_at).or(self.updated_at)
    }
}

#[cfg(test)]
mod tests;
