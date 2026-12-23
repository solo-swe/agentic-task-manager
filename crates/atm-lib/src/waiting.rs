//! Who a task waits on, and since when (ATM-717, docs/dashboard-derived-state.md §4.2): one rule, for the task views'
//! `derived` (`waiting`, `needs_you`, `agent_work`, `review`) and the project summary's needs-you count, so no front end
//! works it out from the task's fields.

use atm_common::review::{ReviewId, Status};
use atm_common::task::{CodeReviewLink, Question};
use atm_common::{BlockedOn, Instant, Kind, ReviewState, Task, TaskReference, Vocabulary};
use serde::Serialize;

/// Who a task waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum WaitParty {
    /// Its review waits for a reviewer's decision.
    Reviewer,
    /// Its agent: approved or sent back (it finishes or reworks it), or blocked on a question for an agent.
    Agent,
    /// The user: blocked on a question for them, rejected (they send it back or skip it), or work done together.
    User,
    /// Its dependencies: to do, and one isn't done yet.
    Dependencies,
    /// Blocked by hand: nobody said who decides.
    Unknown,
}

/// Who a task waits on, since when (when known), and its open questions (blocked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct WaitState {
    pub on: WaitParty,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = Instant)]
    pub since: Option<Instant>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<Question>,
}

/// Why a task needs the user (the dashboard's needs-you chips, the summary's counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "snake_case")]
pub enum UserNeed {
    /// In review, waiting for the reviewer (or rejected, waiting for what the user does with it).
    Review,
    /// Blocked on a question for the user.
    Blocked,
    /// To do together with the user, now: ready, and in the active sprint (any, without one).
    Together,
}

/// What [`of`] works out for one task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub waiting: Option<WaitState>,
    pub needs_you: Option<UserNeed>,
    /// Whether agent work is left on it: to do or active, sent back or approved but not finished, or a status atm
    /// doesn't know. Not when it waits on a reviewer, the user or a decision.
    pub agent_work: bool,
}

/// What the task's own fields give it, beside what atm-lib already knows of it.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// To do, and every dependency done.
    pub ready: bool,
    /// A to-do task's unfinished dependencies.
    pub waiting_for: &'a [TaskReference],
    /// In the active sprint, or there is none (with-you work is due now only then).
    pub in_scope: bool,
}

/// A time written on the task, else the next one: since when it waits.
fn since(written: Option<Instant>, otherwise: Option<Instant>) -> Option<Instant> {
    written.or(otherwise)
}

/// Who `task` waits on, whether it needs the user, and whether agent work is left: the one rule.
#[must_use]
pub fn of(vocab: &Vocabulary, task: &Task, context: Context<'_>) -> Answer {
    let kind = task.kind(vocab);
    let state = task.review_state();
    let with_user = task.is_with_user();
    let waiting = |on, since: Option<Instant>| {
        Some(WaitState {
            on,
            since,
            questions: Vec::new(),
        })
    };
    let (waiting, needs_you, agent_work) = match kind {
        Some(Kind::Review) => match state {
            Some(back) if back.awaits_agent() => (
                waiting(
                    WaitParty::Agent,
                    since(task.reviewed_at(), task.updated_at()),
                ),
                None,
                true,
            ),
            Some(ReviewState::Rejected) => (
                waiting(
                    WaitParty::User,
                    since(task.reviewed_at(), task.updated_at()),
                ),
                Some(UserNeed::Review),
                false,
            ),
            _ => (
                waiting(
                    WaitParty::Reviewer,
                    since(task.review_requested_at(), task.updated_at()),
                ),
                Some(UserNeed::Review),
                false,
            ),
        },
        Some(Kind::Blocked) => {
            let on = match task.waiting_on() {
                Some(BlockedOn::User) => WaitParty::User,
                Some(BlockedOn::Agent) => WaitParty::Agent,
                None => WaitParty::Unknown,
            };
            let blocked = WaitState {
                on,
                since: since(task.blocked_at(), None),
                questions: task.questions().cloned().collect(),
            };
            let needs = (on == WaitParty::User).then_some(UserNeed::Blocked);
            (Some(blocked), needs, false)
        }
        Some(Kind::Todo) if !context.waiting_for.is_empty() => {
            (waiting(WaitParty::Dependencies, None), None, true)
        }
        Some(Kind::Todo) if with_user => {
            let now = context.ready && context.in_scope;
            (
                waiting(WaitParty::User, None),
                now.then_some(UserNeed::Together),
                true,
            )
        }
        Some(Kind::Todo | Kind::Active) | None => (None, None, true),
        Some(Kind::Done | Kind::Skipped) => (None, None, false),
    };
    Answer {
        waiting,
        needs_you,
        agent_work,
    }
}

/// Whether `task` is in the active sprint, or there is none: when work to do together with the user is due.
#[must_use]
pub fn in_active_scope(vocab: &Vocabulary, task: &Task) -> bool {
    let active = vocab.active_sprint();
    active.is_none_or(|a| vocab.sprint_of(task).is_some_and(|s| s.id() == a.id()))
}

/// Where a task's code review stands here: its status, `unreadable` when this working copy has it but can't read it, or
/// `not_synced` when its reviews are the same in every copy and this one hasn't got it yet. Served as the status's
/// name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeReviewStanding {
    Review(Status),
    Unreadable,
    NotSynced,
}

impl CodeReviewStanding {
    /// Its name as served: the status's (`draft`, `waiting`, `live`, `changes_requested`, `approved`, `closed`),
    /// `unreadable` or `not_synced`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Review(status) => status.name(),
            Self::Unreadable => "unreadable",
            Self::NotSynced => "not_synced",
        }
    }

    /// Not decided yet: a draft, waiting, live or sent back.
    #[must_use]
    pub fn is_open(self) -> bool {
        matches!(self, Self::Review(status) if Status::OPEN.contains(&status))
    }
}

impl Serialize for CodeReviewStanding {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

// Its TypeScript type: a status's word, `unreadable` or `not_synced`; a twin written with serde's derive, which specta
// reads
const _: () = {
    #[derive(Serialize, specta::Type)]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum UnreadableWord {
        #[serde(rename = "unreadable")]
        Unreadable,
        #[serde(rename = "not_synced")]
        NotSynced,
    }
    #[derive(Serialize, specta::Type)]
    #[serde(untagged)]
    #[expect(dead_code, reason = "only its type is read, for TypeScript")]
    enum StandingWord {
        Review(Status),
        Unreadable(UnreadableWord),
    }
    impl specta::Type for CodeReviewStanding {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <StandingWord as specta::Type>::definition(types)
        }
    }
    impl specta::Type for CodeReviewStatuses {
        fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
            <std::collections::HashMap<String, CodeReviewStanding> as specta::Type>::definition(
                types,
            )
        }
    }
};

/// Where each of a task's code reviews stands, by review ID, in the order the task links them. A review this working
/// copy doesn't have isn't listed when it is another branch's (reviews kept with the code), and is `not_synced` when
/// the reviews are the same in every copy. Served as an object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeReviewStatuses(Vec<(ReviewId, CodeReviewStanding)>);

impl CodeReviewStatuses {
    /// Review `id` stands at `standing`; a review given again keeps its place.
    pub fn insert(&mut self, id: &ReviewId, standing: CodeReviewStanding) {
        match self.0.iter_mut().find(|(known, _)| known == id) {
            Some(entry) => entry.1 = standing,
            None => self.0.push((id.clone(), standing)),
        }
    }

    #[must_use]
    pub fn get(&self, id: &ReviewId) -> Option<CodeReviewStanding> {
        self.0.iter().find(|(known, _)| known == id).map(|e| e.1)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for CodeReviewStatuses {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(id, standing)| (id, standing)))
    }
}

/// The code review a task waits on: the task's link to it (`{id, ref}`, as the task has it), and its `status` beside
/// it, none when this working copy doesn't have the review. The link is boxed: a stored record keeps its layout, and a
/// board card's facts hold one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct ReviewLink {
    #[serde(flatten)]
    pub link: Box<CodeReviewLink>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(type = CodeReviewStanding)]
    pub status: Option<CodeReviewStanding>,
}

/// The code review `task` waits on: of its linked reviews (`code_reviews`, oldest first), the latest one still open
/// here (draft, waiting, live or sent back, by `statuses`), else the latest link; none without one. Not simply the
/// latest link: a task's newer review may be closed while an older one is open. A review this working copy doesn't
/// have (another branch's) has no `status`: the link is still the task's review.
#[must_use]
pub fn review_of(task: &Task, statuses: &CodeReviewStatuses) -> Option<ReviewLink> {
    let links: Vec<ReviewLink> = task
        .code_reviews()
        .filter_map(|link| {
            let status = statuses.get(link.id()?);
            Some(ReviewLink {
                link: Box::new(link.clone()),
                status,
            })
        })
        .collect();
    links
        .iter()
        .rev()
        .find(|l| l.status.is_some_and(CodeReviewStanding::is_open))
        .or_else(|| links.last())
        .cloned()
}

#[cfg(test)]
mod tests;
