//! Who a task waits on, and since when (ATM-717, docs/dashboard-derived-state.md §4.2): one rule, for the task views'
//! `derived` (`waiting`, `needs_you`, `agent_work`, `review`) and the project summary's needs-you count, so no front end
//! works it out from the task's fields.

use atm_common::{Kind, Task, Vocabulary};
use serde::Serialize;
use serde_json::Value;

/// Who a task waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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

/// Who a task waits on, since when (ISO 8601, when known), and its open questions (blocked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitState {
    pub on: WaitParty,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<String>,
}

/// Why a task needs the user (the dashboard's needs-you chips, the summary's counts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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
    pub waiting_for: &'a [String],
    /// In the active sprint, or there is none (with-you work is due now only then).
    pub in_scope: bool,
}

/// A time written on the task, else the next one: since when it waits.
fn since(written: Option<&str>, otherwise: Option<&str>) -> Option<String> {
    let given = |at: Option<&str>| at.filter(|s| !s.is_empty()).map(String::from);
    given(written).or_else(|| given(otherwise))
}

/// Who `task` waits on, whether it needs the user, and whether agent work is left: the one rule.
#[must_use]
pub fn of(vocab: &Vocabulary, task: &Task, context: Context<'_>) -> Answer {
    let kind = task.kind(vocab);
    let state = task.review_state();
    let with_user = task.is_with_user();
    let waiting = |on, since: Option<String>| {
        Some(WaitState {
            on,
            since,
            questions: Vec::new(),
        })
    };
    let (waiting, needs_you, agent_work) = match kind {
        Some(Kind::Review) => match state {
            back if atm_common::rules::awaits_agent(back) => (
                waiting(
                    WaitParty::Agent,
                    since(task.reviewed_at(), task.updated_at()),
                ),
                None,
                true,
            ),
            Some("rejected") => (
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
                Some("user") => WaitParty::User,
                Some("agent") => WaitParty::Agent,
                _ => WaitParty::Unknown,
            };
            let blocked = WaitState {
                on,
                since: since(task.blocked_at(), None),
                questions: task.questions().map(String::from).collect(),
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

/// Where each of a task's code reviews stands, by review ID, in the order the task links them: the review's status
/// (`draft`, `waiting`, `live`, `changes_requested`, `approved`, `closed`) or `unreadable`. A review this working copy
/// doesn't have (another branch's) isn't listed. Served as an object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CodeReviewStatuses(Vec<(String, &'static str)>);

impl CodeReviewStatuses {
    /// Review `id` stands at `status`; a review given again keeps its place.
    pub fn insert(&mut self, id: &str, status: &'static str) {
        match self.0.iter_mut().find(|(known, _)| known == id) {
            Some(entry) => entry.1 = status,
            None => self.0.push((id.to_string(), status)),
        }
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&'static str> {
        self.0.iter().find(|(known, _)| known == id).map(|e| e.1)
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for CodeReviewStatuses {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(id, status)| (id, status)))
    }
}

/// The code review a task waits on: `{id, ref, status?}`, without a status when this working copy doesn't have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewLink {
    pub id: String,
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<&'static str>,
}

/// The code review `task` waits on: of its linked reviews (`code_reviews`, oldest first), the latest one still open
/// here (draft, waiting, live or sent back, by `statuses`), else the latest link; none without one. Not simply the
/// latest link: a task's newer review may be closed while an older one is open. A review this working copy doesn't
/// have (another branch's) has no `status`: the link is still the task's review.
#[must_use]
pub fn review_of(task: &Task, statuses: &CodeReviewStatuses) -> Option<ReviewLink> {
    let links: Vec<ReviewLink> = task
        .code_reviews()
        .filter_map(|l| {
            let id = l.get("id").and_then(Value::as_str)?;
            Some(ReviewLink {
                id: id.to_string(),
                reference: l
                    .get("ref")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string(),
                status: statuses.get(id),
            })
        })
        .collect();
    let open =
        |s: Option<&str>| matches!(s, Some("draft" | "waiting" | "live" | "changes_requested"));
    links
        .iter()
        .rev()
        .find(|l| open(l.status))
        .or_else(|| links.last())
        .cloned()
}

#[cfg(test)]
mod tests;
